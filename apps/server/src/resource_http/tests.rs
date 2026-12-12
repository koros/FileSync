// SPDX-License-Identifier: Apache-2.0
use super::*;
use tower::ServiceExt;
#[test]
fn failures_are_presence_neutral_and_authentication_is_explicit() {
    for (error, status) in [
        (AccessError::Unauthorized, 401),
        (AccessError::NotFound, 404),
        (AccessError::Unavailable, 503),
    ] {
        let response = failure(error);
        assert_eq!(response.status().as_u16(), status);
        assert_eq!(
            response.headers().contains_key(header::WWW_AUTHENTICATE),
            status == 401
        );
    }
}
#[tokio::test]
async fn oversized_paths_are_rejected_before_extracting() -> Result<(), Box<dyn std::error::Error>>
{
    let app = Router::new()
        .route("/{*tail}", get(|| async { StatusCode::OK }))
        .route_layer(axum::middleware::from_fn(path_limit));
    for (path, status) in [
        ("/short".to_owned(), 200),
        (format!("/{}", "x".repeat(200)), 404),
    ] {
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(path)
                    .body(axum::body::Body::empty())?,
            )
            .await?;
        assert_eq!(response.status().as_u16(), status);
    }
    Ok(())
}
