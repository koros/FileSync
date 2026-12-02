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
    for arguments in [vec![], vec!["serve"], vec!["--version", "unexpected"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .args(arguments)
            .output()?;
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("not implemented"));
    }
    Ok(())
}
