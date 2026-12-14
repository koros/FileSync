//! Sensitive identity transport: bounded JSON, no credential logging or cacheable responses.
// SPDX-License-Identifier: Apache-2.0

use crate::{
    ServerState,
    auth::AuthError,
    generated::{Identity, LoginCredentials, SessionResponse},
    problem,
};
use axum::{
    Json,
    extract::{Request, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::time::Duration;
use zeroize::Zeroizing;

fn failure(error: AuthError) -> Response {
    let (status, code) = match &error {
        AuthError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        AuthError::InvalidInput => (StatusCode::BAD_REQUEST, "invalid_request"),
        AuthError::AlreadyBootstrapped => (StatusCode::CONFLICT, "bootstrap_completed"),
        AuthError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        AuthError::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
    };
    // One field-free public error representation is shared by domain errors and HTTP.
    let mut response = problem(status, code, &error.to_string());
    if status == StatusCode::UNAUTHORIZED {
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, header::HeaderValue::from_static("60"));
    }
    response
}
pub(crate) fn bearer(headers: &HeaderMap) -> Result<&str, AuthError> {
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return Err(AuthError::Unauthorized);
    }
    let value = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::Unauthorized)?;
    let (scheme, token) = value.split_once(' ').ok_or(AuthError::Unauthorized)?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return Err(AuthError::Unauthorized);
    }
    if filesync_identity::token_verifier(token).is_none() {
        return Err(AuthError::Unauthorized);
    }
    Ok(token)
}

pub(crate) async fn guard(
    State(state): State<ServerState>,
    request: Request,
    next: Next,
) -> Response {
    let response = bounded(&state, next.run(request)).await;
    let mut response = response;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
        .headers_mut()
        .insert(header::PRAGMA, header::HeaderValue::from_static("no-cache"));
    response
}

async fn bounded(
    state: &ServerState,
    response: impl std::future::Future<Output = Response>,
) -> Response {
    match state.identity_requests.try_acquire() {
        Ok(_permit) => match tokio::time::timeout(Duration::from_secs(10), response).await {
            Ok(response) => response,
            Err(_) => problem(
                StatusCode::GATEWAY_TIMEOUT,
                "request_timeout",
                "Request timed out",
            ),
        },
        Err(_) => failure(AuthError::RateLimited),
    }
}

pub(crate) async fn login(
    State(state): State<ServerState>,
    input: Result<Json<LoginCredentials>, JsonRejection>,
) -> Response {
    let credentials = match input {
        Ok(Json(value)) => value,
        Err(rejection) => {
            return if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
                problem(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "payload_too_large",
                    "Request too large",
                )
            } else {
                failure(AuthError::InvalidInput)
            };
        }
    };
    match state
        .auth
        .login(&credentials.username, Zeroizing::new(credentials.password))
        .await
    {
        Ok(session) => Json(SessionResponse {
            token: session.token.expose().to_owned(),
            expires_in_seconds: session.expires_in_seconds,
        })
        .into_response(),
        Err(error) => failure(error),
    }
}
pub(crate) async fn current_identity(
    State(state): State<ServerState>,
    headers: HeaderMap,
) -> Response {
    let token = match bearer(&headers) {
        Ok(value) => value,
        Err(error) => return failure(error),
    };
    match state.auth.current_user(token).await {
        Ok(user) => Json(Identity {
            user_id: user.id.to_string(),
            username: user.username,
        })
        .into_response(),
        Err(error) => failure(error),
    }
}
pub(crate) async fn logout(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    let token = match bearer(&headers) {
        Ok(value) => value,
        Err(error) => return failure(error),
    };
    match state.auth.logout(token).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => failure(error),
    }
}

#[cfg(test)]
#[path = "auth_http_tests.rs"]
mod verification;
