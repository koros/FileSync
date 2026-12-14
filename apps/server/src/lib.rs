//! Bounded status, identity and current-policy resource metadata API.
// SPDX-License-Identifier: Apache-2.0

pub mod auth;
mod auth_http;
pub mod generated;
pub mod resource_access;
pub mod resource_http;
pub mod secrets;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{StatusCode, header},
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use generated::{Health, Problem, Readiness};
use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::time::Duration;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Connect with bounded pool size, timeout and disabled statement logging.
pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let options: PgConnectOptions = database_url.parse()?;
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with(options.disable_statement_logging())
        .await
}

/// Apply embedded immutable migrations through SQLx's locking and transactions.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.run(pool).await
}

#[derive(Clone)]
pub(crate) struct ServerState {
    pool: PgPool,
    auth: auth::AuthService,
    identity_requests: std::sync::Arc<tokio::sync::Semaphore>,
}

/// Build status and identity routes with bounded sensitive-body/concurrency handling.
pub async fn router(pool: PgPool) -> Result<Router, auth::AuthError> {
    let state = ServerState {
        auth: auth::AuthService::new(pool.clone()).await?,
        pool,
        identity_requests: std::sync::Arc::new(tokio::sync::Semaphore::new(32)),
    };
    let identity = Router::new()
        .route(generated::LOGIN_PATH, post(auth_http::login))
        .route(
            generated::CURRENT_IDENTITY_PATH,
            get(auth_http::current_identity),
        )
        .route(generated::LOGOUT_PATH, delete(auth_http::logout))
        .layer(DefaultBodyLimit::max(8192))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_http::guard,
        ));
    let resources = resource_http::routes()
        .route_layer(middleware::from_fn(resource_http::path_limit))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_http::guard,
        ));
    Ok(Router::new()
        .route(generated::HEALTH_PATH, get(health))
        .route(generated::READINESS_PATH, get(readiness))
        .merge(identity)
        .merge(resources)
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state))
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".to_owned(),
    })
}

async fn readiness(State(state): State<ServerState>) -> Response {
    let probe = sqlx::query_scalar::<_, i32>(
        "SELECT protocol_version FROM filesync_schema WHERE singleton = TRUE AND (SELECT max(version) FROM _sqlx_migrations WHERE success) = $1 AND NOT EXISTS (SELECT 1 FROM _sqlx_migrations WHERE NOT success)",
    )
    .bind(MIGRATOR.migrations.iter().map(|migration| migration.version).max().unwrap_or(0))
    .fetch_one(&state.pool);
    match tokio::time::timeout(Duration::from_secs(2), probe).await {
        Ok(Ok(1)) => Json(Readiness {
            status: "ready".to_owned(),
        })
        .into_response(),
        _ => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "Service unavailable",
        ),
    }
}

async fn not_found() -> Response {
    let mut response = problem(StatusCode::NOT_FOUND, "not_found", "Not found");
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn method_not_allowed() -> Response {
    problem(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "Method not allowed",
    )
}

fn problem(status: StatusCode, code: &str, title: &str) -> Response {
    let body = Problem {
        r#type: format!("urn:filesync:problem:{code}"),
        title: title.to_owned(),
        status: status.as_u16(),
        code: code.to_owned(),
    };
    let mut response = (status, Json(body)).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/problem+json"),
    );
    response
}
