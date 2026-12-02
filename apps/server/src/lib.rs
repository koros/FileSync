//! M0 status API and migration runner. No protected data routes exist.
// SPDX-License-Identifier: Apache-2.0

pub mod generated;

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use generated::{Health, Problem, Readiness};
use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::time::Duration;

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
    sqlx::migrate!("../../migrations").run(pool).await
}

/// Build the public status router without identity or file endpoints.
pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route(generated::HEALTH_PATH, get(health))
        .route(generated::READINESS_PATH, get(readiness))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(pool)
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".to_owned(),
    })
}

async fn readiness(State(pool): State<PgPool>) -> Response {
    let probe = sqlx::query_scalar::<_, i32>(
        "SELECT protocol_version FROM filesync_schema WHERE singleton = TRUE",
    )
    .fetch_one(&pool);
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
    problem(StatusCode::NOT_FOUND, "not_found", "Not found")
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
