// SPDX-License-Identifier: Apache-2.0
use super::*;
use std::{
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink},
    path::PathBuf,
};

struct Root(PathBuf);
impl Root {
    fn new() -> io::Result<Self> {
        let path = std::env::temp_dir()
            .canonicalize()?
            .join(format!("filesync-inspect-{}", Uuid::new_v4()));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
    fn entry(&self, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let path = self.0.join(name);
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?
            .write_all(bytes)?;
        Ok(path)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn name(kind: &str) -> String {
    format!("{}.{kind}", Uuid::new_v4())
}

#[test]
fn aggregate_only_report_counts_links_without_modifying_files()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    let store = BlobStore::open(&root.0)?;
    let empty = store.inspect()?;
    assert_eq!(
        (empty.staging_entries, empty.blob_entries, empty.entry_bytes),
        (0, 0, 0)
    );
    let staged = root.entry(&name("stage"), b"synthetic")?;
    let linked = root.0.join(name("blob"));
    fs::hard_link(&staged, &linked)?;
    root.entry(&name("stage"), b"")?;
    let report = store.inspect()?;
    assert_eq!(
        (
            report.staging_entries,
            report.blob_entries,
            report.entry_bytes
        ),
        (2, 1, 18)
    );
    assert_eq!(fs::read(&staged)?, b"synthetic");
    assert_eq!(fs::read(&linked)?, b"synthetic");
    assert_eq!(fs::read_dir(&root.0)?.count(), 3);
    Ok(())
}

#[test]
fn invalid_entries_return_no_report_and_remain_untouched() -> Result<(), Box<dyn std::error::Error>>
{
    for invalid in [
        "unexpected",
        "00000000-0000-0000-0000-000000000000.blob",
        "AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA.blob",
        "123.blob",
        "11111111-1111-4111-8111-111111111111.other",
    ] {
        let root = Root::new()?;
        let canary = root.entry(invalid, b"synthetic")?;
        assert!(matches!(
            BlobStore::open(&root.0)?.inspect(),
            Err(StorageError::Configuration)
        ));
        assert_eq!(fs::read(canary)?, b"synthetic");
    }
    Ok(())
}

#[test]
fn symlinks_directories_and_fifos_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    for kind in 0..3 {
        let root = Root::new()?;
        let outside = Root::new()?;
        let canary = outside.entry("canary", b"synthetic")?;
        let path = root.0.join(name("blob"));
        match kind {
            0 => symlink(&canary, &path)?,
            1 => fs::create_dir(&path)?,
            _ => {
                assert!(
                    std::process::Command::new("mkfifo")
                        .arg(&path)
                        .status()?
                        .success()
                );
            }
        }
        assert!(matches!(
            BlobStore::open(&root.0)?.inspect(),
            Err(StorageError::Configuration)
        ));
        assert_eq!(fs::read(canary)?, b"synthetic");
        assert_eq!(fs::read_dir(&root.0)?.count(), 1);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn non_utf8_entry_names_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::ffi::OsStringExt;
    let root = Root::new()?;
    fs::write(
        root.0.join(std::ffi::OsString::from_vec(vec![0xff])),
        b"synthetic",
    )?;
    assert!(matches!(
        BlobStore::open(&root.0)?.inspect(),
        Err(StorageError::Configuration)
    ));
    assert_eq!(fs::read_dir(&root.0)?.count(), 1);
    Ok(())
}

#[test]
fn invalid_lengths_and_public_modes_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    for kind in 0..3 {
        let root = Root::new()?;
        let path = root.entry(&name("blob"), b"x")?;
        match kind {
            0 => OpenOptions::new().write(true).open(&path)?.set_len(0)?,
            1 => OpenOptions::new()
                .write(true)
                .open(&path)?
                .set_len(CHUNK_SIZE as u64 + 1)?,
            _ => fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?,
        }
        assert!(matches!(
            BlobStore::open(&root.0)?.inspect(),
            Err(StorageError::Configuration)
        ));
        assert!(path.exists());
    }
    Ok(())
}

#[test]
fn entry_limit_and_iteration_errors_never_return_partial_counts()
-> Result<(), Box<dyn std::error::Error>> {
    let root = Root::new()?;
    root.entry(&name("stage"), b"synthetic")?;
    let store = BlobStore::open(&root.0)?;
    assert!(store.inspect_entries(fs::read_dir(&root.0)?, 1).is_ok());
    root.entry(&name("blob"), b"synthetic")?;
    assert!(matches!(
        store.inspect_entries(fs::read_dir(&root.0)?, 1),
        Err(StorageError::Limit)
    ));
    let entries = fs::read_dir(&root.0)?.chain(std::iter::once(Err(io::ErrorKind::Other.into())));
    assert!(matches!(
        store.inspect_entries(entries, MAX_INSPECTION_ENTRIES),
        Err(StorageError::Io(io::ErrorKind::Other))
    ));
    // A disappeared entry is an incomplete scan, not a deletion signal.
    let entries = fs::read_dir(&root.0)?.collect::<io::Result<Vec<_>>>()?;
    for entry in &entries {
        fs::remove_file(entry.path())?;
    }
    assert!(matches!(
        store.inspect_entries(entries.into_iter().map(Ok), MAX_INSPECTION_ENTRIES),
        Err(StorageError::Io(io::ErrorKind::NotFound))
    ));
    assert_eq!(store.inspect()?.entry_bytes, 0);
    // Opening a root is separate from successfully enumerating it.
    fs::remove_dir(&root.0)?;
    assert!(matches!(
        store.inspect(),
        Err(StorageError::Io(io::ErrorKind::NotFound))
    ));
    Ok(())
}
