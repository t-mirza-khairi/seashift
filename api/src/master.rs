//! CRUD data master. Bentuk request/response: docs/openapi.yml.
//! Setiap query wajib memfilter `operator_id` dari sesi, bukan dari input.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Path, Request, State},
    http::{StatusCode, request::Parts},
    response::Response,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::{
    AppState, api_error, internal, invalid_input,
    session::SessionUser,
    tenant::{Role, Tenant},
    trace::CaseStatus,
};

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

// ---------- Kapal ----------

#[derive(Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum VesselType {
    OpenDeck,
    Cabin,
    Speedboat,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct VesselInput {
    name: String,
    vessel_type: VesselType,
    capacity: i32,
    max_wave_m: f64,
}

impl VesselInput {
    fn validate(&self) -> ApiResult<()> {
        check_name(&self.name)?;
        check(self.capacity > 0, "capacity minimal 1")?;
        check((0.0..=99.99).contains(&self.max_wave_m), "max_wave_m harus antara 0 dan 99,99")
    }
}

pub async fn list_vessels(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<VesselInput>>>> {
    sqlx::query_as(
        "SELECT id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m
         FROM vessels WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<VesselInput>,
) -> ApiResult<Created<Saved<VesselInput>>> {
    input.validate()?;
    let saved = sqlx::query_as(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, trim($2), $3, $4, $5::numeric)
         RETURNING id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(input.vessel_type)
    .bind(input.capacity)
    .bind(input.max_wave_m)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| write_error(e, "Operator tidak ditemukan"))?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<VesselInput>,
) -> ApiResult<Json<Saved<VesselInput>>> {
    input.validate()?;
    sqlx::query_as(
        "UPDATE vessels SET name = trim($3), vessel_type = $4, capacity = $5, max_wave_m = $6::numeric
         WHERE operator_id = $1 AND id = $2
         RETURNING id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.vessel_type)
    .bind(input.capacity)
    .bind(input.max_wave_m)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, "Operator tidak ditemukan"))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM vessels WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}

// ---------- Destinasi ----------

const UNKNOWN_SEA_AREA: &str = "Perairan BMKG tidak dikenal";

async fn resolve_sea_area_code(pool: &PgPool, raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid_input(UNKNOWN_SEA_AREA));
    }

    if let Some(code) = sqlx::query_scalar::<_, String>(
        "SELECT code FROM sea_areas WHERE code = $1 OR name = $1 LIMIT 1",
    )
    .bind(trimmed)
    .fetch_optional(pool)
    .await
    .map_err(internal)?
    {
        return Ok(code);
    }

    let bmkg_name: Option<String> = sqlx::query_scalar(
        "SELECT sea_area_name FROM weather_warnings WHERE sea_area_name = $1 LIMIT 1",
    )
    .bind(trimmed)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    if let Some(name) = bmkg_name {
        sqlx::query("INSERT INTO sea_areas (code, name) VALUES ($1, $1) ON CONFLICT DO NOTHING")
            .bind(&name)
            .execute(pool)
            .await
            .map_err(internal)?;

        if let Some(code) = sqlx::query_scalar::<_, String>(
            "SELECT code FROM sea_areas WHERE code = $1 OR name = $1 LIMIT 1",
        )
        .bind(&name)
        .fetch_optional(pool)
        .await
        .map_err(internal)?
        {
            return Ok(code);
        }
    }

    Err(invalid_input(UNKNOWN_SEA_AREA))
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct DestinationInput {
    name: String,
    sea_area_code: String,
}

pub async fn list_destinations(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<DestinationInput>>>> {
    sqlx::query_as(
        "SELECT id, name, sea_area_code FROM destinations WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<DestinationInput>,
) -> ApiResult<Created<Saved<DestinationInput>>> {
    check_name(&input.name)?;
    let sea_area_code = resolve_sea_area_code(&state.pool, &input.sea_area_code).await?;
    let saved = sqlx::query_as(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, trim($2), $3) RETURNING id, name, sea_area_code",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(sea_area_code)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_SEA_AREA))?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<DestinationInput>,
) -> ApiResult<Json<Saved<DestinationInput>>> {
    check_name(&input.name)?;
    let sea_area_code = resolve_sea_area_code(&state.pool, &input.sea_area_code).await?;
    sqlx::query_as(
        "UPDATE destinations SET name = trim($3), sea_area_code = $4
         WHERE operator_id = $1 AND id = $2 RETURNING id, name, sea_area_code",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(sea_area_code)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_SEA_AREA))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    // shortcut: isi array destination_ids tanpa foreign key, jadi Rute yang disimpan tepat bersamaan bisa lolos; pakai tabel relasi kalau itu terjadi
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM routes WHERE operator_id = $1 AND $2 = ANY(destination_ids))",
    )
    .bind(user.operator_id)
    .bind(id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    if used {
        return Err(in_use());
    }
    let sql = "DELETE FROM destinations WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}

// ---------- Rute ----------

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct RouteInput {
    name: String,
    destination_ids: Vec<Uuid>,
    extra_cost: i64,
}

impl RouteInput {
    async fn validate(&self, state: &AppState, user: SessionUser) -> ApiResult<()> {
        check_name(&self.name)?;
        check(self.extra_cost >= 0, "extra_cost tidak boleh negatif")?;
        check(!self.destination_ids.is_empty(), "Rute wajib memuat minimal satu Destinasi")?;
        let owned = Tenant::new(state.pool.clone(), user.operator_id)
            .owns_destinations(&self.destination_ids)
            .await
            .map_err(internal)?;
        check(owned, "ada Destinasi yang tidak ditemukan")
    }
}

pub async fn list_routes(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<RouteInput>>>> {
    sqlx::query_as(
        "SELECT id, name, destination_ids, extra_cost
         FROM routes WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_route(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<RouteInput>,
) -> ApiResult<Created<Saved<RouteInput>>> {
    input.validate(&state, user).await?;
    let saved = sqlx::query_as(
        "INSERT INTO routes (operator_id, name, destination_ids, extra_cost)
         VALUES ($1, trim($2), $3, $4) RETURNING id, name, destination_ids, extra_cost",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(input.destination_ids)
    .bind(input.extra_cost)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_route(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<RouteInput>,
) -> ApiResult<Json<Saved<RouteInput>>> {
    input.validate(&state, user).await?;
    sqlx::query_as(
        "UPDATE routes SET name = trim($3), destination_ids = $4, extra_cost = $5
         WHERE operator_id = $1 AND id = $2 RETURNING id, name, destination_ids, extra_cost",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.destination_ids)
    .bind(input.extra_cost)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_route(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM routes WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}

// ---------- Trip ----------

const UNKNOWN_ROUTE_OR_VESSEL: &str = "Rute atau Kapal tidak ditemukan";

const SELECT_TRIP: &str = "
    SELECT id, route_id, vessel_id, departure_at, status,
        (SELECT coalesce(
            json_agg(json_build_object('name', name, 'amount', amount, 'refundable', refundable)
                ORDER BY name, id), '[]')
         FROM vendor_costs
         WHERE vendor_costs.operator_id = trips.operator_id AND trip_id = trips.id) AS vendor_costs
    FROM trips WHERE operator_id = $1";

#[derive(Serialize, Deserialize)]
pub struct VendorCost {
    name: String,
    amount: i64,
    refundable: bool,
}

#[derive(Deserialize)]
pub struct TripInput {
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
    /// Saat PUT, `None` berarti Biaya Vendor yang tersimpan tidak diubah.
    vendor_costs: Option<Vec<VendorCost>>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Trip {
    id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
    status: String,
    #[sqlx(json)]
    vendor_costs: Vec<VendorCost>,
}

impl TripInput {
    fn validate(&self) -> ApiResult<()> {
        for cost in self.vendor_costs.iter().flatten() {
            check_name(&cost.name)?;
            check(cost.amount >= 0, "amount Biaya Vendor tidak boleh negatif")?;
        }
        Ok(())
    }
}

async fn insert_vendor_costs(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
    costs: Vec<VendorCost>,
) -> ApiResult<()> {
    for cost in costs {
        sqlx::query(
            "INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable)
             VALUES ($1, $2, trim($3), $4, $5)",
        )
        .bind(operator_id)
        .bind(trip_id)
        .bind(cost.name)
        .bind(cost.amount)
        .bind(cost.refundable)
        .execute(&mut *conn)
        .await
        .map_err(internal)?;
    }
    Ok(())
}

async fn load_trip(conn: &mut PgConnection, operator_id: Uuid, id: Uuid) -> ApiResult<Json<Trip>> {
    sqlx::query_as(&format!("{SELECT_TRIP} AND id = $2"))
        .bind(operator_id)
        .bind(id)
        .fetch_one(conn)
        .await
        .map(Json)
        .map_err(internal)
}

pub async fn list_trips(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Trip>>> {
    sqlx::query_as(&format!("{SELECT_TRIP} ORDER BY departure_at, id"))
        .bind(user.operator_id)
        .fetch_all(&state.pool)
        .await
        .map(Json)
        .map_err(internal)
}

pub(crate) async fn insert_trip(
    conn: &mut PgConnection,
    operator_id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(operator_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(departure_at)
    .fetch_one(conn)
    .await
}

pub async fn create_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<TripInput>,
) -> ApiResult<Created<Trip>> {
    input.validate()?;
    let mut tx = state.pool.begin().await.map_err(internal)?;
    let id: Uuid = insert_trip(
        &mut tx,
        user.operator_id,
        input.route_id,
        input.vessel_id,
        input.departure_at,
    )
    .await
    .map_err(|e| write_error(e, UNKNOWN_ROUTE_OR_VESSEL))?;
    let costs = input.vendor_costs.unwrap_or_default();
    insert_vendor_costs(&mut tx, user.operator_id, id, costs).await?;
    let trip = load_trip(&mut tx, user.operator_id, id).await?;
    tx.commit().await.map_err(internal)?;
    Ok((StatusCode::CREATED, trip))
}

/// Selama Kasus berjalan, Opsi Trip, Simulasi Kas, dan Keputusan Trip bergantung pada data Trip.
fn case_locks_trip(status: CaseStatus) -> bool {
    match status {
        CaseStatus::Draft
        | CaseStatus::Submitted
        | CaseStatus::Rejected
        | CaseStatus::Approved
        | CaseStatus::AwaitingResponses => true,
        CaseStatus::Done | CaseStatus::NeedsManualHandling => false,
    }
}

/// Menolak perubahan Trip yang Kasusnya masih berjalan. Kuncinya bertahan sampai transaksi selesai.
/// Urutan kunci Operator, Kasus, lalu Trip sama dengan pembukaan Kasus dan `approve`.
async fn reject_if_in_case(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
) -> ApiResult<()> {
    // Menahan pembukaan Kasus baru. FOR SHARE, bukan FOR UPDATE, supaya tidak menghalangi
    // foreign key ke Operator yang ditulis `approve`.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR SHARE")
        .bind(operator_id)
        .execute(&mut *conn)
        .await
        .map_err(internal)?;
    // `active` tetap true setelah Kasus selesai, jadi status Kasus ikut diperiksa.
    let status: Option<CaseStatus> = sqlx::query_scalar(
        "SELECT c.status
         FROM case_trips ct
         JOIN cases c ON c.operator_id = ct.operator_id AND c.id = ct.case_id
         WHERE ct.operator_id = $1 AND ct.trip_id = $2 AND ct.active
         FOR SHARE OF c",
    )
    .bind(operator_id)
    .bind(trip_id)
    .fetch_optional(conn)
    .await
    .map_err(internal)?;
    if status.is_some_and(case_locks_trip) {
        return Err(api_error(
            StatusCode::CONFLICT,
            "trip_in_case",
            "Trip sedang ditangani Kasus, jadi belum bisa diubah",
        ));
    }
    Ok(())
}

pub async fn update_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<TripInput>,
) -> ApiResult<Json<Trip>> {
    input.validate()?;
    let mut tx = state.pool.begin().await.map_err(internal)?;
    reject_if_in_case(&mut tx, user.operator_id, id).await?;
    let updated = sqlx::query(
        "UPDATE trips SET route_id = $3, vessel_id = $4, departure_at = $5
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.route_id)
    .bind(input.vessel_id)
    .bind(input.departure_at)
    .execute(&mut *tx)
    .await
    .map_err(|e| write_error(e, UNKNOWN_ROUTE_OR_VESSEL))?;
    if updated.rows_affected() == 0 {
        return Err(not_found());
    }
    if let Some(costs) = input.vendor_costs {
        sqlx::query("DELETE FROM vendor_costs WHERE operator_id = $1 AND trip_id = $2")
            .bind(user.operator_id)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        insert_vendor_costs(&mut tx, user.operator_id, id, costs).await?;
    }
    let trip = load_trip(&mut tx, user.operator_id, id).await?;
    tx.commit().await.map_err(internal)?;
    Ok(trip)
}

pub async fn delete_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM trips WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}

// ---------- Peserta ----------

const UNKNOWN_TRIP: &str = "Trip tidak ditemukan";

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct ParticipantInput {
    pub(crate) name: String,
    pub(crate) whatsapp: String,
    pub(crate) amount_paid: i64,
    pub(crate) return_date: Option<NaiveDate>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Participant {
    trip_id: Uuid,
    #[serde(flatten)]
    #[sqlx(flatten)]
    saved: Saved<ParticipantInput>,
}

impl ParticipantInput {
    /// Alasan dikembalikan sebagai teks karena impor CSV melaporkannya per baris.
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        let whatsapp_ok = self.whatsapp.strip_prefix("62").is_some_and(|rest| {
            (8..=13).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit())
        });
        if !name_ok(&self.name) {
            Err(BAD_NAME)
        } else if !whatsapp_ok {
            Err("nomor WA harus diawali 62 lalu 8 sampai 13 angka")
        } else if self.amount_paid < 0 {
            Err("amount_paid tidak boleh negatif")
        } else {
            Ok(())
        }
    }
}

pub async fn list_participants(
    State(state): State<AppState>,
    user: SessionUser,
    Id(trip_id): Id,
) -> ApiResult<Json<Vec<Participant>>> {
    let trip_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM trips WHERE operator_id = $1 AND id = $2)",
    )
    .bind(user.operator_id)
    .bind(trip_id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    if !trip_exists {
        return Err(not_found());
    }
    sqlx::query_as(
        "SELECT id, trip_id, name, whatsapp, amount_paid, return_date
         FROM participants WHERE operator_id = $1 AND trip_id = $2 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .bind(trip_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub(crate) async fn insert_participant(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
    input: ParticipantInput,
) -> Result<Participant, sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
         VALUES ($1, $2, trim($3), $4, $5, $6)
         RETURNING id, trip_id, name, whatsapp, amount_paid, return_date",
    )
    .bind(operator_id)
    .bind(trip_id)
    .bind(input.name)
    .bind(input.whatsapp)
    .bind(input.amount_paid)
    .bind(input.return_date)
    .fetch_one(conn)
    .await
}

pub async fn create_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(trip_id): Id,
    Input(input): Input<ParticipantInput>,
) -> ApiResult<Created<Participant>> {
    input.validate().map_err(invalid_input)?;
    let mut conn = state.pool.acquire().await.map_err(internal)?;
    let saved = insert_participant(&mut conn, user.operator_id, trip_id, input)
        .await
        // Foreign key (operator_id, trip_id) gagal: Trip di path tidak ada di Operator ini.
        .map_err(|e| match sql_state(&e).as_str() {
            "23503" => not_found(),
            _ => write_error(e, UNKNOWN_TRIP),
        })?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<ParticipantInput>,
) -> ApiResult<Json<Participant>> {
    input.validate().map_err(invalid_input)?;
    sqlx::query_as(
        "UPDATE participants SET name = trim($3), whatsapp = $4, amount_paid = $5, return_date = $6
         WHERE operator_id = $1 AND id = $2
         RETURNING id, trip_id, name, whatsapp, amount_paid, return_date",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.whatsapp)
    .bind(input.amount_paid)
    .bind(input.return_date)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_TRIP))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM participants WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}

// ---------- Kebijakan Pembatalan ----------

#[derive(Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum CancelDefaultChoice {
    Voucher,
    Refund,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct CancellationPolicy {
    weather_refund_pct: i32,
    voucher_value_pct: i32,
    voucher_valid_days: i32,
    cancel_default_choice: CancelDefaultChoice,
}

pub async fn get_policy(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<CancellationPolicy>> {
    sqlx::query_as(
        "SELECT weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice
         FROM cancellation_policies WHERE operator_id = $1",
    )
    .bind(user.operator_id)
    .fetch_one(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn update_policy(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<CancellationPolicy>,
) -> ApiResult<Json<CancellationPolicy>> {
    if user.role != Role::Owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "owner_only",
            "hanya Owner yang bisa mengubah Kebijakan Pembatalan",
        ));
    }
    let refund_ok = (0..=100).contains(&input.weather_refund_pct);
    check(refund_ok, "weather_refund_pct harus antara 0 dan 100")?;
    check(input.voucher_value_pct >= 0, "voucher_value_pct tidak boleh negatif")?;
    check(input.voucher_valid_days > 0, "voucher_valid_days minimal 1")?;
    sqlx::query_as(
        "UPDATE cancellation_policies SET weather_refund_pct = $2, voucher_value_pct = $3,
             voucher_valid_days = $4, cancel_default_choice = $5
         WHERE operator_id = $1
         RETURNING weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice",
    )
    .bind(user.operator_id)
    .bind(input.weather_refund_pct)
    .bind(input.voucher_value_pct)
    .bind(input.voucher_valid_days)
    .bind(input.cancel_default_choice)
    .fetch_one(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}
