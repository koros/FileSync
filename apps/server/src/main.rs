//! Explicit FileSync status server and offline operator commands.
// SPDX-License-Identifier: Apache-2.0

use std::{io::Write, net::SocketAddr, path::Path, process::ExitCode};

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
        [command, flag, path] if command == "bootstrap" && flag == "--credentials-file" => {
            match bootstrap(Path::new(path)).await {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    let _ = writeln!(std::io::stderr().lock(), "{message}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, flag, path] if command == "storage-inspect" && flag == "--root" => {
            match inspect_storage(Path::new(path)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    let _ = writeln!(std::io::stderr().lock(), "{message}");
                    ExitCode::FAILURE
                }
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
                "Usage: filesync-server --version | serve | migrate | bootstrap --credentials-file FILE | storage-inspect --root DIRECTORY"
            );
            ExitCode::from(2)
        }
    }
}

fn inspect_storage(root: &Path) -> Result<(), &'static str> {
    let report = filesync_storage::BlobStore::open(root)
        .and_then(|store| store.inspect())
        .map_err(|_| "Storage inspection failed")?;
    let result = serde_json::json!({
        "schema_version": 1,
        "dry_run": true,
        "staging_entries": report.staging_entries,
        "blob_entries": report.blob_entries,
        "entry_bytes": report.entry_bytes,
    });
    writeln!(std::io::stdout().lock(), "{result}").map_err(|_| "Cannot write inspection report")
}

fn database_url(path: &Path) -> Result<zeroize::Zeroizing<String>, &'static str> {
    let value = filesync_server::secrets::read_private_file(path)?;
    if value.trim().is_empty() {
        return Err("Invalid database configuration");
    }
    Ok(value)
}

async fn configured_pool() -> Result<sqlx::PgPool, &'static str> {
    let path = std::env::var_os("FILESYNC_DATABASE_URL_FILE")
        .ok_or("FILESYNC_DATABASE_URL_FILE is required; no default credentials exist")?;
    let url = database_url(Path::new(&path))?;
    filesync_server::connect(url.trim())
        .await
        .map_err(|_| "Database connection failed")
}

async fn bootstrap(path: &Path) -> Result<(), &'static str> {
    let raw = filesync_server::secrets::read_private_file(path)?;
    let credentials: filesync_server::generated::LoginCredentials =
        serde_json::from_str(&raw).map_err(|_| "Invalid bootstrap credentials")?;
    let username = credentials.username;
    let password = zeroize::Zeroizing::new(credentials.password);
    drop(raw);
    let auth = filesync_server::auth::AuthService::new(configured_pool().await?)
        .await
        .map_err(|_| "Identity initialization failed")?;
    auth.bootstrap(&username, password)
        .await
        .map_err(|_| "Operator bootstrap failed or was already completed")?;
    writeln!(std::io::stdout().lock(), "Operator bootstrap completed")
        .map_err(|_| "Cannot write startup status")
}

async fn start(command: &str) -> Result<(), &'static str> {
    let pool = configured_pool().await?;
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
    let app = filesync_server::router(pool)
        .await
        .map_err(|_| "Identity initialization failed")?;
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
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "Server transport failed")
}
