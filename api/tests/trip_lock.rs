//! Trip yang sedang ditangani Kasus tidak boleh diubah lewat PUT /api/trips/{id}.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::{Reply, call, register};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, types::Uuid};
use tokio::task::JoinHandle;

/// Trip milik satu Operator, lengkap dengan body PUT yang mengubah jadwal dan Biaya Vendor.
struct Fixture {
    cookie: String,
    operator_id: Uuid,
    trip_id: Uuid,
    path: String,
    change: Value,
}

async fn create(pool: &PgPool, cookie: &str, path: &str, body: Value) -> Value {
    let res = call(pool, "POST", path, cookie, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body
}

async fn fixture(pool: &PgPool, email: &str, operator_name: &str) -> Fixture {
    let cookie = register(pool, email, operator_name)
        .await
        .cookie()
        .to_string();
    let stop = json!({"name": "Rubiah", "sea_area_code": "P.A.04"});
    let stop = create(pool, &cookie, "/api/destinations", stop).await;
    let route = json!({"name": "Rubiah", "destination_ids": [stop["id"]], "extra_cost": 0});
    let route = create(pool, &cookie, "/api/routes", route).await;
    let vessel =
        json!({"name": "KM Weh", "vessel_type": "open_deck", "capacity": 12, "max_wave_m": 1.25});
    let vessel = create(pool, &cookie, "/api/vessels", vessel).await;
    let mut body = json!({
        "route_id": route["id"],
        "vessel_id": vessel["id"],
        "departure_at": "2027-01-10T00:00:00Z",
        "vendor_costs": [{"name": "Dermaga", "amount": 200000, "refundable": false}],
    });
    let trip = create(pool, &cookie, "/api/trips", body.clone()).await;
    let trip_id: Uuid = trip["id"].as_str().unwrap().parse().unwrap();
    let operator_id = sqlx::query_scalar("SELECT operator_id FROM trips WHERE id = $1")
        .bind(trip_id)
        .fetch_one(pool)
        .await
        .unwrap();
    body["departure_at"] = json!("2027-01-11T00:00:00Z");
    body["vendor_costs"] = json!([{"name": "Katering", "amount": 750000, "refundable": true}]);
    Fixture {
        cookie,
        operator_id,
        trip_id,
        path: format!("/api/trips/{trip_id}"),
        change: body,
    }
}

impl Fixture {
    async fn open_case(&self, conn: &mut PgConnection, status: &str) -> Uuid {
        let trigger_id: Uuid = sqlx::query_scalar(
            "INSERT INTO triggers (operator_id, kind) VALUES ($1, 'storm_simulation') RETURNING id",
        )
        .bind(self.operator_id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let case_id: Uuid = sqlx::query_scalar(
            "INSERT INTO cases (operator_id, trigger_id, status) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(self.operator_id)
        .bind(trigger_id)
        .bind(status)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        sqlx::query("INSERT INTO case_trips (case_id, trip_id, operator_id) VALUES ($1, $2, $3)")
            .bind(case_id)
            .bind(self.trip_id)
            .bind(self.operator_id)
            .execute(conn)
            .await
            .unwrap();
        case_id
    }

    async fn put(&self, pool: &PgPool) -> Reply {
        call(pool, "PUT", &self.path, &self.cookie, self.change.clone()).await
    }

    /// PUT di latar belakang, untuk menguji permintaan yang harus menunggu transaksi lain.
    fn spawn_put(&self, pool: &PgPool) -> JoinHandle<Reply> {
        let (pool, path) = (pool.clone(), self.path.clone());
        let (cookie, body) = (self.cookie.clone(), self.change.clone());
        tokio::spawn(async move { call(&pool, "PUT", &path, &cookie, body).await })
    }

    async fn trips(&self, pool: &PgPool) -> Value {
        call(pool, "GET", "/api/trips", &self.cookie, Value::Null)
            .await
            .body
    }
}

fn assert_locked(res: &Reply, context: &str) {
    assert_eq!(res.status, StatusCode::CONFLICT, "{context}: {}", res.body);
    assert_eq!(res.body["error"]["code"], "trip_in_case", "{context}");
    let message = res.body["error"]["message"].as_str().unwrap();
    assert!(message.contains("sedang ditangani Kasus"), "{message}");
}

fn assert_changed(res: &Reply, change: &Value, context: &str) {
    assert_eq!(res.status, StatusCode::OK, "{context}: {}", res.body);
    assert_eq!(
        res.body["departure_at"], change["departure_at"],
        "{context}"
    );
    assert_eq!(
        res.body["vendor_costs"], change["vendor_costs"],
        "{context}"
    );
}

async fn assert_waiting(put: &JoinHandle<Reply>) {
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !put.is_finished(),
        "PUT harus menunggu transaksi lain selesai"
    );
}

#[sqlx::test]
async fn trip_in_a_running_case_cannot_be_changed(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = fixture(&pool, "budi@weh.id", "Weh Dive").await;
    let before = weh.trips(&pool).await;
    let mut conn = pool.acquire().await.unwrap();
    let case_id = weh.open_case(&mut conn, "draft").await;

    for status in [
        "draft",
        "submitted",
        "rejected",
        "approved",
        "awaiting_responses",
    ] {
        set_status(&mut conn, case_id, status).await;
        assert_locked(&weh.put(&pool).await, status);
        assert_eq!(weh.trips(&pool).await, before, "{status}");
    }
}

#[sqlx::test]
async fn trip_in_a_finished_or_manual_case_can_be_changed(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    for (status, email) in [
        ("done", "budi@weh.id"),
        ("needs_manual_handling", "sari@rubiah.id"),
    ] {
        let operator = fixture(&pool, email, status).await;
        let mut conn = pool.acquire().await.unwrap();
        operator.open_case(&mut conn, status).await;
        assert_changed(&operator.put(&pool).await, &operator.change, status);
    }
}

#[sqlx::test]
async fn trip_released_from_a_case_can_be_changed(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = fixture(&pool, "budi@weh.id", "Weh Dive").await;
    let mut conn = pool.acquire().await.unwrap();
    let case_id = weh.open_case(&mut conn, "draft").await;
    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1")
        .bind(case_id)
        .execute(&mut *conn)
        .await
        .unwrap();
    assert_changed(&weh.put(&pool).await, &weh.change, "dilepas");
}

#[sqlx::test]
async fn locked_trip_of_another_operator_stays_hidden(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = fixture(&pool, "budi@weh.id", "Weh Dive").await;
    let rubiah = fixture(&pool, "sari@rubiah.id", "Rubiah Trip").await;
    let mut conn = pool.acquire().await.unwrap();
    weh.open_case(&mut conn, "draft").await;

    let res = call(
        &pool,
        "PUT",
        &weh.path,
        &rubiah.cookie,
        rubiah.change.clone(),
    )
    .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.body);
    // Kasus Operator lain tidak ikut mengunci Trip sendiri.
    assert_changed(&rubiah.put(&pool).await, &rubiah.change, "Rubiah");
}

/// Pembukaan Kasus mengunci baris Operator sebelum menambah `case_trips`.
#[sqlx::test]
async fn change_waits_for_a_case_that_is_being_opened(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = fixture(&pool, "budi@weh.id", "Weh Dive").await;
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR UPDATE")
        .bind(weh.operator_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    weh.open_case(&mut tx, "draft").await;

    let put = weh.spawn_put(&pool);
    assert_waiting(&put).await;
    tx.commit().await.unwrap();
    assert_locked(&put.await.unwrap(), "Kasus baru dibuka");
}

/// Status dibaca setelah transaksi yang mengubah Kasus selesai, bukan dari data lama.
#[sqlx::test]
async fn change_waits_for_a_case_that_is_changing_status(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = fixture(&pool, "budi@weh.id", "Weh Dive").await;
    let mut tx = pool.begin().await.unwrap();
    let case_id = weh.open_case(&mut tx, "awaiting_responses").await;
    tx.commit().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    set_status(&mut tx, case_id, "done").await;
    let put = weh.spawn_put(&pool);
    assert_waiting(&put).await;
    tx.commit().await.unwrap();
    assert_changed(&put.await.unwrap(), &weh.change, "Kasus baru selesai");
}

async fn set_status(conn: &mut PgConnection, case_id: Uuid, status: &str) {
    sqlx::query("UPDATE cases SET status = $2 WHERE id = $1")
        .bind(case_id)
        .bind(status)
        .execute(conn)
        .await
        .unwrap();
}
