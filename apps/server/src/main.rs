//! Explicit FileSync M0 status server and migration command.
// SPDX-License-Identifier: Apache-2.0

use std::{
    io::{Read, Write},
    net::SocketAddr,
    path::Path,
    process::ExitCode,
};

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [argument] if argument == "--version" => {
            match writeln!(
                std::io::stdout().lock(),
                "filesync-server {}",
                env!("CARGO_PKG_VERSION")
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        [argument] if argument == "serve" || argument == "migrate" => {
            let command = if argument == "serve" {
                "serve"
            } else {
                "migrate"
            };
            match start(command).await {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    let _ = writeln!(std::io::stderr().lock(), "{message}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            let _ = writeln!(
                std::io::stderr().lock(),
                "Usage: filesync-server --version | serve | migrate"
            );
            ExitCode::from(2)
        }
    }
}

fn database_url(path: &Path) -> Result<String, &'static str> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = path
            .metadata()
            .map_err(|_| "Cannot read database configuration")?;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("Database configuration must be accessible only to its owner");
        }
    }
    let mut value = String::new();
    std::fs::File::open(path)
        .map_err(|_| "Cannot read database configuration")?
        .take(8193)
        .read_to_string(&mut value)
        .map_err(|_| "Cannot read database configuration")?;
    if value.trim().is_empty() || value.len() > 8192 {
        return Err("Invalid database configuration");
    }
    Ok(value.trim().to_owned())
}

async fn start(command: &str) -> Result<(), &'static str> {
    let path = std::env::var_os("FILESYNC_DATABASE_URL_FILE")
        .ok_or("FILESYNC_DATABASE_URL_FILE is required; no default credentials exist")?;
    let url = database_url(Path::new(&path))?;
    let pool = filesync_server::connect(&url)
        .await
        .map_err(|_| "Database connection failed")?;
    if command == "migrate" {
        return filesync_server::migrate(&pool)
            .await
            .map_err(|_| "Database migration failed");
    }
    let bind: SocketAddr = std::env::var("FILESYNC_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
        .parse()
        .map_err(|_| "Invalid FILESYNC_BIND socket address")?;
    if !bind.ip().is_loopback() && std::env::var("FILESYNC_DEV_HTTP").as_deref() != Ok("1") {
        return Err("Non-loopback HTTP requires explicit FILESYNC_DEV_HTTP=1 for development");
    }
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "Cannot bind server listener")?;
    writeln!(
        std::io::stdout().lock(),
        "LISTENING {}",
        listener
            .local_addr()
            .map_err(|_| "Cannot inspect listener")?
    )
    .map_err(|_| "Cannot write startup status")?;
    axum::serve(listener, filesync_server::router(pool))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "Server transport failed")
}
