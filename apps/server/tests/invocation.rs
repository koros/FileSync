//! Smoke tests for the bootstrap command's public process interface.
// SPDX-License-Identifier: Apache-2.0

use std::process::Command;

#[test]
fn version_is_machine_readable() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .arg("--version")
        .output()?;
    assert!(output.status.success());
    assert_eq!(output.stdout, b"filesync-server 0.0.0\n");
    assert!(output.stderr.is_empty());
    Ok(())
}

#[test]
fn unsupported_invocation_fails_explicitly() -> std::io::Result<()> {
    for arguments in [vec![], vec!["--version", "unexpected"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .args(arguments)
            .output()?;
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
    }
    Ok(())
}

#[test]
fn no_default_credentials() -> std::io::Result<()> {
    for command in ["serve", "migrate"] {
        let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .arg(command)
            .env_remove("FILESYNC_DATABASE_URL_FILE")
            .output()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("no default credentials"));
        assert!(output.stdout.is_empty());
    }
    Ok(())
}

struct ConfigFixture {
    directory: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl ConfigFixture {
    fn new(contents: &[u8]) -> std::io::Result<Self> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "filesync-config-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder.create(&directory)?;
        let path = directory.join("database-url");
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path)?.write_all(contents)?;
        Ok(Self { directory, path })
    }
}

impl Drop for ConfigFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn invalid_database_configuration_is_bounded_and_redacted() -> std::io::Result<()> {
    for contents in [
        Vec::new(),
        vec![b'x'; 8193],
        b"not-a-database-url\n".to_vec(),
        vec![0xff],
    ] {
        let fixture = ConfigFixture::new(&contents)?;
        let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .arg("serve")
            .env("FILESYNC_DATABASE_URL_FILE", &fixture.path)
            .output()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(!message.contains("not-a-database-url"));
        assert!(message.len() < 256);
    }
    let fixture = ConfigFixture::new(b"placeholder")?;
    std::fs::remove_file(&fixture.path)?;
    let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .arg("migrate")
        .env("FILESYNC_DATABASE_URL_FILE", &fixture.path)
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

#[cfg(unix)]
#[test]
fn database_configuration_rejects_broad_permissions() -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let fixture = ConfigFixture::new(b"placeholder")?;
    std::fs::set_permissions(&fixture.path, std::fs::Permissions::from_mode(0o644))?;
    let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .arg("serve")
        .env("FILESYNC_DATABASE_URL_FILE", &fixture.path)
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("only to its owner"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_is_rejected_without_panicking() -> std::io::Result<()> {
    use std::os::unix::ffi::OsStringExt;
    let argument = std::ffi::OsString::from_vec(vec![0xff]);
    let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .arg(argument)
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn operator_files_reject_symlinks_directories_and_fifos() -> Result<(), Box<dyn std::error::Error>>
{
    let fixture = ConfigFixture::new(b"private synthetic input")?;
    let link = fixture.directory.join("link");
    std::os::unix::fs::symlink(&fixture.path, &link)?;
    assert!(filesync_server::secrets::read_private_file(&link).is_err());
    assert!(filesync_server::secrets::read_private_file(&fixture.directory).is_err());
    let fifo = fixture.directory.join("fifo");
    assert!(Command::new("mkfifo").arg(&fifo).status()?.success());
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = filesync_server::secrets::read_private_file(&fifo).is_err();
        let _ = send.send(result);
    });
    assert!(receive.recv_timeout(std::time::Duration::from_secs(5))?);
    Ok(())
}
