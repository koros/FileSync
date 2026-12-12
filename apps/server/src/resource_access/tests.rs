// SPDX-License-Identifier: Apache-2.0
use super::*;
fn row() -> StoredGrant {
    (
        "allow".into(),
        "self".into(),
        1,
        None,
        false,
        vec!["discover".into()],
    )
}
#[test]
fn stored_rows_are_bounded_and_fail_closed() {
    assert!(decode_grants(vec![row()]).is_ok());
    let mut deny = row();
    deny.0 = "deny".into();
    deny.3 = Some(10);
    assert!(decode_grants(vec![deny]).is_ok());
    for changed in [
        (
            "unknown".into(),
            "self".into(),
            1,
            None,
            false,
            vec!["discover".into()],
        ),
        (
            "allow".into(),
            "subtree".into(),
            1,
            None,
            false,
            vec!["discover".into()],
        ),
        (
            "allow".into(),
            "self".into(),
            -1,
            None,
            false,
            vec!["discover".into()],
        ),
        (
            "allow".into(),
            "self".into(),
            1,
            Some(-1),
            false,
            vec!["discover".into()],
        ),
        ("allow".into(), "self".into(), 1, None, false, vec![]),
        (
            "allow".into(),
            "self".into(),
            1,
            None,
            false,
            vec!["discover".into(); 21],
        ),
        (
            "allow".into(),
            "self".into(),
            1,
            None,
            false,
            vec!["admin".into()],
        ),
    ] {
        assert!(matches!(
            decode_grants(vec![changed]),
            Err(AccessError::NotFound)
        ));
    }
    assert!(matches!(
        decode_grants(vec![row(); MAX_GRANTS + 1]),
        Err(AccessError::NotFound)
    ));
    for error in [
        AccessError::Unauthorized,
        AccessError::NotFound,
        AccessError::Unavailable,
    ] {
        assert!(error.to_string().len() < 30);
    }
}
