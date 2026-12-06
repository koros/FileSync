//! Real PostgreSQL policy constraints, upgrade preservation and explicit-grant evidence.
// SPDX-License-Identifier: Apache-2.0
use filesync_policy::{
    ACTION_CATALOG, Action, Effect, Grant, Principal, PrincipalKind, Resource, permits,
};
use filesync_server::{connect, migrate};
use sqlx::{PgPool, postgres::PgQueryResult};
use uuid::Uuid;
use zeroize::Zeroizing;
type TestResult = Result<(), Box<dyn std::error::Error>>;
#[derive(Clone, Copy)]
struct Seed {
    tenant: Uuid,
    workspace: Uuid,
    principal: Uuid,
    root: Uuid,
    file: Uuid,
}
fn seed(offset: u128) -> Seed {
    Seed {
        tenant: Uuid::from_u128(offset + 1),
        workspace: Uuid::from_u128(offset + 2),
        principal: Uuid::from_u128(offset + 3),
        root: Uuid::from_u128(offset + 4),
        file: Uuid::from_u128(offset + 5),
    }
}
async fn insert_resource(
    pool: &PgPool,
    s: Seed,
    id: Uuid,
    parent: Option<Uuid>,
    kind: &str,
    name: &str,
) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query("INSERT INTO policy_resources(tenant_id,workspace_id,resource_id,parent_resource_id,kind,name,owner_principal_id) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(s.tenant).bind(s.workspace).bind(id).bind(parent).bind(kind).bind(name).bind(s.principal).execute(pool).await
}
async fn populate(pool: &PgPool, s: Seed, user: Uuid) -> TestResult {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO policy_tenants(tenant_id,name,created_by) VALUES($1,'synthetic tenant',$2)",
    )
    .bind(s.tenant)
    .bind(user)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO policy_memberships(tenant_id,user_id,active) VALUES($1,$2,true)")
        .bind(s.tenant)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO policy_principals(tenant_id,principal_id,kind,user_id,active) VALUES($1,$2,'human',$3,true)").bind(s.tenant).bind(s.principal).bind(user).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO policy_workspaces(tenant_id,workspace_id,root_resource_id,owner_principal_id) VALUES($1,$2,$3,$4)").bind(s.tenant).bind(s.workspace).bind(s.root).bind(s.principal).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO policy_resources(tenant_id,workspace_id,resource_id,kind,name,owner_principal_id) VALUES($1,$2,$3,'folder','root',$4)").bind(s.tenant).bind(s.workspace).bind(s.root).bind(s.principal).execute(&mut *tx).await?;
    tx.commit().await?;
    insert_resource(pool, s, s.file, Some(s.root), "file", "synthetic.txt").await?;
    Ok(())
}
fn denied<T>(result: Result<T, sqlx::Error>, expected: &str) -> TestResult {
    let error = result
        .err()
        .ok_or("invalid policy row unexpectedly accepted")?;
    let database = error
        .as_database_error()
        .ok_or("expected DB constraint failure")?;
    assert_eq!(database.code().as_deref(), Some(expected));
    Ok(())
}
fn actor(s: Seed) -> Principal {
    Principal {
        tenant_id: s.tenant,
        principal_id: s.principal,
        kind: PrincipalKind::Human,
        identity_active: true,
        membership_active: true,
        active: true,
    }
}
fn target(s: Seed, id: Uuid) -> Resource {
    Resource {
        tenant_id: s.tenant,
        resource_id: id,
        policy_version: 1,
        blocked: false,
        deleted: false,
    }
}
async fn epoch(pool: &PgPool, s: Seed) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT policy_epoch FROM policy_resources WHERE resource_id=$1")
        .bind(s.root)
        .fetch_one(pool)
        .await
}
#[tokio::test]
#[ignore = "Requires disposable PostgreSQL; use scripts/integration.py"]
async fn policy_upgrade_constraints_and_explicit_grants() -> TestResult {
    use sqlx::migrate::MigrateDatabase;
    let raw = Zeroizing::new(std::fs::read_to_string(
        std::env::var_os("FILESYNC_TEST_DATABASE_URL_FILE").ok_or("missing isolated DB")?,
    )?);
    let mut url = url::Url::parse(raw.trim())?;
    url.set_path(&format!("filesync_policy_{}", Uuid::new_v4().simple()));
    let database = Zeroizing::new(url.to_string());
    sqlx::Postgres::create_database(&database).await?;
    let pool = connect(&database).await?;
    let all = sqlx::migrate!("../../migrations");
    let prior = sqlx::migrate::Migrator::with_migrations(
        all.iter()
            .filter(|m| m.version < 202612060001)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await?;
    for (id, name) in [(Uuid::from_u128(1), "alice"), (Uuid::from_u128(2), "bob")] {
        let password = filesync_identity::issue_token()?;
        let hash = filesync_identity::hash_password(password.expose())?;
        sqlx::query("INSERT INTO identity_users(user_id,username,password_hash) VALUES($1,$2,$3)")
            .bind(id)
            .bind(name)
            .bind(hash)
            .execute(&pool)
            .await?;
    }
    let before: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT user_id,password_hash FROM identity_users ORDER BY user_id")
            .fetch_all(&pool)
            .await?;
    migrate(&pool).await?;
    migrate(&pool).await?;
    let after: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT user_id,password_hash FROM identity_users ORDER BY user_id")
            .fetch_all(&pool)
            .await?;
    assert!(
        before == after,
        "upgrade must preserve identity hashes without printing them"
    );
    let a = seed(100);
    let b = seed(200);
    populate(&pool, a, Uuid::from_u128(1)).await?;
    populate(&pool, b, Uuid::from_u128(2)).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM policy_grants")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count, 0); // Ownership and container creation add no implicit grants.
    assert!(!permits(
        actor(a),
        target(a, a.root),
        &[Action::Read],
        &[],
        100
    ));
    for (s, id, parent, kind, name, code) in [
        (a, 301, Some(b.root), "file", "cross-parent", "23503"),
        (
            Seed {
                principal: b.principal,
                ..a
            },
            302,
            Some(a.root),
            "file",
            "cross-owner",
            "23503",
        ),
        (
            Seed {
                workspace: b.workspace,
                ..a
            },
            303,
            Some(a.root),
            "file",
            "cross-workspace",
            "23503",
        ),
        (a, 304, Some(a.file), "file", "file-parent", "23514"),
        (a, 305, None, "folder", "second-root", "23514"),
        (a, 306, Some(a.root), "device", "bad-kind", "23514"),
        (a, 307, Some(a.root), "file", "synthetic.txt", "23505"),
        (a, 0, Some(a.root), "file", "nil-id", "23514"),
        (a, 308, Some(a.root), "file", "", "23514"),
    ] {
        denied(
            insert_resource(&pool, s, Uuid::from_u128(id), parent, kind, name).await,
            code,
        )?;
    }
    for sql in [
        "UPDATE policy_resources SET parent_resource_id=resource_id WHERE resource_id=$1",
        "UPDATE policy_resources SET kind='folder' WHERE resource_id=$1",
        "UPDATE policy_resources SET resource_id='00000000-0000-0000-0000-000000000999' WHERE resource_id=$1",
        "DELETE FROM policy_resources WHERE resource_id=$1",
    ] {
        denied(sqlx::query(sql).bind(a.file).execute(&pool).await, "23514")?;
    }
    denied(
        sqlx::query("UPDATE policy_workspaces SET root_resource_id=$1 WHERE workspace_id=$2")
            .bind(a.file)
            .bind(a.workspace)
            .execute(&pool)
            .await,
        "23514",
    )?;
    let renamed: Uuid = sqlx::query_scalar(
        "UPDATE policy_resources SET name='renamed.txt' WHERE resource_id=$1 RETURNING resource_id",
    )
    .bind(a.file)
    .fetch_one(&pool)
    .await?;
    assert_eq!(renamed, a.file);
    let (left, right) = tokio::join!(
        insert_resource(
            &pool,
            a,
            Uuid::from_u128(401),
            Some(a.root),
            "file",
            "race.txt"
        ),
        insert_resource(
            &pool,
            a,
            Uuid::from_u128(402),
            Some(a.root),
            "file",
            "race.txt"
        )
    );
    assert_eq!(usize::from(left.is_ok()) + usize::from(right.is_ok()), 1);
    if left.is_err() {
        denied(left, "23505")?;
    }
    if right.is_err() {
        denied(right, "23505")?;
    }
    // Membership and principal context cannot cross tenant boundaries.
    denied(sqlx::query("INSERT INTO policy_principals(tenant_id,principal_id,kind,user_id) VALUES($1,$2,'human',$3)").bind(a.tenant).bind(Uuid::from_u128(500)).bind(Uuid::from_u128(2)).execute(&pool).await,"23503")?;
    let service = Uuid::from_u128(501);
    sqlx::query("INSERT INTO policy_principals(tenant_id,principal_id,kind,sponsor_user_id) VALUES($1,$2,'service',$3)").bind(a.tenant).bind(service).bind(Uuid::from_u128(1)).execute(&pool).await?;
    denied(
        sqlx::query("UPDATE policy_principals SET active=true WHERE principal_id=$1")
            .bind(service)
            .execute(&pool)
            .await,
        "23514",
    )?;
    denied(sqlx::query("UPDATE policy_principals SET kind='human',user_id=$1,sponsor_user_id=NULL WHERE principal_id=$2").bind(Uuid::from_u128(1)).bind(service).execute(&pool).await,"23514")?;
    let mut missing_root = pool.begin().await?;
    sqlx::query("INSERT INTO policy_workspaces(tenant_id,workspace_id,root_resource_id,owner_principal_id) VALUES($1,$2,$3,$4)").bind(a.tenant).bind(Uuid::from_u128(550)).bind(Uuid::from_u128(551)).bind(a.principal).execute(&mut *missing_root).await?;
    denied(missing_root.commit().await, "23503")?;
    let missing: i64 =
        sqlx::query_scalar("SELECT count(*) FROM policy_workspaces WHERE workspace_id=$1")
            .bind(Uuid::from_u128(550))
            .fetch_one(&pool)
            .await?;
    assert_eq!(missing, 0);
    let old_epoch = epoch(&pool, a).await?;
    sqlx::query("UPDATE policy_resources SET blocked=true WHERE resource_id=$1")
        .bind(a.root)
        .execute(&pool)
        .await?;
    assert!(epoch(&pool, a).await? > old_epoch);
    denied(
        sqlx::query("UPDATE policy_resources SET policy_epoch=1 WHERE resource_id=$1")
            .bind(a.root)
            .execute(&pool)
            .await,
        "23514",
    )?;
    sqlx::query("UPDATE policy_resources SET blocked=false WHERE resource_id=$1")
        .bind(a.root)
        .execute(&pool)
        .await?;
    let grant_id = Uuid::from_u128(600);
    let start = epoch(&pool, a).await?;
    let insert = "INSERT INTO policy_grants(grant_id,tenant_id,workspace_id,resource_id,principal_id,issuer_principal_id,effect,scope) VALUES($1,$2,$3,$4,$5,$6,'allow',$7)";
    for (id, principal, issuer, resource, scope, code) in [
        (601, b.principal, a.principal, a.root, "self", "23503"),
        (602, a.principal, b.principal, a.root, "self", "23503"),
        (603, a.principal, a.principal, b.root, "self", "23503"),
        (604, a.principal, a.principal, a.root, "subtree", "23514"),
    ] {
        denied(
            sqlx::query(insert)
                .bind(Uuid::from_u128(id))
                .bind(a.tenant)
                .bind(a.workspace)
                .bind(resource)
                .bind(principal)
                .bind(issuer)
                .bind(scope)
                .execute(&pool)
                .await,
            code,
        )?;
    }
    sqlx::query(insert)
        .bind(grant_id)
        .bind(a.tenant)
        .bind(a.workspace)
        .bind(a.root)
        .bind(a.principal)
        .bind(a.principal)
        .bind("self")
        .execute(&pool)
        .await?;
    assert!(epoch(&pool, a).await? > start);
    for (_, name) in ACTION_CATALOG {
        sqlx::query("INSERT INTO policy_grant_actions(grant_id,action) VALUES($1,$2)")
            .bind(grant_id)
            .bind(name)
            .execute(&pool)
            .await?;
    }
    let values: Vec<String> =
        sqlx::query_scalar("SELECT action FROM policy_grant_actions WHERE grant_id=$1")
            .bind(grant_id)
            .fetch_all(&pool)
            .await?;
    let actions: Vec<Action> = values
        .iter()
        .map(|name| Action::parse(name).ok_or("unknown stored action"))
        .collect::<Result<_, _>>()?;
    assert_eq!(actions.len(), ACTION_CATALOG.len());
    let grant = Grant {
        tenant_id: a.tenant,
        principal_id: a.principal,
        resource_id: a.root,
        policy_version: 1,
        actions,
        effect: Effect::Allow,
        expires_at: None,
        revoked: false,
    };
    assert!(permits(
        actor(a),
        target(a, a.root),
        &[Action::Read],
        std::slice::from_ref(&grant),
        100
    ));
    assert!(!permits(
        actor(a),
        target(a, a.file),
        &[Action::Read],
        std::slice::from_ref(&grant),
        100
    ));
    assert!(!permits(
        actor(b),
        target(a, a.root),
        &[Action::Read],
        &[grant],
        100
    ));
    denied(
        sqlx::query("INSERT INTO policy_grant_actions(grant_id,action) VALUES($1,'admin')")
            .bind(grant_id)
            .execute(&pool)
            .await,
        "23514",
    )?;
    denied(
        sqlx::query("INSERT INTO policy_grant_actions(grant_id,action) VALUES($1,'read')")
            .bind(grant_id)
            .execute(&pool)
            .await,
        "23505",
    )?;
    denied(
        sqlx::query("UPDATE policy_grants SET resource_id=$1 WHERE grant_id=$2")
            .bind(a.file)
            .bind(grant_id)
            .execute(&pool)
            .await,
        "23514",
    )?;
    let prior_epoch = epoch(&pool, a).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE policy_grants SET revoked_at=CURRENT_TIMESTAMP WHERE grant_id=$1")
        .bind(grant_id)
        .execute(&mut *tx)
        .await?;
    tx.rollback().await?;
    assert_eq!(epoch(&pool, a).await?, prior_epoch);
    sqlx::query("UPDATE policy_grants SET revoked_at=CURRENT_TIMESTAMP WHERE grant_id=$1")
        .bind(grant_id)
        .execute(&pool)
        .await?;
    assert!(epoch(&pool, a).await? > prior_epoch);
    denied(
        sqlx::query("UPDATE policy_grants SET policy_version=2 WHERE grant_id=$1")
            .bind(grant_id)
            .execute(&pool)
            .await,
        "23514",
    )?;
    let previous = epoch(&pool, a).await?;
    sqlx::query("DELETE FROM policy_grant_actions WHERE grant_id=$1 AND action='share'")
        .bind(grant_id)
        .execute(&pool)
        .await?;
    assert!(epoch(&pool, a).await? > previous);
    let previous = epoch(&pool, a).await?;
    sqlx::query(
        "UPDATE policy_grant_actions SET action='share' WHERE grant_id=$1 AND action='read'",
    )
    .bind(grant_id)
    .execute(&pool)
    .await?;
    assert!(epoch(&pool, a).await? > previous);
    let second_grant = Uuid::from_u128(700);
    sqlx::query(insert)
        .bind(second_grant)
        .bind(b.tenant)
        .bind(b.workspace)
        .bind(b.root)
        .bind(b.principal)
        .bind(b.principal)
        .bind("self")
        .execute(&pool)
        .await?;
    denied(
        sqlx::query(
            "UPDATE policy_grant_actions SET grant_id=$1 WHERE grant_id=$2 AND action='share'",
        )
        .bind(second_grant)
        .bind(grant_id)
        .execute(&pool)
        .await,
        "23514",
    )?;
    let prior_epoch = epoch(&pool, a).await?;
    sqlx::query("DELETE FROM policy_grants WHERE grant_id=$1")
        .bind(grant_id)
        .execute(&pool)
        .await?;
    assert!(epoch(&pool, a).await? > prior_epoch);
    pool.close().await;
    // The owning integration runner destroys the entire isolated PostgreSQL container.
    Ok(())
}
