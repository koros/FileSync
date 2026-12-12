//! Resource routes and their actual, shared permission declarations.
// SPDX-License-Identifier: Apache-2.0
use crate::{
    ServerState, auth_http, generated, problem,
    resource_access::{self, AccessError},
};
use axum::middleware::Next;
use axum::{
    Json, Router,
    extract::{Path, Request, State, rejection::PathRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;

/// Supported methods are shared between registration and matrix reporting.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceMethod {
    /// Read-only metadata retrieval.
    Get,
}

pub(crate) async fn path_limit(request: Request, next: Next) -> Response {
    if request.uri().path().len() > 128 {
        return failure(AccessError::NotFound);
    }
    next.run(request).await
}

/// An actual GET route declaration used by both routing and permission reporting.
#[derive(Serialize)]
pub struct ResourceRoute {
    /// HTTP method from this GET-only route registry.
    pub method: ResourceMethod,
    /// Versioned OpenAPI/Axum route template.
    pub path: &'static str,
    /// Actions passed to the common current-policy evaluator.
    pub permissions: &'static [&'static str],
}
/// Exact registry from which protected metadata routes are constructed.
pub const RESOURCE_ROUTES: &[ResourceRoute] = &[ResourceRoute {
    method: ResourceMethod::Get,
    path: generated::RESOURCE_METADATA_PATH,
    permissions: generated::RESOURCE_METADATA_PERMISSIONS,
}];

pub(crate) fn routes() -> Router<ServerState> {
    let mut router = Router::new();
    for declaration in RESOURCE_ROUTES {
        router = match declaration.method {
            ResourceMethod::Get => router.route(
                declaration.path,
                get(
                    move |State(state): State<ServerState>,
                          headers: HeaderMap,
                          path: Result<Path<String>, PathRejection>| async move {
                        let token = match auth_http::bearer(&headers) {
                            Ok(value) => value,
                            Err(_) => return failure(AccessError::Unauthorized),
                        };
                        let raw = match path {
                            Ok(Path(value)) => value,
                            Err(_) => String::new(),
                        };
                        match resource_access::metadata(
                            &state.pool,
                            token,
                            &raw,
                            declaration.permissions,
                        )
                        .await
                        {
                            Ok(value) => Json(value).into_response(),
                            Err(error) => failure(error),
                        }
                    },
                ),
            ),
        };
    }
    router
}
fn failure(error: AccessError) -> Response {
    let (status, code) = match error {
        AccessError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        AccessError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
        AccessError::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
    };
    let mut response = problem(status, code, &error.to_string());
    if error == AccessError::Unauthorized {
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
    }
    response
}
#[cfg(test)]
mod tests;
