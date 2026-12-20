// SPDX-License-Identifier: Apache-2.0
use super::*;
use filesync_policy::{ACTION_CATALOG, Effect, PrincipalKind};
use filesync_protocol::Manifest;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    path::PathBuf,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;
struct Fixture {
    root: PathBuf,
    store: BlobStore,
    principal: Principal,
    resource: Resource,
    grant: Grant,
    binding: ReadBinding,
}
impl Fixture {
    fn new(bytes: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        let root = std::env::temp_dir()
            .canonicalize()?
            .join(format!("filesync-read-{}", Uuid::new_v4()));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let store = BlobStore::open(&root)?;
        let manifest = Manifest::scan_reader(bytes)?;
        let chunk = manifest.chunks().first().ok_or("nonempty fixture")?.clone();
        let receipt = store.put(bytes, chunk.length(), chunk.sha256())?;
        let principal = Principal {
            tenant_id: Uuid::from_u128(1),
            principal_id: Uuid::from_u128(2),
            kind: PrincipalKind::Human,
            identity_active: true,
            membership_active: true,
            active: true,
        };
        let resource = Resource {
            tenant_id: principal.tenant_id,
            resource_id: Uuid::from_u128(3),
            policy_version: 1,
            blocked: false,
            deleted: false,
        };
        let grant = Grant {
            tenant_id: resource.tenant_id,
            principal_id: principal.principal_id,
            resource_id: resource.resource_id,
            policy_version: 1,
            actions: REVISION_READ_ACTIONS.to_vec(),
            effect: Effect::Allow,
            expires_at: None,
            revoked: false,
        };
        let binding = ReadBinding::from_trusted_catalog(
            resource.tenant_id,
            resource.resource_id,
            Uuid::from_u128(4),
            receipt.object_id(),
            chunk,
        );
        Ok(Self {
            root,
            store,
            principal,
            resource,
            grant,
            binding,
        })
    }
    fn read(&self) -> Result<VerifiedChunk, RetrievalError> {
        self.store.read_authorized(
            ReadPolicy {
                principal: self.principal,
                resource: self.resource,
                grants: std::slice::from_ref(&self.grant),
                now: 100,
            },
            &self.binding,
        )
    }
    fn path(&self) -> PathBuf {
        self.root.join(format!("{}.blob", self.binding.object))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn exact_verified_bytes_and_maximum_chunk() -> TestResult {
    for bytes in [b"synthetic".to_vec(), vec![0x5a; CHUNK_SIZE]] {
        let f = Fixture::new(&bytes)?;
        assert_eq!(f.read()?.as_bytes(), bytes);
    }
    Ok(())
}

#[test]
fn every_right_is_required_and_denials_precede_filesystem_access() -> TestResult {
    let mut f = Fixture::new(b"synthetic")?;
    // Remove the object: touching storage before denying would return Unavailable.
    fs::remove_file(f.path())?;
    for (action, _) in ACTION_CATALOG {
        f.grant.actions = vec![*action];
        assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    }
    for omitted in REVISION_READ_ACTIONS {
        f.grant.actions = REVISION_READ_ACTIONS
            .iter()
            .copied()
            .filter(|a| a != omitted)
            .collect();
        assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    }
    f.grant.actions = REVISION_READ_ACTIONS.to_vec();
    f.grant.effect = Effect::Deny;
    assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    f.grant.effect = Effect::Allow;
    f.grant.revoked = true;
    assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    f.grant.revoked = false;
    f.grant.expires_at = Some(100);
    assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    f.grant.expires_at = None;
    assert!(matches!(f.read(), Err(RetrievalError::Unavailable)));
    Ok(())
}

#[test]
fn foreign_context_invalid_references_and_inactive_identity_deny() -> TestResult {
    for variant in 0..8 {
        let mut f = Fixture::new(b"synthetic")?;
        match variant {
            0 => f.binding.tenant = Uuid::new_v4(),
            1 => f.binding.resource = Uuid::new_v4(),
            2 => f.binding.revision = Uuid::nil(),
            3 => f.binding.object = Uuid::nil(),
            4 => f.principal.identity_active = false,
            5 => f.principal.kind = PrincipalKind::Service,
            6 => {
                f.binding.chunk = serde_json::from_str(&format!(
                    "{{\"sha256\":\"{}\",\"length\":0}}",
                    f.binding.chunk.sha256().to_hex()
                ))?
            }
            _ => {
                f.binding.chunk = serde_json::from_str(&format!(
                    "{{\"sha256\":\"{}\",\"length\":{}}}",
                    f.binding.chunk.sha256().to_hex(),
                    CHUNK_SIZE + 1
                ))?
            }
        }
        assert!(matches!(f.read(), Err(RetrievalError::NotFound)));
    }
    Ok(())
}

#[test]
fn corrupt_partial_excess_or_public_objects_never_return_bytes() -> TestResult {
    for variant in 0..4 {
        let f = Fixture::new(b"abc")?;
        match variant {
            0 => fs::write(f.path(), b"xyz")?,
            1 => fs::write(f.path(), b"ab")?,
            2 => fs::write(f.path(), b"abcd")?,
            _ => fs::set_permissions(f.path(), fs::Permissions::from_mode(0o644))?,
        }
        assert!(matches!(f.read(), Err(RetrievalError::Unavailable)));
    }
    Ok(())
}

#[test]
fn symlink_directory_and_fifo_are_never_followed_or_read() -> TestResult {
    for variant in 0..3 {
        let f = Fixture::new(b"synthetic")?;
        let outside = Fixture::new(b"synthetic")?;
        fs::remove_file(f.path())?;
        match variant {
            0 => symlink(outside.path(), f.path())?,
            1 => fs::create_dir(f.path())?,
            _ => {
                assert!(
                    std::process::Command::new("mkfifo")
                        .arg(f.path())
                        .status()?
                        .success()
                );
            }
        }
        assert!(matches!(f.read(), Err(RetrievalError::Unavailable)));
        assert_eq!(outside.read()?.as_bytes(), b"synthetic");
    }
    Ok(())
}

#[test]
fn reader_errors_retries_and_exact_extra_byte_bound() -> TestResult {
    struct Reader {
        remaining: usize,
        interruptions: usize,
        fail: bool,
    }
    impl Read for Reader {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            if self.interruptions > 0 {
                self.interruptions -= 1;
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.fail {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            if self.remaining == 0 {
                return Ok(0);
            }
            bytes[0] = b'a';
            self.remaining -= 1;
            Ok(1)
        }
    }
    let manifest = Manifest::scan_reader(&b"aaa"[..])?;
    let chunk = manifest.chunks().first().ok_or("nonempty fixture")?;
    assert_eq!(
        read_verified(
            Reader {
                remaining: 3,
                interruptions: 8,
                fail: false
            },
            chunk
        )?
        .as_bytes(),
        b"aaa"
    );
    for reader in [
        Reader {
            remaining: 3,
            interruptions: 9,
            fail: false,
        },
        Reader {
            remaining: 3,
            interruptions: 0,
            fail: true,
        },
        Reader {
            remaining: 2,
            interruptions: 0,
            fail: false,
        },
    ] {
        assert!(matches!(
            read_verified(reader, chunk),
            Err(RetrievalError::Unavailable)
        ));
    }
    let mut oversized = Reader {
        remaining: 1000,
        interruptions: 0,
        fail: false,
    };
    assert!(matches!(
        read_verified(&mut oversized, chunk),
        Err(RetrievalError::Unavailable)
    ));
    assert_eq!(oversized.remaining, 996);
    assert!(RetrievalError::NotFound.to_string().len() < 30);
    Ok(())
}
