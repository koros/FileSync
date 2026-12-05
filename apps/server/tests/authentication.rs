//! Real database and transport evidence for operator-only identity/session boundaries.
// SPDX-License-Identifier: Apache-2.0

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use filesync_identity::issue_token;
use filesync_server::{
    auth::{AuthError, AuthService},
    connect, migrate,
};
use http_body_util::BodyExt;
use std::{path::PathBuf, process::Command};
use tower::ServiceExt;
use zeroize::Zeroizing;

type TestResult = Result<(), Box<dyn std::error::Error>>;

async fn fresh_database(url: &str) -> Result<(sqlx::PgPool, String), Box<dyn std::error::Error>> {
    use sqlx::migrate::MigrateDatabase;
    let name = format!("filesync_auth_{}", uuid::Uuid::new_v4().simple());
    let mut parsed = url::Url::parse(url)?;
    parsed.set_path(&name);
    let value = parsed.to_string();
    // SQLx's migration adapter quotes the generated database identifier; no dynamic SQL is built here.
    sqlx::Postgres::create_database(&value).await?;
    let pool = connect(&value).await?;
    migrate(&pool).await?;
    Ok((pool, value))
}

async fn reset_budgets(pool: &sqlx::PgPool) -> TestResult {
    sqlx::query(
        "UPDATE identity_login_limits SET window_start=CURRENT_TIMESTAMP-INTERVAL '2 minutes'",
    )
    .execute(pool)
    .await?;
    Ok(())
}
async fn call(
    app: &axum::Router,
    method: &str,
    path: &str,
    body: String,
    token: Option<&str>,
) -> Result<(StatusCode, axum::http::HeaderMap, Vec<u8>), Box<dyn std::error::Error>> {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(value) = token {
        request = request.header("authorization", format!("Bearer {value}"));
    }
    let response = app.clone().oneshot(request.body(Body::from(body))?).await?;
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await?.to_bytes().to_vec();
    Ok((status, headers, bytes))
}
struct PrivateFiles(PathBuf);
impl PrivateFiles {
    fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "filesync-auth-files-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder.create(&path)?;
        Ok(Self(path))
    }
    fn write(&self, name: &str, value: &[u8]) -> std::io::Result<PathBuf> {
        use std::io::Write;
        let path = self.0.join(name);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path)?.write_all(value)?;
        Ok(path)
    }
}
impl Drop for PrivateFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "Requires disposable PostgreSQL; use scripts/integration.py"]
async fn bootstrap_race_sessions_and_persistent_limits() -> TestResult {
    let root_url = Zeroizing::new(std::fs::read_to_string(
        std::env::var_os("FILESYNC_TEST_DATABASE_URL_FILE")
            .ok_or("Missing disposable DB configuration")?,
    )?);
    let (pool, _) = fresh_database(root_url.trim()).await?;
    let a = AuthService::new(pool.clone()).await?;
    let b = AuthService::new(pool.clone()).await?;
    let password = issue_token()?;
    let wrong = issue_token()?;
    assert!(matches!(
        a.bootstrap("not valid", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::InvalidInput)
    ));
    assert!(matches!(
        a.bootstrap("alice", Zeroizing::new("short".to_owned()))
            .await,
        Err(AuthError::InvalidInput)
    ));
    // Force a real failure after account insertion; the user and marker must both roll back.
    sqlx::query(
        "ALTER TABLE identity_bootstrap ADD CONSTRAINT test_bootstrap_failure CHECK (FALSE)",
    )
    .execute(&pool)
    .await?;
    assert!(matches!(
        a.bootstrap("alice", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::Unavailable)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_users")
            .fetch_one(&pool)
            .await?,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_bootstrap")
            .fetch_one(&pool)
            .await?,
        0
    );
    sqlx::query("ALTER TABLE identity_bootstrap DROP CONSTRAINT test_bootstrap_failure")
        .execute(&pool)
        .await?;
    let (one, two) = tokio::join!(
        a.bootstrap("Alice", Zeroizing::new(password.expose().to_owned())),
        b.bootstrap("Alice", Zeroizing::new(password.expose().to_owned()))
    );
    assert_eq!(usize::from(one.is_ok()) + usize::from(two.is_ok()), 1);
    assert!(
        matches!(one, Err(AuthError::AlreadyBootstrapped))
            || matches!(two, Err(AuthError::AlreadyBootstrapped))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_users")
            .fetch_one(&pool)
            .await?,
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_bootstrap")
            .fetch_one(&pool)
            .await?,
        1
    );
    let encoded = sqlx::query_scalar::<_, String>("SELECT password_hash FROM identity_users")
        .fetch_one(&pool)
        .await?;
    assert!(encoded.starts_with("$argon2id$v=19$m=65536,t=3,p=1$"));
    assert!(!encoded.contains(password.expose()));
    assert!(matches!(
        a.bootstrap("other", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::AlreadyBootstrapped)
    ));
    assert!(matches!(
        a.login("alice", Zeroizing::new(wrong.expose().to_owned()))
            .await,
        Err(AuthError::Unauthorized)
    ));
    assert!(matches!(
        a.login("unknown", Zeroizing::new(wrong.expose().to_owned()))
            .await,
        Err(AuthError::Unauthorized)
    ));
    assert!(matches!(
        a.login("bad/name", Zeroizing::new(wrong.expose().to_owned()))
            .await,
        Err(AuthError::InvalidInput)
    ));
    assert!(matches!(
        a.login("alice", Zeroizing::new("a".repeat(1025))).await,
        Err(AuthError::InvalidInput)
    ));
    let session = a
        .login("ALICE", Zeroizing::new(password.expose().to_owned()))
        .await?;
    assert_eq!(session.expires_in_seconds, 3600);
    let current = a.current_user(session.token.expose()).await?;
    assert_eq!(current.username, "alice");
    let stored = sqlx::query_scalar::<_, Vec<u8>>("SELECT token_verifier FROM identity_sessions")
        .fetch_one(&pool)
        .await?;
    assert!(stored == session.token.verifier().as_slice());
    assert!(stored != session.token.expose().as_bytes());
    assert!(matches!(
        a.current_user("invalid").await,
        Err(AuthError::Unauthorized)
    ));
    assert!(matches!(
        a.current_user(wrong.expose()).await,
        Err(AuthError::Unauthorized)
    ));
    a.logout(session.token.expose()).await?;
    a.logout(session.token.expose()).await?;
    assert!(matches!(
        a.current_user(session.token.expose()).await,
        Err(AuthError::Unauthorized)
    ));
    assert!(matches!(
        a.logout("invalid").await,
        Err(AuthError::Unauthorized)
    ));
    reset_budgets(&pool).await?;
    let expiring = a
        .login("alice", Zeroizing::new(password.expose().to_owned()))
        .await?;
    sqlx::query("UPDATE identity_sessions SET issued_at=CURRENT_TIMESTAMP-INTERVAL '2 hours', expires_at=CURRENT_TIMESTAMP-INTERVAL '1 hour'").execute(&pool).await?;
    assert!(matches!(
        a.current_user(expiring.token.expose()).await,
        Err(AuthError::Unauthorized)
    ));
    let disabled = a
        .login("alice", Zeroizing::new(password.expose().to_owned()))
        .await?;
    sqlx::query("UPDATE identity_users SET active=FALSE")
        .execute(&pool)
        .await?;
    assert!(matches!(
        a.current_user(disabled.token.expose()).await,
        Err(AuthError::Unauthorized)
    ));
    assert!(matches!(
        a.login("alice", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::Unauthorized)
    ));
    sqlx::query("UPDATE identity_users SET active=TRUE")
        .execute(&pool)
        .await?;
    reset_budgets(&pool).await?;
    let before = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_sessions")
        .fetch_one(&pool)
        .await?;
    let mut change = pool.begin().await?;
    sqlx::query("SELECT user_id FROM identity_users FOR UPDATE")
        .execute(&mut *change)
        .await?;
    sqlx::query("UPDATE identity_users SET active=FALSE")
        .execute(&mut *change)
        .await?;
    let racing = a.clone();
    let input = Zeroizing::new(password.expose().to_owned());
    let pending = tokio::spawn(async move { racing.login("alice", input).await });
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let blocked=sqlx::query_scalar::<_,bool>("SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'SELECT password_hash,active FROM identity_users%')").fetch_one(&pool).await?;
        if blocked {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "Login did not reach the expected row-lock barrier"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    change.commit().await?;
    assert!(matches!(pending.await?, Err(AuthError::Unauthorized)));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_sessions")
            .fetch_one(&pool)
            .await?,
        before
    );
    sqlx::query("UPDATE identity_users SET active=TRUE")
        .execute(&pool)
        .await?;
    reset_budgets(&pool).await?;
    for _ in 0..5 {
        assert!(matches!(
            a.login("alice", Zeroizing::new(wrong.expose().to_owned()))
                .await,
            Err(AuthError::Unauthorized)
        ));
    }
    // A different service instance cannot reset the persisted account budget.
    assert!(matches!(
        b.login("ALICE", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::RateLimited)
    ));
    reset_budgets(&pool).await?;
    a.login("alice", Zeroizing::new(password.expose().to_owned()))
        .await?;
    sqlx::query("UPDATE identity_login_limits SET attempts=30 WHERE bucket='all'")
        .execute(&pool)
        .await?;
    assert!(matches!(
        b.login("different_name", Zeroizing::new(wrong.expose().to_owned()))
            .await,
        Err(AuthError::RateLimited)
    ));
    // Expired account buckets are reclaimed under the same global lock order.
    sqlx::query(
        "UPDATE identity_login_limits SET window_start=CURRENT_TIMESTAMP-INTERVAL '20 minutes'",
    )
    .execute(&pool)
    .await?;
    a.login("alice", Zeroizing::new(password.expose().to_owned()))
        .await?;
    assert!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_login_limits")
            .fetch_one(&pool)
            .await?
            <= 2
    );
    pool.close().await;
    assert!(matches!(
        a.current_user(password.expose()).await,
        Err(AuthError::Unavailable)
    ));
    assert!(matches!(
        a.logout(password.expose()).await,
        Err(AuthError::Unavailable)
    ));
    assert!(matches!(
        a.login("alice", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::Unavailable)
    ));
    assert!(matches!(
        a.bootstrap("alice", Zeroizing::new(password.expose().to_owned()))
            .await,
        Err(AuthError::Unavailable)
    ));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "Requires disposable PostgreSQL; use scripts/integration.py"]
async fn private_operator_command_and_http_contract() -> TestResult {
    let root_url = Zeroizing::new(std::fs::read_to_string(
        std::env::var_os("FILESYNC_TEST_DATABASE_URL_FILE")
            .ok_or("Missing disposable DB configuration")?,
    )?);
    let (pool, url) = fresh_database(root_url.trim()).await?;
    let files = PrivateFiles::new()?;
    let db = files.write("database-url", url.as_bytes())?;
    let password = issue_token()?;
    let wrong = issue_token()?;
    let weak = files.write("weak", br#"{"username":"operator","password":"short"}"#)?;
    let result = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .args(["bootstrap", "--credentials-file"])
        .arg(&weak)
        .env("FILESYNC_DATABASE_URL_FILE", &db)
        .output()?;
    assert!(!result.status.success());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM identity_users")
            .fetch_one(&pool)
            .await?,
        0
    );
    let credentials = Zeroizing::new(serde_json::to_vec(
        &serde_json::json!({"username":"operator","password":password.expose()}),
    )?);
    let file = files.write("credentials", &credentials)?;
    for success in [true, false] {
        let result = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .args(["bootstrap", "--credentials-file"])
            .arg(&file)
            .env("FILESYNC_DATABASE_URL_FILE", &db)
            .output()?;
        assert_eq!(result.status.success(), success);
        assert!(!String::from_utf8_lossy(&result.stdout).contains(password.expose()));
        assert!(!String::from_utf8_lossy(&result.stderr).contains(password.expose()));
    }
    let app = filesync_server::router(pool.clone()).await?;
    for path in ["/api/v1/register", "/api/v1/bootstrap", "/api/v1/users"] {
        assert_eq!(
            call(&app, "POST", path, "{}".to_owned(), None).await?.0,
            StatusCode::NOT_FOUND
        );
    }
    let missing = call(&app, "GET", "/api/v1/me", String::new(), None).await?;
    assert_eq!(missing.0, StatusCode::UNAUTHORIZED);
    assert_eq!(missing.1["www-authenticate"], "Bearer");
    assert_eq!(missing.1["cache-control"], "no-store");
    for body in [
        "{".to_owned(),
        format!(
            r#"{{"username":"operator","password":"{}","unexpected":"{}"}}"#,
            password.expose(),
            wrong.expose()
        ),
    ] {
        let result = call(&app, "POST", "/api/v1/sessions", body, None).await?;
        assert_eq!(result.0, StatusCode::BAD_REQUEST);
        let text = String::from_utf8_lossy(&result.2);
        assert!(!text.contains(password.expose()));
        assert!(!text.contains(wrong.expose()));
    }
    assert_eq!(
        call(&app, "POST", "/api/v1/sessions", "x".repeat(8193), None)
            .await?
            .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let bad = serde_json::json!({"username":"operator","password":wrong.expose()}).to_string();
    let unknown = serde_json::json!({"username":"unknown","password":wrong.expose()}).to_string();
    let known = call(&app, "POST", "/api/v1/sessions", bad, None).await?;
    let hidden = call(&app, "POST", "/api/v1/sessions", unknown, None).await?;
    assert_eq!(known.0, StatusCode::UNAUTHORIZED);
    assert!(
        known.2 == hidden.2,
        "Credential failures must be indistinguishable and redacted"
    );
    let result = call(
        &app,
        "POST",
        "/api/v1/sessions",
        serde_json::json!({"username":"operator","password":password.expose()}).to_string(),
        None,
    )
    .await?;
    assert_eq!(result.0, StatusCode::OK);
    assert_eq!(result.1["cache-control"], "no-store");
    assert!(result.1.get("set-cookie").is_none());
    let session: filesync_server::generated::SessionResponse = serde_json::from_slice(&result.2)?;
    assert!(filesync_identity::token_verifier(&session.token).is_some());
    assert_eq!(session.expires_in_seconds, 3600);
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/api/v1/me?access_token={}", session.token),
            String::new(),
            None
        )
        .await?
        .0,
        StatusCode::UNAUTHORIZED
    );
    let cookie = Request::builder()
        .uri("/api/v1/me")
        .header("cookie", format!("session={}", session.token))
        .body(Body::empty())?;
    assert_eq!(
        app.clone().oneshot(cookie).await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let me = call(
        &app,
        "GET",
        "/api/v1/me",
        String::new(),
        Some(&session.token),
    )
    .await?;
    assert_eq!(me.0, StatusCode::OK);
    let identity: filesync_server::generated::Identity = serde_json::from_slice(&me.2)?;
    assert_eq!(identity.username, "operator");
    assert!(uuid::Uuid::parse_str(&identity.user_id).is_ok());
    for _ in 0..2 {
        assert_eq!(
            call(
                &app,
                "DELETE",
                "/api/v1/sessions/current",
                String::new(),
                Some(&session.token)
            )
            .await?
            .0,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/v1/me",
            String::new(),
            Some(&session.token)
        )
        .await?
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/v1/me",
            String::new(),
            Some(wrong.expose())
        )
        .await?
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &app,
            "DELETE",
            "/api/v1/sessions/current",
            String::new(),
            None
        )
        .await?
        .0,
        StatusCode::UNAUTHORIZED
    );
    sqlx::query("UPDATE identity_login_limits SET attempts=30 WHERE bucket='all'")
        .execute(&pool)
        .await?;
    let limited = call(
        &app,
        "POST",
        "/api/v1/sessions",
        serde_json::json!({"username":"operator","password":wrong.expose()}).to_string(),
        None,
    )
    .await?;
    assert_eq!(limited.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.1["retry-after"], "60");
    // The report intentionally excludes password/token bodies: they must never become CI artifacts.
    let report =
        std::env::var_os("FILESYNC_TEST_AUTH_REPORT").ok_or("Missing safe auth report path")?;
    std::fs::write(report,b"{\"bootstrap\":\"passed\",\"login_logout\":\"passed\",\"redaction\":\"passed\",\"secret_payloads_recorded\":false}\n")?;
    pool.close().await;
    for (method, path, body, token) in [
        (
            "GET",
            "/api/v1/me",
            String::new(),
            Some(session.token.as_str()),
        ),
        (
            "DELETE",
            "/api/v1/sessions/current",
            String::new(),
            Some(session.token.as_str()),
        ),
        (
            "POST",
            "/api/v1/sessions",
            serde_json::json!({"username":"operator","password":wrong.expose()}).to_string(),
            None,
        ),
    ] {
        assert_eq!(
            call(&app, method, path, body, token).await?.0,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
    Ok(())
}
