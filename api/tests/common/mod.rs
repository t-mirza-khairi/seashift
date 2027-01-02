use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, NaiveDate, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;

pub struct Reply {
    pub status: StatusCode,
    pub set_cookie: Option<String>,
    pub body: Value,
}

impl Reply {
    /// Bagian `session=<id>` dari Set-Cookie, seperti yang dikirim balik browser.
    pub fn cookie(&self) -> &str {
        let header = self.set_cookie.as_deref().expect("harus ada Set-Cookie");
        header.split(';').next().unwrap()
    }
}

pub async fn call(pool: &PgPool, method: &str, path: &str, cookie: &str, body: Value) -> Reply {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send(pool, req).await
}

pub async fn send(pool: &PgPool, req: Request<Body>) -> Reply {
    let res = seashift::app(pool.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        set_cookie,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

pub async fn register(pool: &PgPool, email: &str, operator_name: &str) -> Reply {
    let body = json!({"email": email, "password": "rahasia123", "operator_name": operator_name});
    call(pool, "POST", "/api/auth/register", "", body).await
}

pub async fn invite(pool: &PgPool, cookie: &str) -> String {
    let res = call(pool, "POST", "/api/invitations", cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert!(res.body["expires_at"].is_string());
    let url = res.body["url"].as_str().unwrap();
    let (_, token) = url.split_once("/join?token=").expect("tautan ke /join");
    token.to_string()
}

pub async fn join(pool: &PgPool, token: &str, email: &str) -> Reply {
    let body = json!({"token": token, "email": email, "password": "rahasia123"});
    call(pool, "POST", "/api/auth/join", "", body).await
}

#[allow(dead_code)]
pub struct SeededCase {
    pub operator_id: Uuid,
    pub case_id: Uuid,
    pub trip_id: Uuid,
}

#[allow(dead_code)]
impl SeededCase {
    pub async fn add_option(
        &self,
        pool: &PgPool,
        kind: &str,
        new_departure_at: Option<DateTime<Utc>>,
        summary: &str,
    ) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at, cash_simulation, summary)
             VALUES ($1, $2, $3, $4, $5, '{}', $6) RETURNING id",
        )
        .bind(self.operator_id)
        .bind(self.case_id)
        .bind(self.trip_id)
        .bind(kind)
        .bind(new_departure_at)
        .bind(summary)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    pub async fn add_participant(
        &self,
        pool: &PgPool,
        name: &str,
        whatsapp: &str,
        return_date: Option<NaiveDate>,
    ) {
        sqlx::query(
            "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
             VALUES ($1, $2, $3, $4, 1000000, $5)",
        )
        .bind(self.operator_id)
        .bind(self.trip_id)
        .bind(name)
        .bind(whatsapp)
        .bind(return_date)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[allow(dead_code)]
pub async fn seed_case(pool: &PgPool, owner_email: &str) -> SeededCase {
    let (operator_id, case_id, trip_id) = sqlx::query_as(
        "WITH u AS (SELECT operator_id AS op FROM users WHERE email = $1),
         v AS (INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
               SELECT op, 'KM Weh', 'open_deck', 12, 1.5 FROM u RETURNING id),
         d AS (INSERT INTO destinations (operator_id, name, sea_area_code)
               SELECT op, 'Pulau Rubiah', 'P.A.04' FROM u RETURNING id),
         r AS (INSERT INTO routes (operator_id, name, destination_ids)
               SELECT op, 'Rubiah', ARRAY[d.id] FROM u, d RETURNING id),
         t AS (INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
               SELECT op, r.id, v.id, now() + interval '1 day' FROM u, r, v RETURNING id),
         g AS (INSERT INTO triggers (operator_id, kind)
               SELECT op, 'storm_simulation' FROM u RETURNING id),
         c AS (INSERT INTO cases (operator_id, trigger_id) SELECT op, g.id FROM u, g RETURNING id),
         ct AS (INSERT INTO case_trips (case_id, trip_id, operator_id)
                SELECT c.id, t.id, op FROM u, c, t)
         SELECT u.op, c.id, t.id FROM u, c, t",
    )
    .bind(owner_email)
    .fetch_one(pool)
    .await
    .unwrap();
    SeededCase {
        operator_id,
        case_id,
        trip_id,
    }
}
