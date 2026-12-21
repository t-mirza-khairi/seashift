use seashift::tenant::Tenant;
use sqlx::{PgPool,types::Uuid};

async fn operator(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
    .bind(name).fetch_one(pool).await.unwrap()
}

async fn vessel(pool: &PgPool, operator_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type,capacity, max_wave_m)
            VALUES ($1, 'KM Uji', 'open_deck', 12, 1.25) RETURNING id",
        
    ).bind(operator_id).fetch_one(pool).await.unwrap()
}

async fn route(pool: &PgPool, operator_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids)
        VALUES ($1, 'Rute Uji', ARRAY[gen_random_uuid()]) RETURNING id"
    ).bind(operator_id).fetch_one(pool).await.unwrap()
}

async fn trip(pool: &PgPool, operator_id: Uuid, route_id: Uuid,vessel_id:Uuid) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
        VALUES ($1, $2, $3, now() + interval '1 day') RETURNING id",
    ).bind(operator_id).bind(route_id).bind(vessel_id).fetch_one(pool).await
}

#[sqlx::test]
async fn trip_cannot_use_vessel_of_another_operator(pool: PgPool) {
    let weh = operator(&pool, "weh").await;
    let rubiah = operator(&pool, "rubiah").await;
    let weh_route = route(&pool, weh).await;
    let weh_vessel = vessel(&pool, weh).await;
    let rubiah_vessel = vessel(&pool, rubiah).await;

    trip(&pool, weh, weh_route, weh_vessel).await.unwrap();

    let err = trip(&pool, weh, weh_route, rubiah_vessel).await.unwrap_err();
    assert!(err.as_database_error().unwrap().is_foreign_key_violation());
}

#[sqlx::test]
async fn trip_cannot_use_route_of_another_operator(pool: PgPool) {
    let weh = operator(&pool, "weh").await;
    let rubiah = operator(&pool, "rubiah").await;
    let weh_vessel = vessel(&pool, weh).await;
    let rubiah_route = route(&pool, rubiah).await;
    
    let err = trip(&pool, weh, rubiah_route, weh_vessel).await.unwrap_err();
    assert!
    (err.as_database_error().unwrap().is_foreign_key_violation());
}

#[sqlx::test]
async fn participant_cannot_join_trip_of_another_operator(pool:PgPool) {
    let weh = operator(&pool, "weh").await;
    let rubiah = operator(&pool, "rubiah").await;
    let rubiah_route = route(&pool, rubiah).await;
    let rubiah_vessel = vessel(&pool, rubiah).await;
    let rubiah_trip = trip(&pool, rubiah, rubiah_route, rubiah_vessel).await.unwrap();

    let insert = "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid) VALUES ($1, $2, 'Ani', '6281234567890', 500000)";

    sqlx::query(insert).bind(rubiah).bind(rubiah_trip).execute(&pool).await.unwrap();

        let err = sqlx::query(insert).bind(weh).bind(rubiah_trip).execute(&pool).await.unwrap_err();
    assert!(err.as_database_error().unwrap().is_foreign_key_violation());
}

async fn destination(pool: &PgPool, operator_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
        VALUES ($1, 'Rubiah', 'P.A.04') RETURNING id",
    ).bind(operator_id).fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn route_only_accepts_own_destination(pool: PgPool) {
    let weh = operator(&pool, "weh").await;
    let rubiah = operator(&pool, "rubiah").await;
    let own = destination(&pool, weh).await;
    let foreign = destination(&pool, rubiah).await;
    let tenant = Tenant::new(pool.clone(), weh);

    assert!(tenant.owns_destinations(&[own, own]).await.unwrap());
    assert!(!tenant.owns_destinations(&[own, foreign]).await.unwrap());
}

#[sqlx::test]
async fn operator_has_one_policy_with_template_defaults(pool: PgPool) {
    let weh = operator(&pool, "weh").await;
    let insert = "INSERT INTO cancellation_policies (operator_id) VALUES ($1)
                  RETURNING weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice";

    let policy: (i32, i32, i32, String) = sqlx::query_as(insert).bind(weh).fetch_one(&pool).await.unwrap();
    assert_eq!(policy, (100, 110, 180, "voucher".to_string()));

    let err = sqlx::query(insert).bind(weh).execute(&pool).await.unwrap_err();
    assert!(err.as_database_error().unwrap().is_unique_violation());
}


