//! Pure self-only authorization decisions for trusted policy snapshots.
//!
//! Inputs must be loaded from trusted storage with current identity, membership
//! and policy state, never deserialized directly from client claims. This module
//! performs no authentication, I/O, caching, delegation or resource enumeration.
//! Serving content and committing writes require transactional rechecks at the
//! consuming boundary. Service execution stays disabled pending scoped callers.
// SPDX-License-Identifier: Apache-2.0

use uuid::Uuid;

/// Current supported policy schema.
pub const POLICY_VERSION: u16 = 1;
/// Maximum grant rows a consuming adapter may supply to one decision.
pub const MAX_GRANTS: usize = 4096;

/// Granular action; role names never enter the decision function.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Discover the named resource's metadata.
    Discover,
    /// List a container; each returned child still needs Discover.
    List,
    /// Read current content, in conjunction with Download for raw bytes.
    Read,
    /// Download current bytes, in conjunction with Read.
    Download,
    /// Create a new resource in the explicitly named parent.
    Create,
    /// Write a new revision of the explicitly named resource.
    Write,
    /// Rename the named resource.
    Rename,
    /// Move; additional source/destination checks are required.
    Move,
    /// Recoverably delete the named resource.
    Delete,
    /// Restore a deleted resource with destination checks.
    RestoreDeleted,
    /// Read authorized history, independently of current content.
    HistoryRead,
    /// Restore an authorized revision as a new revision.
    HistoryRestore,
    /// Share within separately checked delegation authority.
    Share,
    /// Manage explicit policy within separately checked authority.
    PermissionsManage,
    /// Read content for an AI workflow, with caller/capability intersection.
    AiRead,
    /// Propose AI writes, with caller/capability intersection.
    AiWrite,
    /// Export for an approved AI workflow, with egress controls.
    AiExport,
    /// Manage workspace administration; confers no content rights.
    WorkspaceManage,
    /// Manage tenant membership; confers no content rights.
    MembershipManage,
    /// Read authorized audit records.
    AuditRead,
}

/// Complete, stable action identifiers for policy schema one.
pub const ACTION_CATALOG: &[(Action, &str)] = &[
    (Action::Discover, "discover"),
    (Action::List, "list"),
    (Action::Read, "read"),
    (Action::Download, "download"),
    (Action::Create, "create"),
    (Action::Write, "write"),
    (Action::Rename, "rename"),
    (Action::Move, "move"),
    (Action::Delete, "delete"),
    (Action::RestoreDeleted, "restore_deleted"),
    (Action::HistoryRead, "history.read"),
    (Action::HistoryRestore, "history.restore"),
    (Action::Share, "share"),
    (Action::PermissionsManage, "permissions.manage"),
    (Action::AiRead, "ai.read"),
    (Action::AiWrite, "ai.write"),
    (Action::AiExport, "ai.export"),
    (Action::WorkspaceManage, "workspace.manage"),
    (Action::MembershipManage, "membership.manage"),
    (Action::AuditRead, "audit.read"),
];
impl Action {
    /// Resolve an exact known identifier; aliases/unknown identifiers fail closed.
    pub fn parse(value: &str) -> Option<Self> {
        ACTION_CATALOG
            .iter()
            .find_map(|(action, name)| (*name == value).then_some(*action))
    }
}

/// Human identities and modeled, currently disabled service principals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrincipalKind {
    /// Authenticated local user with active tenant membership.
    Human,
    /// Scoped service/agent; execution is disabled in this baseline.
    Service,
}
/// Trusted current principal state; IDs are tenant-scoped by storage constraints.
#[derive(Clone, Copy, Debug)]
pub struct Principal {
    /// Tenant membership being evaluated.
    pub tenant_id: Uuid,
    /// Tenant-local principal identity, distinct from its human user ID.
    pub principal_id: Uuid,
    /// Human or disabled service principal.
    pub kind: PrincipalKind,
    /// Current underlying identity activation.
    pub identity_active: bool,
    /// Current tenant membership activation.
    pub membership_active: bool,
    /// Current principal activation.
    pub active: bool,
}
/// Current resource context, with no parent-based inheritance.
#[derive(Clone, Copy, Debug)]
pub struct Resource {
    /// Resource's actual tenant from storage.
    pub tenant_id: Uuid,
    /// Stable resource identifier from storage.
    pub resource_id: Uuid,
    /// Known policy format; unknown versions deny.
    pub policy_version: u16,
    /// Global policy block on this resource.
    pub blocked: bool,
    /// Recoverably deleted resources deny ordinary operations in this baseline.
    pub deleted: bool,
}
/// Explicit per-action grant effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Allow only if no matching deny or context failure exists.
    Allow,
    /// Deny matching requested actions regardless of grant order.
    Deny,
}
/// Direct grant to exactly one resource; no dynamic or inherited scope exists.
#[derive(Clone, Debug)]
pub struct Grant {
    /// Tenant containing both principal and resource.
    pub tenant_id: Uuid,
    /// Explicit target principal.
    pub principal_id: Uuid,
    /// Explicit target resource, never a parent wildcard.
    pub resource_id: Uuid,
    /// Known format of the stored grant.
    pub policy_version: u16,
    /// Allowed or denied actions, bounded by the catalog.
    pub actions: Vec<Action>,
    /// Explicit effect.
    pub effect: Effect,
    /// Optional UTC Unix expiry seconds; the exact expiry instant is expired.
    pub expires_at: Option<u64>,
    /// Current revocation flag.
    pub revoked: bool,
}

fn valid_actions(actions: &[Action]) -> bool {
    !actions.is_empty()
        && actions.len() <= ACTION_CATALOG.len()
        && !actions
            .iter()
            .enumerate()
            .any(|(index, action)| actions[..index].contains(action))
}

/// Return a presence-neutral default-deny decision for all required actions.
///
/// No ownership, folder ancestry or administrator role implies an allow. Matching
/// active denies win independent of ordering; expired/revoked grants are ignored.
/// Unknown versions, nil IDs, malformed bounds and inactive state deny. This
/// evaluates self-only policy; a true result is not sufficient for delegation,
/// AI execution, history byte access or source/destination operations on its own.
pub fn permits(
    principal: Principal,
    resource: Resource,
    required: &[Action],
    grants: &[Grant],
    now: u64,
) -> bool {
    if principal.tenant_id.is_nil()
        || principal.principal_id.is_nil()
        || resource.resource_id.is_nil()
        || principal.tenant_id != resource.tenant_id
        || principal.kind != PrincipalKind::Human
        || !principal.identity_active
        || !principal.membership_active
        || !principal.active
        || resource.policy_version != POLICY_VERSION
        || resource.blocked
        || resource.deleted
        || !valid_actions(required)
        || grants.len() > MAX_GRANTS
    {
        return false;
    }
    let matching: Vec<&Grant> = grants
        .iter()
        .filter(|grant| {
            grant.tenant_id == resource.tenant_id
                && grant.principal_id == principal.principal_id
                && grant.resource_id == resource.resource_id
                && !grant.revoked
                && grant.expires_at.is_none_or(|expiry| expiry > now)
        })
        .collect();
    if matching.iter().any(|grant| {
        grant.policy_version != POLICY_VERSION
            || !valid_actions(&grant.actions)
            || (grant.effect == Effect::Deny
                && required.iter().any(|action| grant.actions.contains(action)))
    }) {
        return false;
    }
    required.iter().all(|action| {
        matching
            .iter()
            .any(|grant| grant.effect == Effect::Allow && grant.actions.contains(action))
    })
}

#[cfg(test)]
mod tests;
