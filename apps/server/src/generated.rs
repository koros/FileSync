//! Generated from api/openapi.yaml; do not edit by hand.
// SPDX-License-Identifier: Apache-2.0

use serde::{Deserialize, Serialize};

/// Route for health.
pub const HEALTH_PATH: &str = "/api/v1/health";

/// Route for readiness.
pub const READINESS_PATH: &str = "/api/v1/ready";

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
