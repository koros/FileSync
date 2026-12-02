//! Real PostgreSQL migration and server-process smoke. Run through scripts/integration.py.
// SPDX-License-Identifier: Apache-2.0

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn request(
    address: &str,
    method: &str,
    path: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let mut stream = tokio::net::TcpStream::connect(address).await?;
    stream.write_all(format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").as_bytes()).await?;
    let mut response = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        stream.take(8192).read_to_end(&mut response),
    )
    .await??;
    let text = String::from_utf8(response)?;
    let (headers, body) = text.split_once("\r\n\r\n").ok_or("Invalid HTTP response")?;
    let status: u16 = headers
        .lines()
        .next()
        .ok_or("Missing status")?
        .split_whitespace()
        .nth(1)
        .ok_or("Missing status code")?
        .parse()?;
    let content_type = headers
        .lines()
        .find_map(|line| {
            line.split_once(':')
                .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                .map(|(_, value)| value.trim())
        })
        .ok_or("Missing content-type")?;
    Ok(
        serde_json::json!({"path":path,"method":method.to_lowercase(),"status":status,"content_type":content_type,"body":serde_json::from_str::<serde_json::Value>(body)?}),
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "Requires an isolated PostgreSQL database; use scripts/integration.py"]
async fn empty_database_migration_and_live_server_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let secret_path = std::env::var_os("FILESYNC_TEST_DATABASE_URL_FILE")
        .ok_or("Missing isolated test DB configuration")?;
    let report_path = std::env::var_os("FILESYNC_TEST_CONTRACT_REPORT")
        .ok_or("Missing test report destination")?;
    let url = std::fs::read_to_string(&secret_path)?;
    let pool = filesync_server::connect(url.trim()).await?;
    filesync_server::migrate(&pool).await?;
    filesync_server::migrate(&pool).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM filesync_schema")
            .fetch_one(&pool)
            .await?,
        1
    );
    assert!(
        sqlx::query("INSERT INTO filesync_schema VALUES (FALSE, 1)")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE filesync_schema SET protocol_version = 2")
            .execute(&pool)
            .await
            .is_err()
    );
    let migration = Command::new(env!("CARGO_BIN_EXE_filesync-server"))
        .arg("migrate")
        .env("FILESYNC_DATABASE_URL_FILE", &secret_path)
        .output()?;
    assert!(
        migration.status.success(),
        "Migration process failed (details redacted)"
    );
    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_filesync-server"))
            .arg("serve")
            .env("FILESYNC_DATABASE_URL_FILE", &secret_path)
            .env("FILESYNC_BIND", "127.0.0.1:0")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let stdout = child.0.stdout.take().ok_or("Missing server stdout")?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let result = BufReader::new(stdout).read_line(&mut line).map(|_| line);
        let _ = sender.send(result);
    });
    let line = receiver.recv_timeout(Duration::from_secs(10))??;
    let address = line
        .trim()
        .strip_prefix("LISTENING ")
        .ok_or("Server failed to announce readiness")?;
    let mut reports = Vec::new();
    for (method, path, expected) in [
        ("GET", "/api/v1/health", 200),
        ("GET", "/api/v1/ready", 200),
        ("GET", "/api/v1/resources/unknown", 404),
        ("POST", "/api/v1/health", 405),
    ] {
        let report = request(address, method, path).await?;
        assert_eq!(report["status"], expected);
        reports.push(report);
    }
    std::fs::write(report_path, serde_json::to_vec_pretty(&reports)?)?;
    #[cfg(unix)]
    {
        let signal = Command::new("kill")
            .arg("-INT")
            .arg(child.0.id().to_string())
            .status()?;
        assert!(signal.success());
        assert!(child.0.wait()?.success());
    }
    pool.close().await;
    Ok(())
}
