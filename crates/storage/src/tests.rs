// SPDX-License-Identifier: Apache-2.0
use super::*;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};

struct Root(PathBuf);
impl Root {
    fn new() -> io::Result<Self> {
        let path = std::env::temp_dir()
            .canonicalize()?
            .join(format!("filesync-{}", Uuid::new_v4()));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
    fn count(&self) -> io::Result<usize> {
        Ok(fs::read_dir(&self.0)?.count())
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn exact_bytes_private_publication_and_no_reuse() -> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    let bytes = vec![0x5a; CHUNK_SIZE];
    let hash = ContentHash::of(&bytes);
    let first = store.put(bytes.as_slice(), bytes.len() as u32, hash)?;
    let second = store.put(bytes.as_slice(), bytes.len() as u32, hash)?;
    assert_ne!(first.object_id(), second.object_id());
    assert_eq!(root.count()?, 2);
    let path = root.0.join(format!("{}.blob", first.object_id()));
    assert_eq!(fs::read(&path)?, bytes);
    assert_eq!(fs::metadata(path)?.permissions().mode() & 0o777, 0o600);
    Ok(())
}

#[test]
fn invalid_streams_never_publish() -> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    for (bytes, length, hash, expected) in [
        (&b""[..], 0, ContentHash::of(b""), StorageError::Limit),
        (
            &b""[..],
            CHUNK_SIZE as u32 + 1,
            ContentHash::of(b""),
            StorageError::Limit,
        ),
        (
            &b"ab"[..],
            3,
            ContentHash::of(b"abc"),
            StorageError::Integrity,
        ),
        (
            &b"abcd"[..],
            3,
            ContentHash::of(b"abc"),
            StorageError::Integrity,
        ),
        (
            &b"xyz"[..],
            3,
            ContentHash::of(b"abc"),
            StorageError::Integrity,
        ),
    ] {
        assert!(matches!(store.put(bytes, length, hash), Err(error) if error == expected));
        assert_eq!(root.count()?, 0);
    }
    Ok(())
}

struct FailingReader {
    first: bool,
    error: io::ErrorKind,
}
impl Read for FailingReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if self.first {
            self.first = false;
            output[0] = b'a';
            Ok(1)
        } else {
            Err(io::Error::from(self.error))
        }
    }
}

#[test]
fn failed_and_endlessly_interrupted_reads_are_bounded() -> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    for error in [io::ErrorKind::BrokenPipe, io::ErrorKind::Interrupted] {
        let reader = FailingReader { first: true, error };
        assert!(
            matches!(store.put(reader, 2, ContentHash::of(b"ab")), Err(StorageError::Io(kind)) if kind == error)
        );
        assert_eq!(root.count()?, 0);
    }
    Ok(())
}

#[test]
fn short_reads_retry_and_oversized_stream_probe_are_bounded()
-> Result<(), Box<dyn std::error::Error>> {
    struct ShortReader {
        interruptions: usize,
        bytes: usize,
    }
    impl Read for ShortReader {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            if self.interruptions > 0 {
                self.interruptions -= 1;
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.bytes == 0 {
                return Ok(0);
            }
            self.bytes -= 1;
            output[0] = b'a';
            Ok(1)
        }
    }
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    store.put(
        ShortReader {
            interruptions: 8,
            bytes: 3,
        },
        3,
        ContentHash::of(b"aaa"),
    )?;
    let mut oversized = ShortReader {
        interruptions: 0,
        bytes: 1000,
    };
    assert!(matches!(
        store.put(&mut oversized, 3, ContentHash::of(b"aaa")),
        Err(StorageError::Integrity)
    ));
    assert_eq!(oversized.bytes, 996);
    assert_eq!(root.count()?, 1);
    Ok(())
}

#[test]
fn unsafe_roots_and_symlink_ancestors_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    assert!(BlobStore::open(Path::new("relative")).is_err());
    let alias = root.0.join("alias");
    symlink(&root.0, &alias)?;
    assert!(BlobStore::open(&alias).is_err());
    assert!(BlobStore::open(&alias.join("alias")).is_err());
    assert!(BlobStore::open(&root.0.join("..")).is_err());
    fs::set_permissions(&root.0, fs::Permissions::from_mode(0o755))?;
    assert!(BlobStore::open(&root.0).is_err());
    Ok(())
}

#[test]
fn concurrent_identical_chunks_remain_distinct() -> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    std::thread::scope(|scope| -> Result<(), StorageError> {
        let a = scope.spawn(|| store.put(&b"abc"[..], 3, ContentHash::of(b"abc")));
        let b = scope.spawn(|| store.put(&b"abc"[..], 3, ContentHash::of(b"abc")));
        let a = a.join().map_err(|_| StorageError::Configuration)??;
        let b = b.join().map_err(|_| StorageError::Configuration)??;
        assert_ne!(a.object_id(), b.object_id());
        Ok(())
    })?;
    assert_eq!(root.count()?, 2);
    Ok(())
}

#[test]
fn crash_worker() -> Result<(), Box<dyn std::error::Error>> {
    let Some(root) = std::env::var_os("FILESYNC_STORAGE_CRASH_ROOT") else {
        return Ok(());
    };
    struct CrashReader(bool);
    impl Read for CrashReader {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                std::process::exit(42);
            }
            self.0 = true;
            output[0] = b'a';
            Ok(1)
        }
    }
    BlobStore::open(Path::new(&root))?.put(CrashReader(false), 2, ContentHash::of(b"ab"))?;
    Ok(())
}

#[test]
fn process_death_leaves_only_private_uncommitted_staging() -> Result<(), Box<dyn std::error::Error>>
{
    let root = Root::new()?;
    let status = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", "tests::crash_worker"])
        .env("FILESYNC_STORAGE_CRASH_ROOT", &root.0)
        .status()?;
    assert_eq!(status.code(), Some(42));
    assert_eq!(root.count()?, 1);
    for entry in fs::read_dir(&root.0)? {
        let entry = entry?;
        assert_eq!(
            entry.path().extension().and_then(|s| s.to_str()),
            Some("stage")
        );
        assert_eq!(entry.metadata()?.permissions().mode() & 0o777, 0o600);
    }
    BlobStore::open(&root.0)?.put(&b"ab"[..], 2, ContentHash::of(b"ab"))?;
    assert_eq!(root.count()?, 2);
    Ok(())
}
