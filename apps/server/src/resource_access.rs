//! Current, locked database policy snapshots for presence-neutral metadata access.
//!
//! This is not a file/chunk reader or an authorization cache. No client-supplied
//! membership, policy, principal kind, clock or action grants are accepted.
// SPDX-License-Identifier: Apache-2.0
use crate::generated::ResourceMetadata;
use filesync_policy::{
    Action, Effect, Grant, MAX_GRANTS, Principal, PrincipalKind, Resource, permits,
};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Field-free failures; no IDs, SQL, names, paths, grants or credentials attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError {
    /// Session or underlying identity is not currently valid.
    Unauthorized,
    /// Unknown, malformed or unauthorized resource; deliberately indistinguishable.
    NotFound,
    /// Bounded persistence work could not complete safely.
    Unavailable,
}
impl std::fmt::Display for AccessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unauthorized => "Invalid credentials",
            Self::NotFound => "Not found",
            Self::Unavailable => "Service unavailable",
        })
    }
}
impl std::error::Error for AccessError {}
fn unavailable(_: sqlx::Error) -> AccessError {
    AccessError::Unavailable
}

type StoredGrant = (String, String, i16, Option<i64>, bool, Vec<String>);
fn decode_grants(rows: Vec<StoredGrant>) -> Result<Vec<Grant>, AccessError> {
    // Context IDs are supplied only after loading current trusted rows below.
    if rows.len() > MAX_GRANTS {
        return Err(AccessError::NotFound);
    }
    rows.into_iter()
        .map(|(effect, scope, version, expiry, revoked, actions)| {
            if scope != "self" || actions.is_empty() || actions.len() > 20 {
                return Err(AccessError::NotFound);
            }
            Ok(Grant {
                tenant_id: Uuid::nil(),
                principal_id: Uuid::nil(),
                resource_id: Uuid::nil(),
                policy_version: u16::try_from(version).map_err(|_| AccessError::NotFound)?,
                effect: match effect.as_str() {
                    "allow" => Effect::Allow,
                    "deny" => Effect::Deny,
                    _ => return Err(AccessError::NotFound),
                },
                expires_at: expiry
                    .map(|value| u64::try_from(value).map_err(|_| AccessError::NotFound))
                    .transpose()?,
                revoked,
                actions: actions
                    .iter()
                    .map(|name| Action::parse(name).ok_or(AccessError::NotFound))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect()
}

async fn authenticate(
    tx: &mut Transaction<'_, Postgres>,
    verifier: &[u8],
) -> Result<Uuid, AccessError> {
    let session=sqlx::query_as::<_,(Uuid,bool)>("SELECT user_id,revoked_at IS NULL AND expires_at>clock_timestamp() FROM identity_sessions WHERE token_verifier=$1 FOR SHARE")
        .bind(verifier).fetch_optional(&mut **tx).await.map_err(unavailable)?.ok_or(AccessError::Unauthorized)?;
    if !session.1 {
        return Err(AccessError::Unauthorized);
    }
    let active = sqlx::query_scalar::<_, bool>(
        "SELECT active FROM identity_users WHERE user_id=$1 FOR SHARE",
    )
    .bind(session.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(unavailable)?;
    if active != Some(true) {
        return Err(AccessError::Unauthorized);
    }
    Ok(session.0)
}

// A transaction owns all locks until the consuming projection is materialized.
// Never serialize this context or accept it from a client/positive cache.
pub(crate) struct ReadTransaction {
    pub(crate) tx: Transaction<'static, Postgres>,
    user: Uuid,
    verifier: [u8; 32],
}

pub(crate) struct LockedResource {
    pub(crate) principal: Principal,
    pub(crate) resource: Resource,
    pub(crate) grants: Vec<Grant>,
    name: String,
    pub(crate) kind: String,
}

impl LockedResource {
    pub(crate) fn check(&self, required: &[Action], now: u64) -> Result<(), AccessError> {
        if permits(self.principal, self.resource, required, &self.grants, now) {
            Ok(())
        } else {
            Err(AccessError::NotFound)
        }
    }
}

pub(crate) fn canonical_id(raw: &str) -> Result<Uuid, AccessError> {
    if raw.len() != 36 {
        return Err(AccessError::NotFound);
    }
    let id = Uuid::parse_str(raw).map_err(|_| AccessError::NotFound)?;
    if id.is_nil() || id.to_string() != raw {
        return Err(AccessError::NotFound);
    }
    Ok(id)
}

impl ReadTransaction {
    pub(crate) async fn begin(pool: &PgPool, token: &str) -> Result<Self, AccessError> {
        let verifier = filesync_identity::token_verifier(token).ok_or(AccessError::Unauthorized)?;
        let mut tx = pool.begin().await.map_err(unavailable)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED")
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        sqlx::query("SET LOCAL lock_timeout='2s'")
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        sqlx::query("SET LOCAL statement_timeout='2s'")
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        let user = authenticate(&mut tx, &verifier).await?;
        Ok(Self { tx, user, verifier })
    }

    pub(crate) async fn load(&mut self, id: Uuid) -> Result<LockedResource, AccessError> {
        let tx = &mut self.tx;
        let user = self.user;
        let tenant = sqlx::query_scalar::<_, Uuid>(
            "SELECT tenant_id FROM policy_resources WHERE resource_id=$1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(unavailable)?
        .ok_or(AccessError::NotFound)?;
        let member = sqlx::query_scalar::<_, bool>(
            "SELECT active FROM policy_memberships WHERE tenant_id=$1 AND user_id=$2 FOR SHARE",
        )
        .bind(tenant)
        .bind(user)
        .fetch_optional(&mut **tx)
        .await
        .map_err(unavailable)?;
        if member != Some(true) {
            return Err(AccessError::NotFound);
        }
        let principal=sqlx::query_as::<_,(Uuid,bool)>("SELECT principal_id,active FROM policy_principals WHERE tenant_id=$1 AND user_id=$2 AND kind='human' FOR SHARE")
        .bind(tenant).bind(user).fetch_optional(&mut **tx).await.map_err(unavailable)?.ok_or(AccessError::NotFound)?;
        if !principal.1 {
            return Err(AccessError::NotFound);
        }
        let row=sqlx::query_as::<_,(String,String,i16,bool,bool)>("SELECT name,kind,policy_version,blocked,deleted FROM policy_resources WHERE tenant_id=$1 AND resource_id=$2 FOR SHARE")
        .bind(tenant).bind(id).fetch_optional(&mut **tx).await.map_err(unavailable)?.ok_or(AccessError::NotFound)?;
        let rows=sqlx::query_as::<_,StoredGrant>("SELECT effect,scope,policy_version,CASE WHEN isfinite(expires_at) THEN floor(extract(epoch FROM expires_at))::bigint WHEN expires_at IS NULL THEN NULL ELSE -1 END,revoked_at IS NOT NULL,ARRAY(SELECT action FROM policy_grant_actions a WHERE a.grant_id=g.grant_id ORDER BY action LIMIT 21) FROM policy_grants g WHERE tenant_id=$1 AND resource_id=$2 AND principal_id=$3 ORDER BY grant_id LIMIT 4097")
        .bind(tenant).bind(id).bind(principal.0).fetch_all(&mut **tx).await.map_err(unavailable)?;
        let mut grants = decode_grants(rows)?;
        for grant in &mut grants {
            grant.tenant_id = tenant;
            grant.principal_id = principal.0;
            grant.resource_id = id;
        }

        Ok(LockedResource {
            principal: Principal {
                tenant_id: tenant,
                principal_id: principal.0,
                kind: PrincipalKind::Human,
                identity_active: true,
                membership_active: true,
                active: true,
            },
            resource: Resource {
                tenant_id: tenant,
                resource_id: id,
                policy_version: u16::try_from(row.2).map_err(|_| AccessError::NotFound)?,
                blocked: row.3,
                deleted: row.4,
            },
            grants,
            name: row.0,
            kind: row.1,
        })
    }

    pub(crate) async fn current_time(&mut self) -> Result<u64, AccessError> {
        let (now,valid)=sqlx::query_as::<_,(i64,bool)>("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint,revoked_at IS NULL AND expires_at>clock_timestamp() FROM identity_sessions WHERE token_verifier=$1")
            .bind(self.verifier.as_slice()).fetch_one(&mut *self.tx).await.map_err(unavailable)?;
        if !valid {
            return Err(AccessError::Unauthorized);
        }
        u64::try_from(now).map_err(|_| AccessError::Unavailable)
    }
}

/// Read only the explicitly discover-authorized resource projection.
///
/// Route action declarations must include discover. Current session, user,
/// membership, principal and resource rows stay locked through materialization.
/// Grant mutations serialize through the resource epoch. Expiry uses the database
/// clock immediately before the decision; no positive decision is cached.
pub async fn metadata(
    pool: &PgPool,
    token: &str,
    raw_id: &str,
    required: &[&str],
) -> Result<ResourceMetadata, AccessError> {
    let mut access = ReadTransaction::begin(pool, token).await?;
    let id = canonical_id(raw_id)?;
    if required.is_empty() || required.len() > 20 {
        return Err(AccessError::NotFound);
    }
    let actions = required
        .iter()
        .map(|name| Action::parse(name).ok_or(AccessError::NotFound))
        .collect::<Result<Vec<_>, _>>()?;
    if !actions.contains(&Action::Discover) {
        return Err(AccessError::NotFound);
    }
    let locked = access.load(id).await?;
    locked.check(&actions, access.current_time().await?)?;
    let result = ResourceMetadata {
        resource_id: id.to_string(),
        name: locked.name,
        kind: locked.kind,
    };
    access.tx.commit().await.map_err(unavailable)?;
    Ok(result)
}

#[cfg(test)]
mod tests;
