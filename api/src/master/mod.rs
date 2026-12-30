//! CRUD data master. Bentuk request/response: docs/openapi.yml.
//! Setiap query wajib memfilter `operator_id` dari sesi, bukan dari input.

mod destinations;
mod participants;
mod policy;
mod routes;
mod trips;
mod vessels;

pub use destinations::{
    DestinationInput, create_destination, delete_destination, list_destinations,
    update_destination,
};
pub use participants::{
    Participant, ParticipantInput, create_participant, delete_participant, list_participants,
    update_participant,
};
pub use policy::{CancelDefaultChoice, CancellationPolicy, get_policy, update_policy};
pub use routes::{RouteInput, create_route, delete_route, list_routes, update_route};
pub use trips::{Trip, TripInput, VendorCost, create_trip, delete_trip, list_trips, update_trip};
pub use vessels::{
    VesselInput, VesselType, create_vessel, delete_vessel, list_vessels, update_vessel,
};

pub(crate) use participants::insert_participant;
pub(crate) use trips::insert_trip;

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Path, Request},
    http::{StatusCode, request::Parts},
    response::Response,
};
use serde::{Serialize, de::DeserializeOwned};
use sqlx::{PgPool, types::Uuid};

use crate::{api_error, internal, invalid_input};

type ApiResult<T> = Result<T, Response>;
type Created<T> = (StatusCode, Json<T>);

/// Body JSON yang kegagalannya dilaporkan dalam format error API, lengkap dengan field-nya.
pub struct Input<T>(T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Input<T> {
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> ApiResult<Self> {
        match Json::from_request(req, state).await {
            Ok(Json(input)) => Ok(Self(input)),
            Err(e) => Err(invalid_input(&format!("isi request tidak valid: {}", e.body_text()))),
        }
    }
}

/// ID di path; yang bukan UUID pasti tidak ada, jadi 404.
pub struct Id(Uuid);

impl<S: Send + Sync> FromRequestParts<S> for Id {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> ApiResult<Self> {
        let Path(id) = Path::from_request_parts(parts, state).await.map_err(|_| not_found())?;
        Ok(Self(id))
    }
}

/// Baris tersimpan: isi input ditambah `id`.
#[derive(Serialize, sqlx::FromRow)]
pub struct Saved<T> {
    id: Uuid,
    #[serde(flatten)]
    #[sqlx(flatten)]
    data: T,
}

fn not_found() -> Response {
    api_error(StatusCode::NOT_FOUND, "not_found", "data tidak ditemukan")
}

fn in_use() -> Response {
    api_error(
        StatusCode::CONFLICT,
        "in_use",
        "data masih dipakai data lain, jadi tidak bisa dihapus",
    )
}

fn sql_state(error: &sqlx::Error) -> String {
    let code = error.as_database_error().and_then(|e| e.code());
    code.unwrap_or_default().into_owned()
}

/// Alasan penolakan database yang disebabkan input; `None` berarti kesalahan server.
/// `missing_ref` dipakai saat foreign key menunjuk data yang tidak ada di Operator ini.
pub(crate) fn write_problem<'a>(error: &sqlx::Error, missing_ref: &'a str) -> Option<&'a str> {
    match sql_state(error).as_str() {
        "23503" => Some(missing_ref),
        // Kelas 22: nilai yang tidak muat di tipe kolom Postgres.
        code if code == "23514" || code.starts_with("22") => {
            Some("ada nilai di luar batas yang diizinkan")
        }
        _ => None,
    }
}

fn write_error(error: sqlx::Error, missing_ref: &str) -> Response {
    match write_problem(&error, missing_ref) {
        Some(reason) => invalid_input(reason),
        None => internal(error),
    }
}

async fn delete_row(
    pool: &PgPool,
    sql: &'static str,
    operator_id: Uuid,
    id: Uuid,
) -> ApiResult<StatusCode> {
    let done = sqlx::query(sql).bind(operator_id).bind(id).execute(pool).await;
    match done {
        Ok(done) if done.rows_affected() == 0 => Err(not_found()),
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(e) if sql_state(&e) == "23503" => Err(in_use()),
        Err(e) => Err(internal(e)),
    }
}

fn check(ok: bool, message: &str) -> ApiResult<()> {
    if ok { Ok(()) } else { Err(invalid_input(message)) }
}

const BAD_NAME: &str = "nama wajib diisi dan tidak boleh memuat karakter kontrol";

fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(char::is_control)
}

fn check_name(name: &str) -> ApiResult<()> {
    check(name_ok(name), BAD_NAME)
}
