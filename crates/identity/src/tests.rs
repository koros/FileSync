// Test-only security invariants. SPDX-License-Identifier: Apache-2.0

use super::*;
#[test]
fn usernames_are_bounded_and_canonical() {
    assert_eq!(
        normalize_username("Alice_01").ok().as_deref(),
        Some("alice_01")
    );
    for value in ["", "1alice", "a/b", "a b", "álîce", "a\0b", &"a".repeat(65)] {
        assert!(normalize_username(value).is_err());
    }
    assert!(normalize_username(&"a".repeat(64)).is_ok());
    assert_eq!(login_bucket("Alice").ok(), login_bucket("alice").ok());
    assert_ne!(login_bucket("alice").ok(), login_bucket("bob").ok());
    assert!(login_bucket("a/b").is_err());
}
#[test]
fn tokens_are_random_canonical_and_not_their_verifiers() -> Result<(), IdentityError> {
    let a = issue_token()?;
    let b = issue_token()?;
    assert_ne!(a.expose(), b.expose());
    assert_eq!(token_verifier(a.expose()).as_ref(), Some(a.verifier()));
    assert_ne!(a.expose().as_bytes(), a.verifier());
    for bad in [
        "",
        "bad",
        &"a".repeat(44),
        &"?".repeat(43),
        &format!("{}=", a.expose()),
    ] {
        assert!(token_verifier(bad).is_none());
    }
    Ok(())
}
#[test]
fn passwords_use_random_salt_and_reject_wrong_or_malformed_values() -> Result<(), IdentityError> {
    let secret = issue_token()?;
    let wrong = issue_token()?;
    let a = hash_password(secret.expose())?;
    let b = hash_password(secret.expose())?;
    assert_ne!(a, b);
    assert!(a.starts_with("$argon2id$v=19$m=65536,t=3,p=1$"));
    assert!(verify_password(&a, secret.expose()));
    assert!(!verify_password(&a, wrong.expose()));
    assert!(!verify_password(&a, &"x".repeat(1025)));
    for bad in [
        "not-a-hash".to_owned(),
        a.replace("m=65536", "m=999999999"),
        a.replace("argon2id", "argon2i"),
        "x".repeat(257),
    ] {
        assert!(!verify_password(&bad, secret.expose()));
    }
    Ok(())
}
#[test]
fn password_creation_bounds_fail_before_expensive_work() {
    for value in ["", "short", &"a".repeat(257)] {
        assert_eq!(hash_password(value), Err(IdentityError::InvalidInput));
    }
}
