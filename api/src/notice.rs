use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use object_store::ObjectStore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, types::Uuid};
use std::collections::HashSet;

use crate::{
    agent::{LlmClient, LlmMessage, ToolOutput},
    storage,
};

pub const MAX_NOTICE_BYTES: usize = 10 * 1024 * 1024;
const ALLOWED_VESSEL_TYPES: &[&str] = &["open_deck", "cabin", "speedboat"];

const VISION_SYSTEM_PROMPT: &str = "\
Kamu mengekstrak Maklumat Pelayaran KSOP/Syahbandar menjadi JSON murni tanpa teks tambahan.
Format wajib:
{\"closed_destination_ids\":[\"<uuid>\"],\"closed_vessel_types\":[\"open_deck\"],\"valid_from\":\"ISO-8601\",\"valid_until\":\"ISO-8601\",\"confidence\":\"high\"|\"low\"}
Aturan:
1. Hanya gunakan UUID dari daftar Destinasi Operator yang diberikan.
2. Hanya gunakan jenis Kapal dari: open_deck, cabin, speedboat.
3. Isi confidence \"low\" bila dokumen buram atau sebagian informasi meragukan.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Confidence {
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct NoticeParsed {
    pub closed_destination_ids: Vec<Uuid>,
    pub closed_vessel_types: Vec<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SailingNotice {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub file_path: String,
    pub status: String,
    pub parsed: NoticeParsed,
}

fn validate_attachment(media_type: &str, bytes: &[u8]) -> Result<&'static str, String> {
    let ext = match media_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "application/pdf" => "pdf",
        other => return Err(format!("tipe berkas tidak didukung: {other}")),
    };
    if bytes.is_empty() || bytes.len() > MAX_NOTICE_BYTES {
        return Err("ukuran berkas harus antara 1 byte sampai 10 MB".into());
    }
    Ok(ext)
}

pub fn parse_notice_response(
    raw: &str,
    allowed_destinations: &HashSet<Uuid>,
) -> Result<NoticeParsed, String> {
    let trimmed = raw.trim();
    let json_str = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .map(str::trim)
        .unwrap_or(trimmed);

    let mut parsed: NoticeParsed = serde_json::from_str(json_str)
        .map_err(|e| format!("hasil vision bukan JSON Maklumat valid: {e}"))?;

    if parsed.valid_from >= parsed.valid_until {
        return Err("valid_from harus lebih awal dari valid_until".into());
    }

    let mut seen_dest = HashSet::new();
    for &id in &parsed.closed_destination_ids {
        if !allowed_destinations.contains(&id) {
            return Err(format!("Destinasi {id} bukan milik Operator"));
        }
    }
    parsed.closed_destination_ids.retain(|id| seen_dest.insert(*id));

    let mut seen_type = HashSet::new();
    for vt in &parsed.closed_vessel_types {
        if !ALLOWED_VESSEL_TYPES.contains(&vt.as_str()) {
            return Err(format!("jenis Kapal tidak dikenal: {vt}"));
        }
    }
    parsed.closed_vessel_types.retain(|vt| seen_type.insert(vt.clone()));

    if parsed.closed_destination_ids.is_empty() && parsed.closed_vessel_types.is_empty() {
        return Err("Maklumat wajib menutup minimal satu Destinasi atau jenis Kapal".into());
    }
    Ok(parsed)
}

pub async fn read_and_save_notice(
    pool: &PgPool,
    store: &impl ObjectStore,
    llm: &impl LlmClient,
    operator_id: Uuid,
    media_type: &str,
    bytes: Vec<u8>,
) -> Result<SailingNotice, String> {
    let ext = validate_attachment(media_type, &bytes)?;

    let destinations: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM destinations WHERE operator_id = $1 ORDER BY name ASC",
    )
    .bind(operator_id)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("gagal memuat Destinasi Operator: {e}"))?;

    let allowed: HashSet<Uuid> = destinations.iter().map(|(id, _)| *id).collect();
    let dest_list = destinations
        .iter()
        .map(|(id, name)| format!("- {name}: {id}"))
        .collect::<Vec<_>>()
        .join("\n");

    let messages = vec![
        LlmMessage::System { content: VISION_SYSTEM_PROMPT.into() },
        LlmMessage::UserAttachment {
            text: format!("Daftar Destinasi Operator:\n{dest_list}\n\nEkstrak Maklumat Pelayaran ini."),
            media_type: media_type.into(),
            data_base64: STANDARD.encode(&bytes),
        },
    ];

    let res = llm.chat(&messages, &[]).await?;
    let raw = res.content.as_deref().ok_or("response vision kosong")?;
    let parsed = parse_notice_response(raw, &allowed)?;

    let id = Uuid::new_v4();
    let file_path = storage::put_notice(store, operator_id, id, ext, bytes)
        .await
        .map_err(|e| format!("gagal simpan berkas Maklumat: {e}"))?;

    sqlx::query(
        "INSERT INTO sailing_notices
             (id, operator_id, file_path, status, closed_destination_ids, closed_vessel_types,
              valid_from, valid_until, confidence)
         VALUES ($1, $2, $3, 'read', $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(operator_id)
    .bind(&file_path)
    .bind(&parsed.closed_destination_ids)
    .bind(&parsed.closed_vessel_types)
    .bind(parsed.valid_from)
    .bind(parsed.valid_until)
    .bind(parsed.confidence)
    .execute(pool)
    .await
    .map_err(|e| format!("gagal simpan draf Maklumat: {e}"))?;

    Ok(SailingNotice { id, operator_id, file_path, status: "read".into(), parsed })
}

pub async fn read_notice(
    pool: &PgPool,
    operator_id: Uuid,
    args: &Value,
) -> Result<ToolOutput, String> {
    let raw_id = args.get("notice_id").and_then(Value::as_str).ok_or("notice_id wajib diisi")?;
    let notice_id = Uuid::parse_str(raw_id).map_err(|_| "notice_id bukan UUID valid")?;

    let parsed: NoticeParsed = sqlx::query_as(
        "SELECT closed_destination_ids, closed_vessel_types, valid_from, valid_until, confidence
         FROM sailing_notices
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(notice_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("gagal baca Maklumat: {e}"))?
    .ok_or("Maklumat tidak ditemukan")?;

    let output = serde_json::to_value(&parsed)
        .map_err(|e| format!("gagal serialisasi Maklumat: {e}"))?;
    let conf = match parsed.confidence {
        Confidence::High => "high",
        Confidence::Low => "low",
    };

    Ok(ToolOutput {
        output,
        args_summary: format!("Maklumat {notice_id}"),
        result_summary: format!(
            "{} Destinasi, {} jenis Kapal ditutup (confidence: {conf})",
            parsed.closed_destination_ids.len(),
            parsed.closed_vessel_types.len(),
        ),
    })
}
