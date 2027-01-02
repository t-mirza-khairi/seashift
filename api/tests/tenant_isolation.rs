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

async fn add_admin(pool: &PgPool, owner_id: Uuid, email: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role)
        SELECT operator_id, $2, 'hash', 'admin_ops' FROM users WHERE id = $1 RETURNING id",
    )
    .bind(owner_id).bind(email).fetch_one(pool).await.unwrap()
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

#[sqlx::test]
async fn profile_updates_stay_inside_own_operator(pool: PgPool) {
    let (weh, weh_owner) = seed(&pool, "weh").await;
    let (rubiah, rubiah_owner) = seed(&pool, "rubiah").await;

    assert!(weh.set_display_name(weh_owner, Some("Budi")).await.unwrap());
    assert_eq!(weh.set_email(weh_owner, 1, "Budi@Weh.id").await.unwrap(), Some(2));
    weh.rename_operator("Weh Dive").await.unwrap();

    assert!(!weh.set_display_name(rubiah_owner, Some("Penyusup")).await.unwrap());
    assert_eq!(weh.set_email(rubiah_owner, 1, "curi@weh.id").await.unwrap(), None);
    assert_eq!(weh.session_version(rubiah_owner).await.unwrap(), None);

    let own = weh.find_user(weh_owner).await.unwrap().unwrap();
    assert_eq!(own.display_name.as_deref(), Some("Budi"));
    assert_eq!(own.email, "budi@weh.id");
    assert_eq!(weh.operator().await.unwrap().name, "Weh Dive");

    let other = rubiah.find_user(rubiah_owner).await.unwrap().unwrap();
    assert_eq!(other.display_name, None);
    assert_eq!(other.email, "rubiah@x.id");
    assert_eq!(rubiah.operator().await.unwrap().name, "rubiah");
}

#[sqlx::test]
async fn updates_only_touch_the_given_user(pool: PgPool) {
    let (weh, owner) = seed(&pool, "weh").await;
    let admin = add_admin(&pool, owner, "admin@x.id").await;

    assert!(weh.set_display_name(owner, Some("Budi")).await.unwrap());
    assert_eq!(weh.set_email(owner, 1, "budi@x.id").await.unwrap(), Some(2));
    assert_eq!(weh.set_password_hash(owner, 2, "hash-baru").await.unwrap(), Some(3));
    // Versi sesi yang sudah dicabut tidak bisa lagi mengganti kata sandi.
    assert_eq!(weh.set_password_hash(owner, 2, "hash-basi").await.unwrap(), None);
    assert_eq!(weh.password_hash(owner).await.unwrap().as_deref(), Some("hash-baru"));
    assert_eq!(weh.session_version(admin).await.unwrap(), Some(1));

    let other = weh.find_user(admin).await.unwrap().unwrap();
    assert_eq!(other.display_name, None);
    assert_eq!(other.email, "admin@x.id");
    assert_eq!(weh.password_hash(admin).await.unwrap().as_deref(), Some("hash"));
}

#[sqlx::test]
async fn members_lists_only_own_operator(pool: PgPool) {
    let (weh, owner) = seed(&pool, "weh").await;
    let (rubiah, _) = seed(&pool, "rubiah").await;
    let admin = add_admin(&pool, owner, "admin@x.id").await;

    let members: Vec<_> = weh.members().await.unwrap()
        .into_iter().map(|user| (user.id, user.email, user.role)).collect();
    assert_eq!(members, [
        (admin, "admin@x.id".to_string(), Role::AdminOps),
        (owner, "weh@x.id".to_string(), Role::Owner),
    ]);
    assert_eq!(rubiah.members().await.unwrap().len(), 1);
}

#[sqlx::test]
async fn taken_email_is_rejected_without_overwriting(pool: PgPool) {
    let (weh, weh_owner) = seed(&pool, "weh").await;
    let (rubiah, rubiah_owner) = seed(&pool, "rubiah").await;

    let err = weh.set_email(weh_owner, 1, "RUBIAH@x.id").await.unwrap_err();
    assert!(err.as_database_error().unwrap().is_unique_violation());

    assert_eq!(weh.find_user(weh_owner).await.unwrap().unwrap().email, "weh@x.id");
    assert_eq!(rubiah.find_user(rubiah_owner).await.unwrap().unwrap().email, "rubiah@x.id");
}

#[sqlx::test]
async fn display_name_is_null_or_1_to_80_characters(pool: PgPool) {
    let (weh, owner) = seed(&pool, "weh").await;

    // Huruf non-ASCII membuktikan batasnya dihitung per karakter, bukan per byte.
    let longest = "é".repeat(80);
    assert!(weh.set_display_name(owner, Some(&longest)).await.unwrap());
    for invalid in [String::new(), "é".repeat(81)] {
        let err = weh.set_display_name(owner, Some(&invalid)).await.unwrap_err();
        assert!(err.as_database_error().unwrap().is_check_violation());
    }
    let user = weh.find_user(owner).await.unwrap().unwrap();
    assert_eq!(user.display_name, Some(longest));

    assert!(weh.set_display_name(owner, None).await.unwrap());
    assert_eq!(weh.find_user(owner).await.unwrap().unwrap().display_name, None);
}

#[sqlx::test]
async fn password_hash_stays_inside_own_operator(pool: PgPool) {
    let (weh, weh_owner) = seed(&pool, "weh").await;
    let (rubiah, rubiah_owner) = seed(&pool, "rubiah").await;

    assert_eq!(weh.set_password_hash(weh_owner, 1, "hash-baru").await.unwrap(), Some(2));
    assert_eq!(weh.password_hash(weh_owner).await.unwrap().as_deref(), Some("hash-baru"));

    assert_eq!(weh.password_hash(rubiah_owner).await.unwrap(), None);
    assert_eq!(weh.set_password_hash(rubiah_owner, 1, "hash-curian").await.unwrap(), None);
    assert_eq!(rubiah.password_hash(rubiah_owner).await.unwrap().as_deref(), Some("hash"));
}
