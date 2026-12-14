//! Generated from api/openapi.yaml; do not edit by hand.
// SPDX-License-Identifier: Apache-2.0

use serde::{Deserialize, Serialize};

/// Route for health.
pub const HEALTH_PATH: &str = "/api/v1/health";

/// Required actions for health.
pub const HEALTH_PERMISSIONS: &[&str] = &[];

/// Route for readiness.
pub const READINESS_PATH: &str = "/api/v1/ready";

/// Required actions for readiness.
pub const READINESS_PERMISSIONS: &[&str] = &[];

/// Route for login.
pub const LOGIN_PATH: &str = "/api/v1/sessions";

/// Required actions for login.
pub const LOGIN_PERMISSIONS: &[&str] = &[];

/// Route for current_identity.
pub const CURRENT_IDENTITY_PATH: &str = "/api/v1/me";

/// Required actions for current_identity.
pub const CURRENT_IDENTITY_PERMISSIONS: &[&str] = &["authenticated"];

/// Route for logout.
pub const LOGOUT_PATH: &str = "/api/v1/sessions/current";

/// Required actions for logout.
pub const LOGOUT_PERMISSIONS: &[&str] = &["presented-session-only"];

/// Route for resource_metadata.
pub const RESOURCE_METADATA_PATH: &str = "/api/v1/resources/{resource_id}";

/// Required actions for resource_metadata.
pub const RESOURCE_METADATA_PERMISSIONS: &[&str] = &["discover"];

/// Public process liveness response.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Health {
    /// Process liveness indicator.
    pub status: String,
}

/// Public readiness response, with no dependency details.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Readiness {
    /// Readiness indicator.
    pub status: String,
}

/// RFC 9457 problem details with a stable application code.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    /// Stable problem type URI.
    pub r#type: String,
    /// Generic public description without sensitive details.
    pub title: String,
    /// HTTP status code.
    pub status: u16,
    /// Stable application error code.
    pub code: String,
}

/// Sensitive local account credentials; never log or debug-print.
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<filesync_server::generated::LoginCredentials>();
/// ```
/// Sensitive local account credentials; never log or debug-print.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoginCredentials {
    /// Local ASCII username; normalized to lowercase.
    pub username: String,
    /// Exact password input, never truncated or normalized.
    pub password: String,
}

/// Sensitive one-time token response; never persist in logs or artifacts.
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<filesync_server::generated::SessionResponse>();
/// ```
/// Sensitive one-time token response; never persist in logs or artifacts.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionResponse {
    /// Opaque credential returned once; not a resource ID.
    pub token: String,
    /// Session lifetime, measured by the authoritative database clock.
    pub expires_in_seconds: u16,
}

/// Current authenticated user only; implies no content or tenant access.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    /// Stable opaque local user ID.
    pub user_id: String,
    /// Canonical local username.
    pub username: String,
}

/// Sensitive authorized metadata only; never log or debug-print names.
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<filesync_server::generated::ResourceMetadata>();
/// ```
/// Sensitive authorized metadata only; never log or debug-print names.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceMetadata {
    /// Stable opaque resource identifier.
    pub resource_id: String,
    /// Display name only; not a path or storage key. DB enforces at most 255 UTF-8 bytes.
    pub name: String,
    /// Named resource kind; conveys no descendant access.
    pub kind: String,
}
