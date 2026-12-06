// Test-only transport boundaries. SPDX-License-Identifier: Apache-2.0

use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bearer_header_requires_one_canonical_credential() -> Result<(), Box<dyn std::error::Error>> {
        let mut headers = HeaderMap::new();
        assert_eq!(bearer(&headers), Err(AuthError::Unauthorized));
        headers.insert(
            header::AUTHORIZATION,
            axum::http::HeaderValue::from_bytes(&[0xff])?,
        );
        assert_eq!(bearer(&headers), Err(AuthError::Unauthorized));
        let token = filesync_identity::issue_token()?;
        for value in [
            "Basic wrong".to_owned(),
            "Bearer".to_owned(),
            "Bearer bad".to_owned(),
            format!("Bearer {} ", token.expose()),
        ] {
            headers.insert(header::AUTHORIZATION, value.parse()?);
            assert_eq!(bearer(&headers), Err(AuthError::Unauthorized));
        }
        headers.insert(
            header::AUTHORIZATION,
            format!("bEaReR {}", token.expose()).parse()?,
        );
        assert!(bearer(&headers).is_ok());
        headers.append(
            header::AUTHORIZATION,
            format!("Bearer {}", token.expose()).parse()?,
        );
        assert_eq!(bearer(&headers), Err(AuthError::Unauthorized));
        Ok(())
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;
    use crate::auth::AuthService;
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;
    use tokio::sync::Semaphore;
    #[tokio::test(start_paused = true)]
    async fn request_budget_and_deadline_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
        let pool = PgPoolOptions::new().connect_lazy("postgresql://127.0.0.1:1/unavailable")?;
        let state = ServerState {
            auth: AuthService::new(pool.clone()).await?,
            pool,
            identity_requests: Arc::new(Semaphore::new(1)),
        };
        let permit = state.identity_requests.acquire().await?;
        assert_eq!(
            bounded(&state, async { StatusCode::OK.into_response() })
                .await
                .status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        drop(permit);
        assert_eq!(
            bounded(&state, std::future::pending::<Response>())
                .await
                .status(),
            StatusCode::GATEWAY_TIMEOUT
        );
        assert_eq!(
            bounded(&state, async { StatusCode::OK.into_response() })
                .await
                .status(),
            StatusCode::OK
        );
        Ok(())
    }
    #[test]
    fn errors_have_fixed_status_and_authentication_headers() {
        for (error, status) in [
            (AuthError::Unauthorized, 401),
            (AuthError::InvalidInput, 400),
            (AuthError::AlreadyBootstrapped, 409),
            (AuthError::RateLimited, 429),
            (AuthError::Unavailable, 503),
        ] {
            let response = failure(error);
            assert_eq!(response.status().as_u16(), status);
            if status == 401 {
                assert_eq!(response.headers()["www-authenticate"], "Bearer");
            }
            if status == 429 {
                assert_eq!(response.headers()["retry-after"], "60");
            }
        }
    }
}
