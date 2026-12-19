use seashift::weather::{FixtureSource, poll};
use serde_json::{Value, json};
use sqlx::PgPool;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/bmkg_warnings.json")).expect("fixture harus JSON valid")
}
#[sqlx::test]
async fn successful_poll_stores_snapshot_with_its_warnings(pool: PgPool) {
    let snapshot = poll(&pool, &FixtureSource(Ok(fixture()))).await.unwrap().expect("ada snapshot");
    assert!(!snapshot.stale);

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM weather_warnings WHERE snapshot_id = $1")
        .bind(snapshot.id).fetch_one(&pool).await.unwrap();
    assert_eq!(count, 121);
}

#[sqlx::test]
async fn failed_poll_falls_back_to_last_good_snapshot_marked_stale(pool: PgPool) {
    let good = poll(&pool, &FixtureSource(Ok(fixture()))).await.unwrap().unwrap();
    let after = poll(&pool, &FixtureSource(Err("BMKG menjawab 403".into()))).await.unwrap().unwrap();

    assert_eq!(after.id, good.id);
    assert_eq!(after.fetched_at, good.fetched_at);
    assert!(after.stale);
}

#[sqlx::test]
async fn unreadable_response_is_kept_as_failed_snapshot(pool: PgPool) {
    let latest = poll(&pool, &FixtureSource(Ok(json!({"status": 403})))).await.unwrap();
    assert!(latest.is_none());

    let raw: Value = sqlx::query_scalar("SELECT raw FROM weather_snapshots WHERE NOT ok")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(raw["response"]["status"], 403)
}