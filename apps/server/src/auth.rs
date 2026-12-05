//! Operator bootstrap, bounded password work and database-authoritative opaque sessions.
// SPDX-License-Identifier: Apache-2.0

use filesync_identity::{
    SessionToken, hash_password, issue_token, normalize_username, token_verifier, verify_password,
};
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::Semaphore;
use uuid::Uuid;
use zeroize::Zeroizing;

/// Safe public error categories; credentials and raw persistence errors are never attached.
#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    /// Credentials or current session are not valid.
    Unauthorized,
    /// The request violates public input bounds.
    InvalidInput,
    /// Operator bootstrap was already completed.
    AlreadyBootstrapped,
    /// Persistent rate budget or bounded password workers are exhausted.
    RateLimited,
    /// Identity persistence or vetted cryptography is unavailable.
    Unavailable,
}
impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unauthorized => "Invalid credentials",
            Self::InvalidInput => "Invalid request",
            Self::AlreadyBootstrapped => "Operator bootstrap already completed",
            Self::RateLimited => "Too many requests",
            Self::Unavailable => "Service unavailable",
        })
    }
}
impl std::error::Error for AuthError {}

/// Authenticated local identity; this grants no resource or tenant rights by itself.
pub struct UserIdentity {
    /// Stable randomly generated local user identifier.
    pub id: Uuid,
    /// Canonical ASCII local username, without hidden resource metadata.
    pub username: String,
}

/// A successful login; deliberately not Debug to protect its one-time bearer value.
pub struct IssuedSession {
    /// Newly issued bearer credential, returned once and never stored as plaintext.
    pub token: SessionToken,
    /// Explicit session lifetime in seconds.
    pub expires_in_seconds: u16,
}

#[derive(Clone)]
struct PasswordWork(Arc<Semaphore>);
impl PasswordWork {
    async fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, AuthError> {
        let permit = self
            .0
            .clone()
            .try_acquire_owned()
            .map_err(|_| AuthError::RateLimited)?;
        tokio::task::spawn_blocking(move || {
            // Keep the slot until the actual CPU work ends, even if its request is cancelled.
            let _permit = permit;
            job()
        })
        .await
        .map_err(|_| AuthError::Unavailable)
    }
}

/// Shared identity service. Authorization checks always query current DB state.
#[derive(Clone)]
pub struct AuthService {
    pool: PgPool,
    work: PasswordWork,
    dummy_hash: Arc<String>,
}
impl AuthService {
    /// Initialize the bounded worker pool and fresh in-memory unknown-user timing hash.
    pub async fn new(pool: PgPool) -> Result<Self, AuthError> {
        let work = PasswordWork(Arc::new(Semaphore::new(2)));
        let dummy = issue_token().map_err(|_| AuthError::Unavailable)?;
        let password = Zeroizing::new(dummy.expose().to_owned());
        let dummy_hash = work
            .run(move || hash_password(&password))
            .await?
            .map_err(|_| AuthError::Unavailable)?;
        Ok(Self {
            pool,
            work,
            dummy_hash: Arc::new(dummy_hash),
        })
    }

    /// Bootstrap exactly one operator through a local, operator-controlled command only.
    ///
    /// User creation and the one-time marker commit together; a losing racer rolls back.
    pub async fn bootstrap(
        &self,
        username: &str,
        password: Zeroizing<String>,
    ) -> Result<UserIdentity, AuthError> {
        let username = normalize_username(username).map_err(|_| AuthError::InvalidInput)?;
        let exists =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM identity_bootstrap)")
                .fetch_one(&self.pool)
                .await
                .map_err(|_| AuthError::Unavailable)?;
        if exists {
            return Err(AuthError::AlreadyBootstrapped);
        }
        let hash = self
            .work
            .run(move || hash_password(&password))
            .await?
            .map_err(|error| match error {
                filesync_identity::IdentityError::InvalidInput => AuthError::InvalidInput,
                _ => AuthError::Unavailable,
            })?;
        let mut random_id = [0u8; 16];
        getrandom::fill(&mut random_id).map_err(|_| AuthError::Unavailable)?;
        let id = uuid::Builder::from_random_bytes(random_id).into_uuid();
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        // An advisory transaction lock orders separate operator processes without a public bootstrap endpoint.
        sqlx::query("SELECT pg_advisory_xact_lock(460857221703)")
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        let exists =
            sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM identity_bootstrap)")
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| AuthError::Unavailable)?;
        if exists {
            return Err(AuthError::AlreadyBootstrapped);
        }
        sqlx::query(
            "INSERT INTO identity_users (user_id,username,password_hash) VALUES ($1,$2,$3)",
        )
        .bind(id)
        .bind(&username)
        .bind(hash)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
        sqlx::query("INSERT INTO identity_bootstrap (singleton,operator_id) VALUES (TRUE,$1)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        Ok(UserIdentity { id, username })
    }

    async fn rate_budget(&self, username: &str) -> Result<(), AuthError> {
        let bucket =
            filesync_identity::login_bucket(username).map_err(|_| AuthError::InvalidInput)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        for (key, limit) in [("all", 30), (bucket.as_str(), 5)] {
            let allowed=sqlx::query_scalar::<_,i32>("INSERT INTO identity_login_limits (bucket,attempts) VALUES ($1,1) ON CONFLICT (bucket) DO UPDATE SET attempts = CASE WHEN identity_login_limits.window_start <= CURRENT_TIMESTAMP - INTERVAL '1 minute' THEN 1 ELSE identity_login_limits.attempts + 1 END, window_start = CASE WHEN identity_login_limits.window_start <= CURRENT_TIMESTAMP - INTERVAL '1 minute' THEN CURRENT_TIMESTAMP ELSE identity_login_limits.window_start END WHERE identity_login_limits.window_start <= CURRENT_TIMESTAMP - INTERVAL '1 minute' OR identity_login_limits.attempts < $2 RETURNING attempts")
                .bind(key).bind(limit).fetch_optional(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
            if allowed.is_none() {
                tx.commit().await.map_err(|_| AuthError::Unavailable)?;
                return Err(AuthError::RateLimited);
            }
        }
        sqlx::query("DELETE FROM identity_login_limits WHERE bucket <> 'all' AND window_start < CURRENT_TIMESTAMP - INTERVAL '10 minutes'").execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)
    }

    /// Verify credentials under persistent global/account rate limits and issue one revocable token.
    pub async fn login(
        &self,
        username: &str,
        password: Zeroizing<String>,
    ) -> Result<IssuedSession, AuthError> {
        let username = normalize_username(username).map_err(|_| AuthError::InvalidInput)?;
        if password.len() > 1024 || password.chars().count() > 256 {
            return Err(AuthError::InvalidInput);
        }
        self.rate_budget(&username).await?;
        let user = sqlx::query_as::<_, (Uuid, String, bool)>(
            "SELECT user_id,password_hash,active FROM identity_users WHERE username=$1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| AuthError::Unavailable)?;
        let stored = user
            .as_ref()
            .map(|(_, hash, _)| hash.clone())
            .unwrap_or_else(|| self.dummy_hash.as_ref().clone());
        let hash = stored.clone();
        let matches = self
            .work
            .run(move || verify_password(&hash, &password))
            .await?;
        let Some((id, _, active)) = user else {
            return Err(AuthError::Unauthorized);
        };
        if !matches || !active {
            return Err(AuthError::Unauthorized);
        }
        // Bounded cleanup never touches a live session; skip rows another transaction owns.
        sqlx::query("DELETE FROM identity_sessions WHERE token_verifier IN (SELECT token_verifier FROM identity_sessions WHERE expires_at <= CURRENT_TIMESTAMP OR revoked_at IS NOT NULL ORDER BY expires_at,token_verifier LIMIT 100 FOR UPDATE SKIP LOCKED)")
            .execute(&self.pool).await.map_err(|_|AuthError::Unavailable)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        sqlx::query("SET LOCAL lock_timeout = '5s'")
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        // Serialize issuance with account state/password changes after the expensive verification.
        let current = sqlx::query_as::<_, (String, bool)>(
            "SELECT password_hash,active FROM identity_users WHERE user_id=$1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
        if !current.is_some_and(|(hash, active)| active && hash == stored) {
            return Err(AuthError::Unauthorized);
        }
        let token = issue_token().map_err(|_| AuthError::Unavailable)?;
        sqlx::query("INSERT INTO identity_sessions (token_verifier,user_id,expires_at) VALUES ($1,$2,CURRENT_TIMESTAMP + INTERVAL '1 hour')")
            .bind(token.verifier().as_slice()).bind(id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        Ok(IssuedSession {
            token,
            expires_in_seconds: 3600,
        })
    }

    /// Resolve only active users and currently unrevoked/unexpired sessions, with no positive cache.
    pub async fn current_user(&self, token: &str) -> Result<UserIdentity, AuthError> {
        let verifier = token_verifier(token).ok_or(AuthError::Unauthorized)?;
        let row=sqlx::query_as::<_,(Uuid,String)>("SELECT u.user_id,u.username FROM identity_sessions s JOIN identity_users u ON u.user_id=s.user_id WHERE s.token_verifier=$1 AND s.revoked_at IS NULL AND s.expires_at > CURRENT_TIMESTAMP AND u.active")
            .bind(verifier.as_slice()).fetch_optional(&self.pool).await.map_err(|_|AuthError::Unavailable)?;
        row.map(|(id, username)| UserIdentity { id, username })
            .ok_or(AuthError::Unauthorized)
    }

    /// Idempotently revoke this canonical bearer value without revealing whether a session existed.
    pub async fn logout(&self, token: &str) -> Result<(), AuthError> {
        let verifier = token_verifier(token).ok_or(AuthError::Unauthorized)?;
        sqlx::query("UPDATE identity_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE token_verifier=$1 AND revoked_at IS NULL").bind(verifier.as_slice()).execute(&self.pool).await.map_err(|_|AuthError::Unavailable)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
