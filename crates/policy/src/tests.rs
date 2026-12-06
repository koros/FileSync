// SPDX-License-Identifier: Apache-2.0
use super::*;
fn principal() -> Principal {
    Principal {
        tenant_id: Uuid::from_u128(1),
        principal_id: Uuid::from_u128(2),
        kind: PrincipalKind::Human,
        identity_active: true,
        membership_active: true,
        active: true,
    }
}
fn resource() -> Resource {
    Resource {
        tenant_id: Uuid::from_u128(1),
        resource_id: Uuid::from_u128(3),
        policy_version: 1,
        blocked: false,
        deleted: false,
    }
}
fn grant(actions: &[Action], effect: Effect) -> Grant {
    Grant {
        tenant_id: Uuid::from_u128(1),
        principal_id: Uuid::from_u128(2),
        resource_id: Uuid::from_u128(3),
        policy_version: 1,
        actions: actions.to_vec(),
        effect,
        expires_at: None,
        revoked: false,
    }
}
#[test]
fn catalog_is_complete_unique_and_exact() {
    assert_eq!(ACTION_CATALOG.len(), 20);
    for (action, name) in ACTION_CATALOG {
        assert_eq!(Action::parse(name), Some(*action));
        assert_eq!(
            ACTION_CATALOG
                .iter()
                .filter(|(_, other)| other == name)
                .count(),
            1
        );
        assert_eq!(
            ACTION_CATALOG
                .iter()
                .filter(|(other, _)| other == action)
                .count(),
            1
        );
    }
    for unknown in ["", "READ", " read", "read ", "admin", "*", "ai.execute"] {
        assert_eq!(Action::parse(unknown), None);
    }
}
#[test]
fn every_action_requires_an_explicit_self_grant() {
    for (action, _) in ACTION_CATALOG {
        assert!(!permits(principal(), resource(), &[*action], &[], 100));
        assert!(permits(
            principal(),
            resource(),
            &[*action],
            &[grant(&[*action], Effect::Allow)],
            100
        ));
        for (other, _) in ACTION_CATALOG {
            assert_eq!(
                permits(
                    principal(),
                    resource(),
                    &[*action],
                    &[grant(&[*other], Effect::Allow)],
                    100
                ),
                action == other
            );
        }
    }
}
#[test]
fn deny_precedence_is_order_independent_and_per_action() {
    let allow = grant(&[Action::Read, Action::Download], Effect::Allow);
    let deny = grant(&[Action::Read], Effect::Deny);
    for grants in [vec![allow.clone(), deny.clone()], vec![deny, allow]] {
        assert!(!permits(
            principal(),
            resource(),
            &[Action::Read, Action::Download],
            &grants,
            100
        ));
        assert!(permits(
            principal(),
            resource(),
            &[Action::Download],
            &grants,
            100
        ));
    }
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read, Action::Download],
        &[grant(&[Action::Read], Effect::Allow)],
        100
    ));
    assert!(permits(
        principal(),
        resource(),
        &[Action::Read, Action::Download],
        &[
            grant(&[Action::Read], Effect::Allow),
            grant(&[Action::Download], Effect::Allow)
        ],
        100
    ));
}
#[test]
fn tenant_principal_resource_boundaries_have_no_inheritance_or_admin_bypass() {
    let good = grant(&[Action::Read], Effect::Allow);
    let mut other_tenant = good.clone();
    other_tenant.tenant_id = Uuid::from_u128(4);
    let mut other_principal = good.clone();
    other_principal.principal_id = Uuid::from_u128(4);
    let mut parent = good.clone();
    parent.resource_id = Uuid::from_u128(4);
    for unrelated in [other_tenant, other_principal, parent] {
        assert!(!permits(
            principal(),
            resource(),
            &[Action::Read],
            &[unrelated],
            100
        ));
    }
    let mut foreign = resource();
    foreign.tenant_id = Uuid::from_u128(4);
    assert!(!permits(
        principal(),
        foreign,
        &[Action::Read],
        &[good],
        100
    ));
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read],
        &[grant(
            &[
                Action::WorkspaceManage,
                Action::MembershipManage,
                Action::PermissionsManage
            ],
            Effect::Allow
        )],
        100
    ));
    assert!(!permits(
        principal(),
        resource(),
        &[Action::HistoryRead],
        &[grant(&[Action::Read, Action::Download], Effect::Allow)],
        100
    ));
    assert!(!permits(
        principal(),
        resource(),
        &[Action::AiRead],
        &[grant(&[Action::Read], Effect::Allow)],
        100
    ));
}
#[test]
fn current_identity_membership_resource_and_service_blocks_fail_closed() {
    let grants = [grant(&[Action::Read], Effect::Allow)];
    let p = principal();
    for changed in [
        Principal {
            identity_active: false,
            ..p
        },
        Principal {
            membership_active: false,
            ..p
        },
        Principal { active: false, ..p },
        Principal {
            kind: PrincipalKind::Service,
            ..p
        },
        Principal {
            tenant_id: Uuid::nil(),
            ..p
        },
        Principal {
            principal_id: Uuid::nil(),
            ..p
        },
    ] {
        assert!(!permits(changed, resource(), &[Action::Read], &grants, 100));
    }
    let r = resource();
    for changed in [
        Resource { blocked: true, ..r },
        Resource { deleted: true, ..r },
        Resource {
            policy_version: 0,
            ..r
        },
        Resource {
            policy_version: 2,
            ..r
        },
        Resource {
            resource_id: Uuid::nil(),
            ..r
        },
    ] {
        assert!(!permits(p, changed, &[Action::Read], &grants, 100));
    }
}
#[test]
fn expiry_revocation_and_schema_changes_are_observed_on_every_call() {
    let mut allow = grant(&[Action::Read], Effect::Allow);
    allow.expires_at = Some(101);
    assert!(permits(
        principal(),
        resource(),
        &[Action::Read],
        &[allow.clone()],
        100
    ));
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read],
        &[allow.clone()],
        101
    ));
    allow.revoked = true;
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read],
        &[allow],
        100
    ));
    let valid = grant(&[Action::Read], Effect::Allow);
    for revoked in [false, true] {
        let mut deny = grant(&[Action::Read], Effect::Deny);
        deny.expires_at = Some(100);
        deny.revoked = revoked;
        assert!(permits(
            principal(),
            resource(),
            &[Action::Read],
            &[valid.clone(), deny],
            100
        ));
    }
    let mut unknown = valid.clone();
    unknown.policy_version = 2;
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read],
        &[valid, unknown],
        100
    ));
}
#[test]
fn malformed_and_excessive_snapshots_never_allow() {
    let good = grant(&[Action::Read], Effect::Allow);
    for requested in [vec![], vec![Action::Read; 2], vec![Action::Read; 21]] {
        assert!(!permits(
            principal(),
            resource(),
            &requested,
            std::slice::from_ref(&good),
            100
        ));
    }
    for actions in [vec![], vec![Action::Read; 2], vec![Action::Read; 21]] {
        assert!(!permits(
            principal(),
            resource(),
            &[Action::Read],
            &[grant(&actions, Effect::Allow)],
            100
        ));
    }
    assert!(permits(
        principal(),
        resource(),
        &[Action::Read],
        &vec![good.clone(); MAX_GRANTS],
        100
    ));
    assert!(!permits(
        principal(),
        resource(),
        &[Action::Read],
        &vec![good; MAX_GRANTS + 1],
        100
    ));
}
