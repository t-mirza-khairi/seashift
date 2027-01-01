mod common;

use axum::http::StatusCode;
use common::{Reply, call, invite, join, register};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn login(pool: &PgPool, email: &str, password: &str) -> Reply {
    call(
        pool,
        "POST",
        "/api/auth/login",
        "",
        json!({"email": email, "password": password}),
    )
    .await
}

#[sqlx::test]
async fn me_returns_profile_fields_and_patch_updates_display_name(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "budi@weh.id", "Weh Dive").await;

    let me = call(&pool, "GET", "/api/me", owner.cookie(), Value::Null).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["display_name"], Value::Null);
    assert_eq!(me.body["user"]["has_password"], true);

    let updated = call(
        &pool,
        "PATCH",
        "/api/me",
        owner.cookie(),
        json!({"display_name": "  Budi Santoso  "}),
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["user"]["display_name"], "Budi Santoso");

    let cleared = call(
        &pool,
        "PATCH",
        "/api/me",
        owner.cookie(),
        json!({"display_name": null}),
    )
    .await;
    assert_eq!(cleared.status, StatusCode::OK);
    assert_eq!(cleared.body["user"]["display_name"], Value::Null);

    for bad in [
        json!({}),
        json!({"display_name": "a".repeat(81)}),
        json!({"display_name": "Budi\nSantoso"}),
        json!("bukan objek"),
    ] {
        let res = call(&pool, "PATCH", "/api/me", owner.cookie(), bad).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(res.body["error"]["code"], "invalid_input");
    }
}

#[sqlx::test]
async fn put_me_email_verifies_password_normalizes_and_rejects_errors(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let budi = register(&pool, "budi@weh.id", "Weh Dive").await;
    let _sari = register(&pool, "sari@rubiah.id", "Rubiah Trip").await;

    // Kata sandi salah → 422 wrong_password.
    let wrong = call(
        &pool,
        "PUT",
        "/api/me/email",
        budi.cookie(),
        json!({"new_email": "baru@weh.id", "current_password": "salah-sekali"}),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong.body["error"]["code"], "wrong_password");

    // Email baru tidak valid → 422 invalid_input.
    for bad in ["bukan-email", "a@b@c.id", "user@nodot", "user@.", "  ", "a b@weh.id"] {
        let res = call(
            &pool,
            "PUT",
            "/api/me/email",
            budi.cookie(),
            json!({"new_email": bad, "current_password": "rahasia123"}),
        )
        .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(res.body["error"]["code"], "invalid_input");
    }

    // Email sudah dipakai akun lain → 409 email_taken.
    let taken = call(
        &pool,
        "PUT",
        "/api/me/email",
        budi.cookie(),
        json!({"new_email": "SARI@rubiah.id", "current_password": "rahasia123"}),
    )
    .await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    assert_eq!(taken.body["error"]["code"], "email_taken");

    // Email valid → disimpan lowercase dan langsung dipakai untuk masuk berikutnya.
    let ok = call(
        &pool,
        "PUT",
        "/api/me/email",
        budi.cookie(),
        json!({"new_email": "  Budi.Baru@WEH.id ", "current_password": "rahasia123"}),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["user"]["email"], "budi.baru@weh.id");

    let old_login = login(&pool, "budi@weh.id", "rahasia123").await;
    assert_eq!(old_login.status, StatusCode::UNAUTHORIZED);

    let new_login = login(&pool, "budi.baru@weh.id", "rahasia123").await;
    assert_eq!(new_login.status, StatusCode::OK);
    assert_eq!(new_login.body["user"]["email"], "budi.baru@weh.id");
}

#[sqlx::test]
async fn put_me_password_verifies_old_and_replaces_it(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let session_a = register(&pool, "budi@weh.id", "Weh Dive").await;

    let wrong = call(
        &pool,
        "PUT",
        "/api/me/password",
        session_a.cookie(),
        json!({"current_password": "salah-sekali", "new_password": "sandibaru123"}),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong.body["error"]["code"], "wrong_password");

    let short = call(
        &pool,
        "PUT",
        "/api/me/password",
        session_a.cookie(),
        json!({"current_password": "rahasia123", "new_password": "pendek"}),
    )
    .await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(short.body["error"]["code"], "invalid_input");

    let ok = call(
        &pool,
        "PUT",
        "/api/me/password",
        session_a.cookie(),
        json!({"current_password": "rahasia123", "new_password": "sandibaru123"}),
    )
    .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);

    // Kata sandi lama ditolak, kata sandi baru bisa masuk.
    assert_eq!(login(&pool, "budi@weh.id", "rahasia123").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&pool, "budi@weh.id", "sandibaru123").await.status, StatusCode::OK);
}

#[sqlx::test]
async fn changing_password_or_email_revokes_every_other_session(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "budi@weh.id", "Weh Dive").await;
    let bystander = register(&pool, "sari@rubiah.id", "Rubiah Trip").await;

    for (path, body) in [
        (
            "/api/me/password",
            json!({"current_password": "rahasia123", "new_password": "sandibaru123"}),
        ),
        (
            "/api/me/email",
            json!({"new_email": "budi.baru@weh.id", "current_password": "sandibaru123"}),
        ),
    ] {
        let password = body["current_password"].as_str().unwrap();
        let current = login(&pool, "budi@weh.id", password).await;
        let other = login(&pool, "budi@weh.id", password).await;

        let changed = call(&pool, "PUT", path, current.cookie(), body.clone()).await;
        assert!(changed.status.is_success(), "{path}: {}", changed.body);

        // Sesi lain dan ID sesi lama mati; hanya cookie baru dari respons ini yang berlaku.
        for (cookie, expected) in [
            (other.cookie(), StatusCode::UNAUTHORIZED),
            (current.cookie(), StatusCode::UNAUTHORIZED),
            (changed.cookie(), StatusCode::OK),
            (bystander.cookie(), StatusCode::OK),
        ] {
            let me = call(&pool, "GET", "/api/me", cookie, Value::Null).await;
            assert_eq!(me.status, expected, "{path}");
        }
        // Bukan hanya /me: semua endpoint memakai pemeriksaan yang sama.
        let vessels = call(&pool, "GET", "/api/vessels", other.cookie(), Value::Null).await;
        assert_eq!(vessels.status, StatusCode::UNAUTHORIZED);
    }
}

#[sqlx::test]
async fn google_only_account_cannot_change_email_or_password(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let user = register(&pool, "google@weh.id", "Weh Dive").await;
    sqlx::query("UPDATE users SET google_sub = 'sub-google-1', password_hash = NULL WHERE email = $1")
        .bind("google@weh.id")
        .execute(&pool)
        .await
        .unwrap();

    let me = call(&pool, "GET", "/api/me", user.cookie(), Value::Null).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["has_password"], false);

    let email_res = call(
        &pool,
        "PUT",
        "/api/me/email",
        user.cookie(),
        json!({"new_email": "lain@weh.id", "current_password": "apapun"}),
    )
    .await;
    assert_eq!(email_res.status, StatusCode::CONFLICT);
    assert_eq!(email_res.body["error"]["code"], "no_password");

    let pw_res = call(
        &pool,
        "PUT",
        "/api/me/password",
        user.cookie(),
        json!({"current_password": "apapun", "new_password": "sandibaru123"}),
    )
    .await;
    assert_eq!(pw_res.status, StatusCode::CONFLICT);
    assert_eq!(pw_res.body["error"]["code"], "no_password");

    // Akun Google tetap boleh mengubah nama tampilan.
    let name_res = call(
        &pool,
        "PATCH",
        "/api/me",
        user.cookie(),
        json!({"display_name": "Pengguna Google"}),
    )
    .await;
    assert_eq!(name_res.status, StatusCode::OK);
    assert_eq!(name_res.body["user"]["display_name"], "Pengguna Google");
}

#[sqlx::test]
async fn owner_can_rename_operator_and_list_own_members_while_admin_ops_is_forbidden(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "budi@weh.id", "Weh Dive").await;
    let token = invite(&pool, owner.cookie()).await;
    let admin = join(&pool, &token, "ani@weh.id").await;
    let _other = register(&pool, "sari@rubiah.id", "Rubiah Trip").await;

    // Admin Ops ditolak 403 pada endpoint Owner.
    let admin_rename = call(
        &pool,
        "PATCH",
        "/api/operator",
        admin.cookie(),
        json!({"name": "Nama Baru"}),
    )
    .await;
    assert_eq!(admin_rename.status, StatusCode::FORBIDDEN);

    let admin_users = call(&pool, "GET", "/api/operator/users", admin.cookie(), Value::Null).await;
    assert_eq!(admin_users.status, StatusCode::FORBIDDEN);

    // Owner mengubah nama Operator; input kosong/terlalu panjang ditolak 422.
    for bad in [
        json!({"name": "   "}),
        json!({"name": "a".repeat(81)}),
        json!({"name": "Weh\u{0}Dive"}),
    ] {
        let res = call(&pool, "PATCH", "/api/operator", owner.cookie(), bad).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(res.body["error"]["code"], "invalid_input");
    }

    let renamed = call(
        &pool,
        "PATCH",
        "/api/operator",
        owner.cookie(),
        json!({"name": "  Weh Dive Sabang  "}),
    )
    .await;
    assert_eq!(renamed.status, StatusCode::OK);
    assert_eq!(renamed.body["operator"]["name"], "Weh Dive Sabang");

    // Admin Ops juga boleh mengubah display_name dirinya sendiri; tampil di daftar anggota.
    let admin_name = call(
        &pool,
        "PATCH",
        "/api/me",
        admin.cookie(),
        json!({"display_name": "Ani Ops"}),
    )
    .await;
    assert_eq!(admin_name.status, StatusCode::OK);

    // Owner melihat daftar anggota Operator-nya saja (urut email, tidak termasuk Rubiah Trip).
    let members = call(&pool, "GET", "/api/operator/users", owner.cookie(), Value::Null).await;
    assert_eq!(members.status, StatusCode::OK);
    let rows = members.body.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["email"], "ani@weh.id");
    assert_eq!(rows[0]["role"], "admin_ops");
    assert_eq!(rows[0]["display_name"], "Ani Ops");
    assert_eq!(rows[1]["email"], "budi@weh.id");
    assert_eq!(rows[1]["role"], "owner");
    assert_eq!(rows[1]["display_name"], Value::Null);
}

#[sqlx::test]
async fn demo_operator_cannot_mutate_profile_or_operator_name(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", chrono::Utc::now())
        .await
        .unwrap();

    let demo = login(&pool, seashift::seed::DEMO.owner_email, "rahasia123").await;
    assert_eq!(demo.status, StatusCode::OK);

    for (method, path, body) in [
        ("PATCH", "/api/me", json!({"display_name": "Ubah Demo"})),
        (
            "PUT",
            "/api/me/email",
            json!({"new_email": "baru@demo.test", "current_password": "rahasia123"}),
        ),
        (
            "PUT",
            "/api/me/password",
            json!({"current_password": "rahasia123", "new_password": "sandibaru123"}),
        ),
        ("PATCH", "/api/operator", json!({"name": "Operator Demo Baru"})),
    ] {
        let res = call(&pool, method, path, demo.cookie(), body).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {path}");
        assert_eq!(res.body["error"]["code"], "demo_readonly", "{method} {path}");
    }

    // Owner demo tetap boleh melihat daftar anggota Operator demo.
    let members = call(&pool, "GET", "/api/operator/users", demo.cookie(), Value::Null).await;
    assert_eq!(members.status, StatusCode::OK);
    assert_eq!(members.body.as_array().unwrap().len(), 2);
}
