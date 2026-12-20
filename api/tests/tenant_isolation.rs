use seashift::tenant::{Role, Tenant};
use chrono::{Duration, Utc};
use sqlx::{PgPool, types::Uuid};

async fn seed(pool: &PgPool, name: &str) -> (Tenant,Uuid) {
    let operator_id:Uuid = sqlx::query_scalar("INSERT INTO
operators (name) VALUES ($1) RETURNING id")
    .bind(name).fetch_one(pool).await.unwrap();
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash,
role)
        VALUES ($1, $2, 'hash', 'owner') RETURNING id",
    )
    .bind(operator_id).bind(format!("{name}@x.id")).fetch_one(pool).await.unwrap();
    (Tenant::new(pool.clone(), operator_id), user_id)
}

#[sqlx::test]
async fn operator_cannot_read_users_of_another_operator(pool:
PgPool) {
    let (weh, weh_owner) = seed(&pool, "weh").await;
    let (_rubiah, rubiah_owner) = seed(&pool, "rubiah").await;
    let own = 
weh.find_user(weh_owner).await.unwrap().expect("pengguna sendiri
harus ketemu");
    assert_eq!(own.email, "weh@x.id");
    assert_eq!(own.role, Role::Owner);

    assert!(weh.find_user(rubiah_owner).await.unwrap().is_none());
}

#[sqlx::test]
async fn invite_only_changes_own_operator(pool: PgPool){
    let (weh, _) = seed(&pool, "weh").await;
    let (rubiah, _) = seed(&pool, "rubiah").await;

    weh.set_invite("hash-undangan", Utc::now() +
Duration::days(7)).await.unwrap();

    let invited: Vec<String> = 
        sqlx::query_scalar("SELECT name FROM operators WHERE
invite_token_hash IS NOT NULL")
            .fetch_all(&pool).await.unwrap();
    assert_eq!(invited, ["weh"]);

    assert_eq!(weh.operator().await.unwrap().name, "weh");
    assert_eq!(rubiah.operator().await.unwrap().name, "rubiah");
}

