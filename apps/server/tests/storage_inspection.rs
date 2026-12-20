//! Offline operator storage-inspection process contract.
// SPDX-License-Identifier: Apache-2.0

#[cfg(unix)]
mod unix {
    use std::{
        fs,
        io::{self, Write},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        path::PathBuf,
        process::Command,
    };
    use uuid::Uuid;

    struct Root(PathBuf);
    impl Root {
        fn new() -> io::Result<Self> {
            let path = std::env::temp_dir()
                .canonicalize()?
                .join(format!("filesync-inspection-cli-{}", Uuid::new_v4()));
            fs::DirBuilder::new().mode(0o700).create(&path)?;
            Ok(Self(path))
        }
        fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(self.0.join(name))?
                .write_all(bytes)
        }
        fn run(&self) -> io::Result<std::process::Output> {
            Command::new(env!("CARGO_BIN_EXE_filesync-server"))
                .args(["storage-inspect", "--root"])
                .arg(&self.0)
                .env_remove("FILESYNC_DATABASE_URL_FILE")
                .output()
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn inspection_is_offline_aggregate_only_and_never_deletes()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = Root::new()?;
        let blob = format!("{}.blob", Uuid::new_v4());
        let stage = format!("{}.stage", Uuid::new_v4());
        root.write(&blob, b"synthetic")?;
        root.write(&stage, b"")?;
        let result = root.run()?;
        assert!(result.status.success());
        assert!(result.stderr.is_empty());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&result.stdout)?,
            serde_json::json!({
                "schema_version": 1, "dry_run": true, "staging_entries": 1,
                "blob_entries": 1, "entry_bytes": 9,
            })
        );
        assert_eq!(fs::read(root.0.join(blob))?, b"synthetic");
        assert!(root.0.join(stage).exists());
        assert_eq!(fs::read_dir(&root.0)?.count(), 2);
        Ok(())
    }

    #[test]
    fn inspection_errors_are_static_without_partial_stdout() -> io::Result<()> {
        let root = Root::new()?;
        root.write(&format!("{}.blob", Uuid::new_v4()), b"synthetic")?;
        root.write("synthetic-private-name", b"synthetic")?;
        let result = root.run()?;
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert_eq!(result.stderr, b"Storage inspection failed\n");
        assert_eq!(fs::read_dir(&root.0)?.count(), 2);
        Ok(())
    }
}

#[test]
fn inspection_rejects_unsupported_argument_shapes() -> std::io::Result<()> {
    for args in [
        vec!["storage-inspect"],
        vec!["storage-inspect", "--apply"],
        vec!["storage-inspect", "--root", "unused", "--delete"],
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .args(args)
            .output()?;
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
    }
    Ok(())
}

#[cfg(not(unix))]
#[test]
fn inspection_fails_closed_on_unsupported_platforms() -> std::io::Result<()> {
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .args(["storage-inspect", "--root"])
        .arg(std::env::temp_dir())
        .output()?;
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(result.stderr, b"Storage inspection failed\n");
    Ok(())
}
