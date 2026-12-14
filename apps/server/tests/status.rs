//! In-process status and error contract tests without a live database.
// SPDX-License-Identifier: Apache-2.0

use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;
use tower::ServiceExt;

#[tokio::test]
async fn public_routes_have_bounded_generic_responses() -> Result<(), Box<dyn std::error::Error>> {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(50))
        .connect_lazy("postgresql://127.0.0.1:1/unavailable")?;
    let app = filesync_server::router(pool).await?;
    for (method, path, status, expected) in [
        (
            "GET",
            "/api/v1/health",
            200,
            serde_json::json!({"status":"ok"}),
        ),
        (
            "GET",
            "/api/v1/ready",
            503,
            serde_json::json!({"type":"urn:filesync:problem:unavailable","title":"Service unavailable","status":503,"code":"unavailable"}),
        ),
        (
            "GET",
            "/api/v1/unknown",
            404,
            serde_json::json!({"type":"urn:filesync:problem:not_found","title":"Not found","status":404,"code":"not_found"}),
        ),
        (
            "GET",
            "/api/v1/resources/unknown",
            401,
            serde_json::json!({"type":"urn:filesync:problem:unauthorized","title":"Invalid credentials","status":401,"code":"unauthorized"}),
        ),
        (
            "POST",
            "/api/v1/health",
            405,
            serde_json::json!({"type":"urn:filesync:problem:method_not_allowed","title":"Method not allowed","status":405,"code":"method_not_allowed"}),
        ),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(response.status().as_u16(), status);
        let expected_type = if status == 200 {
            "application/json"
        } else {
            "application/problem+json"
        };
        assert_eq!(response.headers()["content-type"], expected_type);
        let bytes = response.into_body().collect().await?.to_bytes();
        assert!(bytes.len() < 1024);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&bytes)?,
            expected
        );
    }
    Ok(())
}
