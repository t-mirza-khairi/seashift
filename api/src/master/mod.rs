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
pub use policy::{
    CancelDefaultChoice, CancellationPolicy, MAX_VOUCHER_VALID_DAYS, MAX_VOUCHER_VALUE_PCT,
    get_policy, update_policy,
};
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
use sqlx::{PgConnection, PgExecutor, types::Uuid};

use crate::{api_error, cases, internal, invalid_input};

/// Batas atas panjang nama master data setelah trim, menjaga ukuran teks tetap wajar.
pub const MAX_NAME_CHARS: usize = 120;
/// Batas atas nominal rupiah per item agar perkalian persentase dan penjumlahan di `cash.rs` tidak overflow `i64`.
pub const MAX_RUPIAH: i64 = 1_000_000_000;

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

async fn delete_row<'e>(
    executor: impl PgExecutor<'e>,
    sql: &'static str,
    operator_id: Uuid,
    id: Uuid,
) -> ApiResult<StatusCode> {
    let done = sqlx::query(sql).bind(operator_id).bind(id).execute(executor).await;
    match done {
        Ok(done) if done.rows_affected() == 0 => Err(not_found()),
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(e) if sql_state(&e) == "23503" => Err(in_use()),
        Err(e) => Err(internal(e)),
    }
}

async fn reject_if_in_case(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
) -> ApiResult<()> {
    if cases::trip_is_locked(conn, operator_id, trip_id)
        .await
        .map_err(internal)?
    {
        return Err(api_error(
            StatusCode::CONFLICT,
            "trip_in_case",
            "Trip sedang ditangani Kasus, jadi belum bisa diubah",
        ));
    }
    Ok(())
}

fn check(ok: bool, message: &str) -> ApiResult<()> {
    if ok { Ok(()) } else { Err(invalid_input(message)) }
}

const BAD_NAME: &str = "nama wajib diisi dan tidak boleh memuat karakter kontrol";
const NAME_TOO_LONG: &str = "nama maksimal 120 karakter";

fn validate_name(name: &str) -> Result<(), &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || name.contains(char::is_control) {
        Err(BAD_NAME)
    } else if trimmed.chars().count() > MAX_NAME_CHARS {
        Err(NAME_TOO_LONG)
    } else {
        Ok(())
    }
}

fn check_name(name: &str) -> ApiResult<()> {
    validate_name(name).map_err(invalid_input)
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_NAME_CHARS, MAX_RUPIAH, MAX_VOUCHER_VALUE_PCT, ParticipantInput, validate_name,
    };
    use crate::cash::{
        self, CancellationPolicy, Participant, ParticipantChoice, TripOptionKind, VendorCost,
    };

    #[test]
    fn name_validation_enforces_length_and_control_char_limits() {
        let exact = "a".repeat(MAX_NAME_CHARS);
        let padded = format!("  {exact}  ");
        let too_long = "a".repeat(MAX_NAME_CHARS + 1);

        assert!(validate_name(&exact).is_ok());
        assert!(validate_name(&padded).is_ok());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("KM\nWeh").is_err());
        assert!(validate_name(&too_long).is_err());
    }

    #[test]
    fn participant_validation_enforces_amount_paid_and_name_upper_bounds() {
        let mut input = ParticipantInput {
            name: "Rina Putri".into(),
            whatsapp: "6281234567890".into(),
            amount_paid: MAX_RUPIAH,
            return_date: None,
        };
        assert!(input.validate().is_ok());

        input.amount_paid = MAX_RUPIAH + 1;
        assert!(input.validate().is_err());

        input.amount_paid = i64::MAX;
        assert!(input.validate().is_err());

        input.amount_paid = 500_000;
        input.name = "x".repeat(MAX_NAME_CHARS + 1);
        assert!(input.validate().is_err());
    }

    #[test]
    fn max_master_bounds_never_overflow_cash_simulation() {
        let policy = CancellationPolicy {
            weather_refund_pct: 100,
            voucher_value_pct: MAX_VOUCHER_VALUE_PCT as u32,
            cancel_default_choice: ParticipantChoice::Voucher,
        };
        let participants: Vec<Participant> = (0..100)
            .map(|_| Participant {
                amount_paid: MAX_RUPIAH,
                return_date: None,
            })
            .collect();
        let vendor_costs = [
            VendorCost { amount: MAX_RUPIAH, refundable: true },
            VendorCost { amount: MAX_RUPIAH, refundable: false },
        ];

        let reroute = cash::simulate_cash(
            TripOptionKind::Reroute { extra_cost: MAX_RUPIAH },
            &participants,
            &vendor_costs,
            &policy,
        );
        assert!(reroute.is_ok(), "reroute tidak boleh overflow: {reroute:?}");

        let cancel = cash::simulate_cash(
            TripOptionKind::Cancel,
            &participants,
            &vendor_costs,
            &policy,
        );
        assert!(cancel.is_ok(), "cancel tidak boleh overflow: {cancel:?}");
    }
}
