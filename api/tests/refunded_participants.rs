//! Peserta yang sudah refund atau mengambil Voucher tidak ikut Kasus berikutnya (#189).

mod common;

use axum::http::StatusCode;
use chrono::{TimeDelta, Utc};
use common::{SeededCase, call, register, seed_case};
use seashift::{
    agent::tools::AgentTools,
    cases::{OpenedCase, open_case_for_simulation},
    weather::Warning,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

async fn approve(pool: &PgPool, cookie: &str, case_id: Uuid, trip_id: Uuid, option: Uuid) {
    let body = json!({
        "decisions": [{"trip_id": trip_id, "trip_option_id": option}],
        "response_deadline": Utc::now() + TimeDelta::hours(6),
    });
    let res = call(pool, "POST", &format!("/api/cases/{case_id}/approve"), cookie, body).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

async fn choose(pool: &PgPool, case_id: Uuid, name: &str, choice: &str) {
    let body: String = sqlx::query_scalar(
        "SELECT o.body FROM outbox_messages o JOIN participants p ON p.id = o.participant_id
         WHERE o.case_id = $1 AND p.name = $2",
    )
    .bind(case_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap();
    let (_, token) = body.split_once("/opsi/").unwrap();
    let path = format!("/api/opsi/{}/choice", token.trim());
    let res = call(pool, "PUT", &path, "", json!({"choice": choice})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

async fn recipients(pool: &PgPool, case_id: Uuid, table: &str) -> Vec<String> {
    sqlx::query_scalar(&format!(
        "SELECT p.name FROM {table} x JOIN participants p ON p.id = x.participant_id
         WHERE x.case_id = $1 ORDER BY p.name"
    ))
    .bind(case_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn money_records(pool: &PgPool) -> Value {
    sqlx::query_scalar(
        "SELECT jsonb_build_object(
             'refunds', (SELECT jsonb_agg(to_jsonb(r) ORDER BY r.id) FROM refund_obligations r),
             'vouchers', (SELECT jsonb_agg(to_jsonb(v) ORDER BY v.id) FROM vouchers v))",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn participants_who_left_are_not_part_of_the_next_case(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang A").await;
    let cookie = owner.cookie();
    let old: SeededCase = seed_case(&pool, "owner@a.id").await;
    for name in ["Ani", "Budi", "Citra", "Dewi", "Eko"] {
        old.add_participant(&pool, name, "6281200000001", None).await;
    }
    let postponed_to = Utc::now() + TimeDelta::days(2);
    let option = old.add_option(&pool, "postpone", Some(postponed_to), "Tunda").await;
    approve(&pool, cookie, old.case_id, old.trip_id, option).await;

    // Ani refund lunas, Budi refund belum dibayar, Citra voucher, Dewi ikut, Eko belum menjawab.
    choose(&pool, old.case_id, "Ani", "refund").await;
    let refunds = call(&pool, "GET", "/api/refund-obligations", cookie, Value::Null).await;
    let refund_id = refunds.body[0]["id"].as_str().unwrap();
    let paid = call(
        &pool,
        "POST",
        &format!("/api/refund-obligations/{refund_id}/paid"),
        cookie,
        Value::Null,
    )
    .await;
    assert_eq!(paid.status, StatusCode::OK);
    choose(&pool, old.case_id, "Budi", "refund").await;
    choose(&pool, old.case_id, "Citra", "voucher").await;
    choose(&pool, old.case_id, "Dewi", "join").await;
    let money_before = money_records(&pool).await;

    // Pilihan di Kasus yang sama tidak mengurangi jumlah Peserta Kasus itu.
    let old_detail = call(&pool, "GET", &format!("/api/cases/{}", old.case_id), cookie, Value::Null).await;
    assert_eq!(old_detail.body["trips"][0]["participant_count"], 5);

    // Badai baru mengenai tanggal tunda.
    let now = Utc::now();
    let storm = Warning {
        sea_area_name: "Perairan Sabang Banda Aceh".into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: now,
        valid_until: now + TimeDelta::hours(72),
    };
    sqlx::query("UPDATE triggers SET created_at = created_at - interval '5 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let new: OpenedCase = open_case_for_simulation(&pool, old.operator_id, &[storm], now)
        .await
        .unwrap()
        .expect("Kasus baru dibuka");
    assert_ne!(new.id, old.case_id);

    let path = format!("/api/cases/{}", new.id);
    let detail = call(&pool, "GET", &path, cookie, Value::Null).await;
    assert_eq!(detail.body["trips"][0]["participant_count"], 2);

    let tools = AgentTools::new(pool.clone(), now);
    let run = async |name: &str, args: Value| {
        tools.execute(old.operator_id, new.id, name, &args).await.unwrap().output
    };
    let affected = run("find_affected_trips", json!({"horizon_hours": 72})).await;
    assert_eq!(affected["trips"][0]["participant_count"], 2);
    let cash = run(
        "simulate_cash",
        json!({"trip_id": old.trip_id, "option": {"kind": "cancel"}}),
    )
    .await;
    assert_eq!(cash["per_participant"].as_array().unwrap().len(), 2);
    assert_eq!(cash["all_refund"]["out"], 2_000_000);
    // Kapal muat dua orang cukup, karena tiga Peserta sudah keluar.
    let spare: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, 'KM Dua', 'cabin', 2, 3.0) RETURNING id",
    )
    .bind(old.operator_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    run(
        "simulate_cash",
        json!({"trip_id": old.trip_id, "option": {"kind": "swap_vessel", "new_vessel_id": spare}}),
    )
    .await;

    run(
        "submit_for_approval",
        json!({"options": [{"trip_id": old.trip_id, "kind": "cancel", "summary": "Batal"}]}),
    )
    .await;
    let cancel: Uuid = sqlx::query_scalar("SELECT id FROM trip_options WHERE case_id = $1")
        .bind(new.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    approve(&pool, cookie, new.id, old.trip_id, cancel).await;

    assert_eq!(recipients(&pool, new.id, "option_links").await, ["Dewi", "Eko"]);
    assert_eq!(recipients(&pool, new.id, "outbox_messages").await, ["Dewi", "Eko"]);
    assert_eq!(money_records(&pool).await, money_before);

    choose(&pool, new.id, "Dewi", "refund").await;
    assert_eq!(recipients(&pool, new.id, "refund_obligations").await, ["Dewi"]);
    let ani_refunds: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM refund_obligations r JOIN participants p ON p.id = r.participant_id
         WHERE p.name = 'Ani'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ani_refunds, 1);
}
