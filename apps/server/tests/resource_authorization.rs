//! Executed route/action matrix, disclosure negatives and deterministic DB revocation barriers.
// SPDX-License-Identifier: Apache-2.0
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use filesync_identity::{SessionToken, issue_token};
use filesync_server::{connect, migrate, resource_access, resource_http::RESOURCE_ROUTES};
use http_body_util::BodyExt;
use sqlx::{PgPool, Postgres, Transaction};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use tower::ServiceExt;
use uuid::Uuid;
use zeroize::Zeroizing;
type TestResult = Result<(), Box<dyn std::error::Error>>;
struct Fixture {
    pool: PgPool,
    app: Router,
    a: SessionToken,
    b: SessionToken,
    user_a: Uuid,
    user_b: Uuid,
    tenant_a: Uuid,
    workspace_a: Uuid,
    root_a: Uuid,
    root_b: Uuid,
    file_a: Uuid,
    principal_a: Uuid,
}
async fn request(
    app: &Router,
    path: &str,
    token: Option<&str>,
) -> Result<(u16, axum::http::HeaderMap, Vec<u8>), Box<dyn std::error::Error>> {
    let mut req = Request::builder().uri(path);
    if let Some(token) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = app.clone().oneshot(req.body(Body::empty())?).await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    Ok((
        status,
        headers,
        response.into_body().collect().await?.to_bytes().to_vec(),
    ))
}
fn path(id: Uuid) -> String {
    format!("/api/v1/resources/{id}")
}
async fn grant(
    pool: &PgPool,
    f: &Fixture,
    id: Uuid,
    principal: Uuid,
    actions: &[&str],
    effect: &str,
) -> Result<Uuid, Box<dyn std::error::Error>> {
    let grant = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO policy_grants(grant_id,tenant_id,workspace_id,resource_id,principal_id,issuer_principal_id,effect) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(grant).bind(f.tenant_a).bind(f.workspace_a).bind(id).bind(principal).bind(f.principal_a).bind(effect).execute(&mut *tx).await?;
    for action in actions {
        sqlx::query("INSERT INTO policy_grant_actions(grant_id,action) VALUES($1,$2)")
            .bind(grant)
            .bind(action)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(grant)
}
async fn clear(pool: &PgPool, id: Uuid) -> TestResult {
    sqlx::query("DELETE FROM policy_grants WHERE resource_id=$1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
async fn fixture() -> Result<Fixture, Box<dyn std::error::Error>> {
    use sqlx::migrate::MigrateDatabase;
    let raw = Zeroizing::new(std::fs::read_to_string(
        std::env::var_os("FILESYNC_TEST_DATABASE_URL_FILE").ok_or("missing isolated DB")?,
    )?);
    let mut url = url::Url::parse(raw.trim())?;
    url.set_path(&format!("filesync_guard_{}", Uuid::new_v4().simple()));
    let database = Zeroizing::new(url.to_string());
    Postgres::create_database(&database).await?;
    let pool = connect(&database).await?;
    migrate(&pool).await?;
    let password = issue_token()?;
    let hash = filesync_identity::hash_password(password.expose())?;
    let user_a = Uuid::new_v4();
    let user_b = Uuid::new_v4();
    let a = issue_token()?;
    let b = issue_token()?;
    let tenant_a = Uuid::new_v4();
    let tenant_b = Uuid::new_v4();
    let workspace_a = Uuid::new_v4();
    let root_a = Uuid::new_v4();
    let root_b = Uuid::new_v4();
    let principal_a = Uuid::new_v4();
    let principal_b = Uuid::new_v4();
    for (user, name, token, tenant, workspace, root, principal) in [
        (
            user_a,
            "alice",
            &a,
            tenant_a,
            workspace_a,
            root_a,
            principal_a,
        ),
        (
            user_b,
            "bob",
            &b,
            tenant_b,
            Uuid::new_v4(),
            root_b,
            principal_b,
        ),
    ] {
        let mut tx = pool.begin().await?;
        sqlx::query("INSERT INTO identity_users(user_id,username,password_hash) VALUES($1,$2,$3)")
            .bind(user)
            .bind(name)
            .bind(&hash)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO identity_sessions(token_verifier,user_id,expires_at) VALUES($1,$2,clock_timestamp()+interval '1 hour')").bind(token.verifier().as_slice()).bind(user).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO policy_tenants(tenant_id,name,created_by) VALUES($1,'synthetic tenant',$2)").bind(tenant).bind(user).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO policy_memberships(tenant_id,user_id,active) VALUES($1,$2,true)")
            .bind(tenant)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO policy_principals(tenant_id,principal_id,kind,user_id,active) VALUES($1,$2,'human',$3,true)").bind(tenant).bind(principal).bind(user).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO policy_workspaces(tenant_id,workspace_id,root_resource_id,owner_principal_id) VALUES($1,$2,$3,$4)").bind(tenant).bind(workspace).bind(root).bind(principal).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO policy_resources(tenant_id,workspace_id,resource_id,kind,name,owner_principal_id) VALUES($1,$2,$3,'folder','private root',$4)").bind(tenant).bind(workspace).bind(root).bind(principal).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    let file_a = Uuid::new_v4();
    sqlx::query("INSERT INTO policy_resources(tenant_id,workspace_id,resource_id,parent_resource_id,kind,name,owner_principal_id) VALUES($1,$2,$3,$4,'file','private synthetic name',$5)").bind(tenant_a).bind(workspace_a).bind(file_a).bind(root_a).bind(principal_a).execute(&pool).await?;
    let app = filesync_server::router(pool.clone()).await?;
    Ok(Fixture {
        pool,
        app,
        a,
        b,
        user_a,
        user_b,
        tenant_a,
        workspace_a,
        root_a,
        root_b,
        file_a,
        principal_a,
    })
}
async fn status(
    f: &Fixture,
    id: Uuid,
    token: &SessionToken,
) -> Result<u16, Box<dyn std::error::Error>> {
    Ok(request(&f.app, &path(id), Some(token.expose())).await?.0)
}
async fn wait_for_lock(pool: &PgPool, prefix: &str) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND starts_with(query,$1))").bind(prefix).fetch_one(pool).await?;
        if waiting {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("reader did not reach the deterministic DB lock barrier".into());
        }
        tokio::task::yield_now().await;
    }
}
async fn blocked_request(
    f: &Fixture,
    writer: Transaction<'_, Postgres>,
    prefix: &str,
    expected: u16,
) -> TestResult {
    let app = f.app.clone();
    let target = path(f.file_a);
    let token = Zeroizing::new(f.a.expose().to_owned());
    let read = tokio::spawn(async move {
        request(&app, &target, Some(&token))
            .await
            .map(|r| r.0)
            .map_err(|_| "request failed")
    });
    wait_for_lock(&f.pool, prefix).await?;
    writer.commit().await?;
    assert_eq!(read.await??, expected);
    Ok(())
}
#[tokio::test]
#[ignore = "Requires isolated PostgreSQL; use scripts/integration.py"]
async fn actual_route_permissions_disclosure_and_revocation() -> TestResult {
    let f = fixture().await?;
    let mut cases = BTreeMap::new();
    let missing = request(&f.app, &path(Uuid::new_v4()), Some(f.a.expose())).await?;
    let denied = request(&f.app, &path(f.file_a), Some(f.a.expose())).await?;
    assert_eq!(denied.0, 404);
    assert_eq!(missing.2, denied.2);
    assert_eq!(missing.1, denied.1);
    assert_eq!(denied.1[header::CACHE_CONTROL], "no-store");
    assert!(denied.2.len() < 200);
    let foreign = request(&f.app, &path(f.root_b), Some(f.a.expose())).await?;
    assert_eq!(foreign.2, denied.2);
    for raw in [
        "a".repeat(64),
        "bad-id".into(),
        Uuid::nil().to_string(),
        f.file_a.to_string().to_uppercase(),
        "%FF".into(),
    ] {
        let result = request(
            &f.app,
            &format!("/api/v1/resources/{raw}"),
            Some(f.a.expose()),
        )
        .await?;
        assert_eq!(result.0, 404);
        assert_eq!(result.2, denied.2);
    }
    for raw in ["a".repeat(64), "b".repeat(64)] {
        let result = request(&f.app, &format!("/api/v1/chunks/{raw}"), Some(f.a.expose())).await?;
        assert_eq!(result.0, 404);
        assert_eq!(result.2, denied.2);
    }
    assert_eq!(request(&f.app, &path(f.file_a), None).await?.0, 401);
    assert_eq!(
        request(&f.app, &path(f.file_a), Some("invalid")).await?.0,
        401
    );
    let unknown = issue_token()?;
    assert_eq!(status(&f, f.file_a, &unknown).await?, 401);
    assert_eq!(
        request(
            &f.app,
            &format!("{}?token={}", path(f.file_a), f.a.expose()),
            None
        )
        .await?
        .0,
        401
    );
    let multi = Request::builder()
        .uri(path(f.file_a))
        .header(header::AUTHORIZATION, format!("Bearer {}", f.a.expose()))
        .header(header::AUTHORIZATION, format!("Bearer {}", f.a.expose()))
        .body(Body::empty())?;
    assert_eq!(
        f.app.clone().oneshot(multi).await?.status(),
        StatusCode::UNAUTHORIZED
    );
    cases.insert("unknown_unauthorized_foreign_and_hash_probes", 404);
    // Every catalog action is exercised against the real registered GET route.
    for (_, action) in filesync_policy::ACTION_CATALOG {
        clear(&f.pool, f.file_a).await?;
        grant(&f.pool, &f, f.file_a, f.principal_a, &[action], "allow").await?;
        let actual = status(&f, f.file_a, &f.a).await?;
        assert_eq!(actual, if *action == "discover" { 200 } else { 404 });
        cases.insert(*action, actual);
    }
    clear(&f.pool, f.file_a).await?;
    let allow = grant(&f.pool, &f, f.file_a, f.principal_a, &["discover"], "allow").await?;
    let payload = request(&f.app, &path(f.file_a), Some(f.a.expose())).await?;
    assert_eq!(payload.0, 200);
    let value: serde_json::Value = serde_json::from_slice(&payload.2)?;
    assert_eq!(value.as_object().ok_or("metadata object")?.len(), 3);
    assert_eq!(value["resource_id"], f.file_a.to_string());
    assert_eq!(value["kind"], "file");
    assert_eq!(value["name"], "private synthetic name");
    assert!(payload.2.len() < 2048);
    assert!(!String::from_utf8_lossy(&payload.2).contains(&f.root_a.to_string()));
    let head = Request::builder()
        .method("HEAD")
        .uri(path(f.file_a))
        .header(header::AUTHORIZATION, format!("Bearer {}", f.a.expose()))
        .body(Body::empty())?;
    let response = f.app.clone().oneshot(head).await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.into_body().collect().await?.to_bytes().is_empty());
    cases.insert("implicit_head_authorized", 200);
    let deny = grant(&f.pool, &f, f.file_a, f.principal_a, &["discover"], "deny").await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
    let head = Request::builder()
        .method("HEAD")
        .uri(path(f.file_a))
        .header(header::AUTHORIZATION, format!("Bearer {}", f.a.expose()))
        .body(Body::empty())?;
    let response = f.app.clone().oneshot(head).await?;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(response.into_body().collect().await?.to_bytes().is_empty());
    cases.insert("implicit_head_denied", 404);
    sqlx::query("DELETE FROM policy_grants WHERE grant_id=$1")
        .bind(deny)
        .execute(&f.pool)
        .await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 200);
    for assignment in [
        "revoked_at=clock_timestamp()",
        "expires_at=clock_timestamp()-interval '1 second'",
    ] {
        let sql = match assignment {
            "revoked_at=clock_timestamp()" => {
                "UPDATE policy_grants SET revoked_at=clock_timestamp() WHERE grant_id=$1"
            }
            _ => {
                "UPDATE policy_grants SET expires_at=clock_timestamp()-interval '1 second' WHERE grant_id=$1"
            }
        };
        sqlx::query(sql).bind(allow).execute(&f.pool).await?;
        assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
        sqlx::query("UPDATE policy_grants SET revoked_at=NULL,expires_at=NULL WHERE grant_id=$1")
            .bind(allow)
            .execute(&f.pool)
            .await?;
    }
    sqlx::query("UPDATE policy_grants SET expires_at='infinity' WHERE grant_id=$1")
        .bind(allow)
        .execute(&f.pool)
        .await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
    sqlx::query("UPDATE policy_grants SET expires_at=NULL WHERE grant_id=$1")
        .bind(allow)
        .execute(&f.pool)
        .await?;
    for (change, reset, id, expected) in [
        (
            "UPDATE policy_memberships SET active=false WHERE user_id=$1",
            "UPDATE policy_memberships SET active=true WHERE user_id=$1",
            f.user_a,
            404,
        ),
        (
            "UPDATE policy_principals SET active=false WHERE principal_id=$1",
            "UPDATE policy_principals SET active=true WHERE principal_id=$1",
            f.principal_a,
            404,
        ),
        (
            "UPDATE identity_users SET active=false WHERE user_id=$1",
            "UPDATE identity_users SET active=true WHERE user_id=$1",
            f.user_a,
            401,
        ),
        (
            "UPDATE policy_resources SET blocked=true WHERE resource_id=$1",
            "UPDATE policy_resources SET blocked=false WHERE resource_id=$1",
            f.file_a,
            404,
        ),
        (
            "UPDATE policy_resources SET deleted=true WHERE resource_id=$1",
            "UPDATE policy_resources SET deleted=false WHERE resource_id=$1",
            f.file_a,
            404,
        ),
    ] {
        sqlx::query(change).bind(id).execute(&f.pool).await?;
        assert_eq!(status(&f, f.file_a, &f.a).await?, expected);
        sqlx::query(reset).bind(id).execute(&f.pool).await?;
        assert_eq!(status(&f, f.file_a, &f.a).await?, 200);
    }
    for sql in [
        "UPDATE identity_sessions SET revoked_at=clock_timestamp() WHERE token_verifier=$1",
        "UPDATE identity_sessions SET expires_at=clock_timestamp()-interval '1 second',issued_at=clock_timestamp()-interval '2 hours' WHERE token_verifier=$1",
    ] {
        sqlx::query(sql)
            .bind(f.a.verifier().as_slice())
            .execute(&f.pool)
            .await?;
        assert_eq!(status(&f, f.file_a, &f.a).await?, 401);
        sqlx::query("UPDATE identity_sessions SET revoked_at=NULL,expires_at=clock_timestamp()+interval '1 hour' WHERE token_verifier=$1").bind(f.a.verifier().as_slice()).execute(&f.pool).await?;
    }
    grant(
        &f.pool,
        &f,
        f.root_a,
        f.principal_a,
        &["discover", "list"],
        "allow",
    )
    .await?;
    clear(&f.pool, f.file_a).await?;
    assert_eq!(status(&f, f.root_a, &f.a).await?, 200);
    assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
    // Directly shared child does not reveal the hidden parent to another member.
    assert_eq!(status(&f, f.file_a, &f.b).await?, 404);
    let other = Uuid::new_v4();
    sqlx::query("INSERT INTO policy_memberships(tenant_id,user_id,active) VALUES($1,$2,true)")
        .bind(f.tenant_a)
        .bind(f.user_b)
        .execute(&f.pool)
        .await?;
    assert_eq!(status(&f, f.file_a, &f.b).await?, 404);
    sqlx::query("INSERT INTO policy_principals(tenant_id,principal_id,kind,user_id,active) VALUES($1,$2,'human',$3,true)").bind(f.tenant_a).bind(other).bind(f.user_b).execute(&f.pool).await?;
    grant(&f.pool, &f, f.file_a, other, &["discover"], "allow").await?;
    assert_eq!(status(&f, f.file_a, &f.b).await?, 200);
    assert_eq!(status(&f, f.root_a, &f.b).await?, 404);
    assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
    clear(&f.pool, f.file_a).await?;
    let allow = grant(&f.pool, &f, f.file_a, f.principal_a, &["discover"], "allow").await?;
    // Writer owns the epoch/resource row before reader tries to decide.
    let mut writer = f.pool.begin().await?;
    sqlx::query("UPDATE policy_grants SET revoked_at=clock_timestamp() WHERE grant_id=$1")
        .bind(allow)
        .execute(&mut *writer)
        .await?;
    blocked_request(&f, writer, "SELECT name,kind,policy_version", 404).await?;
    sqlx::query("UPDATE policy_grants SET revoked_at=NULL WHERE grant_id=$1")
        .bind(allow)
        .execute(&f.pool)
        .await?;
    let mut writer = f.pool.begin().await?;
    sqlx::query("UPDATE identity_users SET active=false WHERE user_id=$1")
        .bind(f.user_a)
        .execute(&mut *writer)
        .await?;
    blocked_request(&f, writer, "SELECT active FROM identity_users", 401).await?;
    sqlx::query("UPDATE identity_users SET active=true WHERE user_id=$1")
        .bind(f.user_a)
        .execute(&f.pool)
        .await?;
    let mut writer = f.pool.begin().await?;
    sqlx::query("UPDATE policy_memberships SET active=false WHERE tenant_id=$1 AND user_id=$2")
        .bind(f.tenant_a)
        .bind(f.user_a)
        .execute(&mut *writer)
        .await?;
    blocked_request(&f, writer, "SELECT active FROM policy_memberships", 404).await?;
    sqlx::query("UPDATE policy_memberships SET active=true WHERE user_id=$1")
        .bind(f.user_a)
        .execute(&f.pool)
        .await?;
    let mut writer = f.pool.begin().await?;
    sqlx::query("UPDATE policy_resources SET blocked=true WHERE resource_id=$1")
        .bind(f.file_a)
        .execute(&mut *writer)
        .await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 503);
    writer.rollback().await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 200);
    assert!(matches!(
        resource_access::metadata(&f.pool, f.a.expose(), &f.file_a.to_string(), &["write"]).await,
        Err(resource_access::AccessError::NotFound)
    ));
    assert!(matches!(
        resource_access::metadata(&f.pool, f.a.expose(), &f.file_a.to_string(), &["invented"])
            .await,
        Err(resource_access::AccessError::NotFound)
    ));
    for required in [&[][..], &["discover"; 21][..]] {
        assert!(matches!(
            resource_access::metadata(&f.pool, f.a.expose(), &f.file_a.to_string(), required).await,
            Err(resource_access::AccessError::NotFound)
        ));
    }
    clear(&f.pool, f.file_a).await?;
    sqlx::query("INSERT INTO policy_grants(grant_id,tenant_id,workspace_id,resource_id,principal_id,issuer_principal_id,effect) SELECT gen_random_uuid(),$1,$2,$3,$4,$4,'allow' FROM generate_series(1,4097)").bind(f.tenant_a).bind(f.workspace_a).bind(f.file_a).bind(f.principal_a).execute(&f.pool).await?;
    assert_eq!(status(&f, f.file_a, &f.a).await?, 404);
    cases.insert("deny_expiry_revocation_inactive_and_bounds", 404);
    cases.insert("barrier_user_deactivation", 401);
    cases.insert("database_lock_timeout", 503);
    f.pool.close().await;
    let unavailable = request(&f.app, &path(f.file_a), Some(f.a.expose())).await?;
    assert_eq!(unavailable.0, 503);
    assert!(unavailable.2.len() < 200);
    if let Some(file) = std::env::var_os("FILESYNC_TEST_POLICY_REPORT") {
        std::fs::write(
            file,
            serde_json::to_vec_pretty(
                &serde_json::json!({"routes":RESOURCE_ROUTES,"cases":cases}),
            )?,
        )?;
    }
    Ok(())
}
