//! Bounded private operator files; never echo paths or contents in errors.
// SPDX-License-Identifier: Apache-2.0

use std::{io::Read, path::Path};
use zeroize::Zeroizing;

/// Read at most 8 KiB from a private regular file; Unix rejects final-entry symlinks and special entries.
/// Windows file ACLs must be secured by the operator; native credential-vault support is separate.
pub fn read_private_file(path: &Path) -> Result<Zeroizing<String>, &'static str> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    let mut file = options
        .open(path)
        .map_err(|_| "Cannot read private configuration")?;
    let metadata = file
        .metadata()
        .map_err(|_| "Cannot read private configuration")?;
    if !metadata.is_file() {
        return Err("Private configuration must be a regular file");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("Private configuration must be accessible only to its owner");
        }
    }
    let mut value = Zeroizing::new(String::new());
    file.by_ref()
        .take(8193)
        .read_to_string(&mut value)
        .map_err(|_| "Cannot read private configuration")?;
    if value.is_empty() || value.len() > 8192 {
        return Err("Invalid private configuration");
    }
    Ok(value)
}
