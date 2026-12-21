use object_store::{ObjectStore, ObjectStoreExt, memory::InMemory, path::Path};
use seashift::agent::{LlmMessage, LlmResponse, ScriptedLlm};
use seashift::notice::{Confidence, parse_notice_response, read_and_save_notice, read_notice};
use serde_json::json;
use sqlx::{PgPool, types::Uuid};
use std::collections::HashSet;
use tokio_stream::StreamExt;

#[test]
fn parse_notice_response_validates_shape_and_deduplicates() {
    let rondo = Uuid::from_u128(101);
    let other_op_dest = Uuid::from_u128(202);
    let allowed = HashSet::from([rondo]);

    let ok_raw = format!(
        "```json\n{}\n```",
        json!({
            "closed_destination_ids": [rondo, rondo],
            "closed_vessel_types": ["open_deck", "open_deck"],
            "valid_from": "2027-01-10T07:00:00+07:00",
            "valid_until": "2027-01-12T07:00:00+07:00",
            "confidence": "high",
        })
    );
    let parsed = parse_notice_response(&ok_raw, &allowed).unwrap();
    assert_eq!(parsed.closed_destination_ids, vec![rondo]);
    assert_eq!(parsed.closed_vessel_types, vec!["open_deck"]);
    assert_eq!(parsed.valid_from.to_rfc3339(), "2027-01-10T00:00:00+00:00");
    assert_eq!(parsed.confidence, Confidence::High);

    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [other_op_dest], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"
    }).to_string(), &allowed).is_err());
    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": ["ferry"],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"
    }).to_string(), &allowed).is_err());
    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low"
    }).to_string(), &allowed).is_err());
}

async fn seed_sabang_operator(pool: &PgPool, name: &str) -> (Uuid, Uuid, Uuid) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(name).fetch_one(pool).await.unwrap();
    let rondo: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, 'Pulau Rondo', 'P.A.04') RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    let rubiah: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, 'Pulau Rubiah', 'P.A.04') RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    (op_id, rondo, rubiah)
}

#[sqlx::test]
async fn reads_ksop_sabang_notice_and_serves_read_notice_tool(pool: PgPool) {
    let store = InMemory::new();
    let (op_id, rondo_id, _) = seed_sabang_operator(&pool, "Sabang Bahari").await;
    let vision_json = json!({
        "closed_destination_ids": [rondo_id], "closed_vessel_types": ["open_deck"],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-12T00:00:00Z",
        "confidence": "high",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(format!("```json\n{vision_json}\n```")),
        tool_calls: vec![],
    })]);
    let saved = read_and_save_notice(
        &pool, &store, &llm, op_id, "image/png", b"contoh-foto-ksop".to_vec(),
    ).await.unwrap();

    assert_eq!(saved.status, "read");
    assert_eq!(saved.file_path, format!("notices/{op_id}/{}.png", saved.id));
    assert_eq!(saved.parsed.confidence, Confidence::High);
    assert!(matches!(
        &llm.seen_calls()[0][1],
        LlmMessage::UserAttachment { media_type, .. } if media_type == "image/png"
    ));
    let stored = store.get(&Path::from(saved.file_path.as_str())).await.unwrap().bytes().await.unwrap();
    assert_eq!(&stored[..], b"contoh-foto-ksop");

    let out = read_notice(&pool, op_id, &json!({"notice_id": saved.id})).await.unwrap();
    assert_eq!(out.output, vision_json);
}

#[sqlx::test]
async fn rejects_invalid_vision_output_without_saving_draft_or_object(pool: PgPool) {
    let store = InMemory::new();
    let (op1, rondo1, _) = seed_sabang_operator(&pool, "Operator A").await;
    let (_op2, rondo2, _) = seed_sabang_operator(&pool, "Operator B").await;

    let bad_cases = vec![
        json!({"closed_destination_ids": [rondo2], "closed_vessel_types": [],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"}),
        json!({"closed_destination_ids": [rondo1], "closed_vessel_types": ["ferry"],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"}),
        json!({"closed_destination_ids": [rondo1], "closed_vessel_types": [],
               "valid_from": "2027-01-12T00:00:00Z", "valid_until": "2027-01-10T00:00:00Z", "confidence": "low"}),
        json!({"closed_destination_ids": [], "closed_vessel_types": [],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low"}),
    ];

    for bad in bad_cases {
        let llm = ScriptedLlm::new(vec![Ok(LlmResponse { content: Some(bad.to_string()), tool_calls: vec![] })]);
        let res = read_and_save_notice(&pool, &store, &llm, op1, "image/png", b"img".to_vec()).await;
        assert!(res.is_err());
    }
    let llm_unused = ScriptedLlm::new(vec![]);
    assert!(read_and_save_notice(&pool, &store, &llm_unused, op1, "text/plain", b"x".to_vec()).await.is_err());
    assert!(read_and_save_notice(&pool, &store, &llm_unused, op1, "image/png", vec![]).await.is_err());

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sailing_notices WHERE operator_id = $1")
        .bind(op1).fetch_one(&pool).await.unwrap();
    assert_eq!(count, 0);
    assert!(store.list(None).next().await.is_none());
}

#[sqlx::test]
async fn read_notice_isolates_operator_and_accepts_pdf(pool: PgPool) {
    let store = InMemory::new();
    let (op1, rondo1, _) = seed_sabang_operator(&pool, "Operator A").await;
    let (op2, _, _) = seed_sabang_operator(&pool, "Operator B").await;
    let payload = json!({
        "closed_destination_ids": [rondo1], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse { content: Some(payload.to_string()), tool_calls: vec![] })]);
    let saved = read_and_save_notice(&pool, &store, &llm, op1, "application/pdf", b"%PDF-1.4".to_vec()).await.unwrap();

    assert_eq!(saved.file_path, format!("notices/{op1}/{}.pdf", saved.id));
    assert!(read_notice(&pool, op2, &json!({"notice_id": saved.id})).await.is_err());
    assert!(read_notice(&pool, op1, &json!({"notice_id": "bukan-uuid"})).await.is_err());
}
