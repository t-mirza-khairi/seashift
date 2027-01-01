//! Impor CSV Trip dan Peserta. Bentuk request/response: docs/openapi.yml.
//! Baris valid disimpan; baris gagal dilaporkan dengan nomor baris dan alasannya.

use std::str::FromStr;

use axum::{
    Json,
    extract::{Multipart, State, multipart::MultipartRejection},
    response::Response,
};
use chrono::{DateTime, Utc};
use csv::StringRecord;
use serde::Serialize;
use sqlx::{PgConnection, types::Uuid};

use crate::{
    AppState, cases, internal, invalid_input,
    master::{self, ParticipantInput},
    session::SessionUser,
};

pub const MAX_CSV_ROWS: usize = 500;
const TRIP_COLUMNS: &[&str] = &["route", "vessel", "departure_at"];
const PARTICIPANT_COLUMNS: &[&str] =
    &["route", "vessel", "departure_at", "name", "whatsapp", "amount_paid", "return_date"];

#[derive(Clone, Copy)]
enum Kind {
    Trips,
    Participants,
}

#[derive(Serialize)]
pub struct Imported {
    imported: usize,
    failed: Vec<FailedRow>,
}

#[derive(Serialize)]
struct FailedRow {
    row: u64,
    reason: String,
}

enum RowError {
    Reason(String),
    Db(sqlx::Error),
}

impl From<String> for RowError {
    fn from(reason: String) -> Self {
        Self::Reason(reason)
    }
}

impl From<sqlx::Error> for RowError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

struct Row<'a> {
    headers: &'a StringRecord,
    record: &'a StringRecord,
}

impl Row<'_> {
    fn text(&self, column: &str) -> &str {
        let index = self.headers.iter().position(|h| h == column);
        index.and_then(|i| self.record.get(i)).unwrap_or_default()
    }

    fn parse<T: FromStr>(&self, column: &str, example: &str) -> Result<T, String> {
        let value = self.text(column).parse();
        value.map_err(|_| format!("{column} tidak valid, contoh: {example}"))
    }

    fn departure_at(&self) -> Result<DateTime<Utc>, String> {
        self.parse("departure_at", "2027-01-10T07:00:00+07:00")
    }
}

/// Tepat satu data yang cocok; nama boleh kembar, jadi yang ambigu ditolak.
fn only_match(ids: &[Uuid], what: &str) -> Result<Uuid, String> {
    match ids {
        [id] => Ok(*id),
        [] => Err(format!("{what} tidak ditemukan")),
        _ => Err(format!("ada lebih dari satu {what} yang cocok")),
    }
}

async fn import_trip(conn: &mut PgConnection, operator_id: Uuid, row: Row<'_>) -> Result<(), RowError> {
    let departure_at = row.departure_at()?;
    let routes = sqlx::query_scalar("SELECT id FROM routes WHERE operator_id = $1 AND name = $2")
        .bind(operator_id)
        .bind(row.text("route"))
        .fetch_all(&mut *conn)
        .await?;
    let route_id = only_match(&routes, "Rute")?;
    let vessels = sqlx::query_scalar("SELECT id FROM vessels WHERE operator_id = $1 AND name = $2")
        .bind(operator_id)
        .bind(row.text("vessel"))
        .fetch_all(&mut *conn)
        .await?;
    let vessel_id = only_match(&vessels, "Kapal")?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM trips
         WHERE operator_id = $1 AND route_id = $2 AND vessel_id = $3 AND departure_at = $4)",
    )
    .bind(operator_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(departure_at)
    .fetch_one(&mut *conn)
    .await?;
    if exists {
        return Err("Trip sudah ada".to_string().into());
    }
    master::insert_trip(conn, operator_id, route_id, vessel_id, departure_at).await?;
    Ok(())
}

async fn import_participant(
    conn: &mut PgConnection,
    operator_id: Uuid,
    row: Row<'_>,
) -> Result<(), RowError> {
    let departure_at = row.departure_at()?;
    let input = ParticipantInput {
        name: row.text("name").to_string(),
        whatsapp: row.text("whatsapp").to_string(),
        amount_paid: row.parse("amount_paid", "500000")?,
        return_date: match row.text("return_date") {
            "" => None,
            _ => Some(row.parse("return_date", "2027-01-12")?),
        },
    };
    input.validate().map_err(str::to_string)?;
    let trips = sqlx::query_scalar(
        "SELECT trips.id FROM trips
         JOIN routes ON routes.operator_id = trips.operator_id AND routes.id = trips.route_id
         JOIN vessels ON vessels.operator_id = trips.operator_id AND vessels.id = trips.vessel_id
         WHERE trips.operator_id = $1 AND routes.name = $2 AND vessels.name = $3
             AND trips.departure_at = $4",
    )
    .bind(operator_id)
    .bind(row.text("route"))
    .bind(row.text("vessel"))
    .bind(departure_at)
    .fetch_all(&mut *conn)
    .await?;
    let trip_id = only_match(&trips, "Trip")?;
    if cases::trip_is_locked(conn, operator_id, trip_id).await? {
        return Err("Trip sedang ditangani Kasus, jadi belum bisa diubah".to_string().into());
    }
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM participants
         WHERE operator_id = $1 AND trip_id = $2 AND name = $3 AND whatsapp = $4)",
    )
    .bind(operator_id)
    .bind(trip_id)
    .bind(&input.name)
    .bind(&input.whatsapp)
    .fetch_one(&mut *conn)
    .await?;
    if exists {
        return Err("Peserta sudah ada di Trip ini".to_string().into());
    }
    master::insert_participant(conn, operator_id, trip_id, input).await?;
    Ok(())
}

fn bad_form() -> Response {
    invalid_input("isi request tidak valid")
}

async fn read_form(mut form: Multipart) -> Result<(Kind, Vec<u8>), Response> {
    let (mut kind, mut file) = (None, None);
    while let Some(field) = form.next_field().await.map_err(|_| bad_form())? {
        match field.name() {
            Some("kind") => {
                kind = match field.text().await.map_err(|_| bad_form())?.as_str() {
                    "trips" => Some(Kind::Trips),
                    "participants" => Some(Kind::Participants),
                    _ => None,
                }
            }
            Some("file") => file = Some(field.bytes().await.map_err(|_| bad_form())?.to_vec()),
            _ => {}
        }
    }
    let kind = kind.ok_or_else(|| invalid_input("kind harus trips atau participants"))?;
    let file = file.ok_or_else(|| invalid_input("file wajib diisi"))?;
    Ok((kind, file))
}

fn unreadable_row(error: &csv::Error) -> String {
    match error.kind() {
        csv::ErrorKind::UnequalLengths { .. } => "jumlah kolom tidak sama dengan baris judul",
        csv::ErrorKind::Utf8 { .. } => "teks bukan UTF-8",
        _ => "baris tidak bisa dibaca",
    }
    .to_string()
}

/// Posisi dari crate csv dicatat sebelum sisa CRLF dan baris kosong dilewati, jadi `\n`-nya ditambahkan.
fn line_number(file: &[u8], position: &csv::Position) -> u64 {
    let rest = file.get(position.byte() as usize..).unwrap_or_default();
    let skipped = rest.iter().take_while(|b| matches!(b, b'\r' | b'\n')).filter(|b| **b == b'\n');
    position.line() + skipped.count() as u64
}

pub async fn import_csv(
    State(state): State<AppState>,
    user: SessionUser,
    form: Result<Multipart, MultipartRejection>,
) -> Result<Json<Imported>, Response> {
    let (kind, file) = read_form(form.map_err(|_| bad_form())?).await?;
    let columns = match kind {
        Kind::Trips => TRIP_COLUMNS,
        Kind::Participants => PARTICIPANT_COLUMNS,
    };
    // Excel berlokal Indonesia mengekspor CSV dengan titik koma.
    let header_line = file.split(|b| *b == b'\n').next().unwrap_or_default();
    let delimiter = if header_line.contains(&b';') { b';' } else { b',' };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .trim(csv::Trim::All)
        .from_reader(file.as_slice());
    let headers = reader
        .headers()
        .map_err(|_| invalid_input("baris judul tidak bisa dibaca, simpan file sebagai CSV UTF-8"))?
        .clone();
    if let Some(missing) = columns.iter().find(|c| !headers.iter().any(|h| h == **c)) {
        return Err(invalid_input(&format!("kolom {missing} tidak ada di baris judul")));
    }

    let mut records = Vec::new();
    for record in reader.records() {
        // Excel sering menyisakan baris kosong (",,,") di akhir file; jangan ikut dihitung ke batas.
        if let Ok(ref row) = record
            && row.iter().all(str::is_empty)
        {
            continue;
        }
        if records.len() >= MAX_CSV_ROWS {
            return Err(invalid_input(&format!(
                "jumlah baris maksimal {MAX_CSV_ROWS} per impor CSV"
            )));
        }
        records.push(record);
    }

    // Satu transaksi dengan savepoint per baris: kesalahan server tidak meninggalkan impor setengah jadi.
    let mut tx = state.pool.begin().await.map_err(internal)?;
    // Impor bersamaan dari Operator yang sama antre, supaya cek "sudah ada" tidak balapan.
    sqlx::query("SELECT 1 FROM operators WHERE id = $1 FOR NO KEY UPDATE")
        .bind(user.operator_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    let mut result = Imported { imported: 0, failed: vec![] };
    for record in records {
        let position = match &record {
            Ok(record) => record.position(),
            Err(error) => error.position(),
        };
        let line = position.map_or(0, |p| line_number(&file, p));
        let record = match record {
            Ok(record) => record,
            Err(error) => {
                result.failed.push(FailedRow { row: line, reason: unreadable_row(&error) });
                continue;
            }
        };
        let row = Row { headers: &headers, record: &record };
        let mut savepoint = sqlx::Acquire::begin(&mut *tx).await.map_err(internal)?;
        let done = match kind {
            Kind::Trips => import_trip(&mut savepoint, user.operator_id, row).await,
            Kind::Participants => import_participant(&mut savepoint, user.operator_id, row).await,
        };
        let reason = match done {
            Ok(()) => {
                savepoint.commit().await.map_err(internal)?;
                result.imported += 1;
                continue;
            }
            Err(RowError::Reason(reason)) => reason,
            Err(RowError::Db(error)) => match master::write_problem(&error, "data terkait tidak ditemukan") {
                Some(reason) => reason.to_string(),
                None => return Err(internal(error)),
            },
        };
        savepoint.rollback().await.map_err(internal)?;
        result.failed.push(FailedRow { row: line, reason });
    }
    tx.commit().await.map_err(internal)?;
    Ok(Json(result))
}
