// Test-only security invariants. SPDX-License-Identifier: Apache-2.0

use super::*;
#[tokio::test]
async fn cancelled_requests_keep_password_slots_until_actual_work_finishes()
-> Result<(), Box<dyn std::error::Error>> {
    let work = PasswordWork(Arc::new(Semaphore::new(2)));
    let (started_a, ready_a) = tokio::sync::oneshot::channel();
    let (started_b, ready_b) = tokio::sync::oneshot::channel();
    let (release_a, wait_a) = std::sync::mpsc::channel::<()>();
    let (release_b, wait_b) = std::sync::mpsc::channel::<()>();
    let a = work.clone();
    let b = work.clone();
    let first = tokio::spawn(async move {
        a.run(move || {
            let _ = started_a.send(());
            let _ = wait_a.recv();
        })
        .await
    });
    let second = tokio::spawn(async move {
        b.run(move || {
            let _ = started_b.send(());
            let _ = wait_b.recv();
        })
        .await
    });
    ready_a.await?;
    ready_b.await?;
    first.abort();
    second.abort();
    let _ = first.await;
    let _ = second.await;
    assert!(matches!(work.run(|| ()).await, Err(AuthError::RateLimited)));
    release_a.send(())?;
    release_b.send(())?;
    let _available =
        tokio::time::timeout(std::time::Duration::from_secs(10), work.0.acquire_many(2)).await??;
    Ok(())
}
