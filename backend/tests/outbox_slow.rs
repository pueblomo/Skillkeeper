//! R5: a retry wait starts when the failed attempt ends, not when it starts.

use skillkeeper::{
    open_database,
    outbox::{self, Consumer, HANDLER_TIMEOUT, Handling, Kind},
};
use std::{sync::Arc, time::Duration};

const NOW: i64 = 1_000;

#[tokio::test]
async fn a_slow_failure_waits_from_its_end() {
    let files = tempfile::tempdir().expect("temporary directory");
    let pool = open_database(files.path()).await.expect("database");
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, created_at) VALUES ('o', 'alice', '-', 0)",
    )
    .execute(&pool)
    .await
    .expect("user");
    let mut connection = pool.acquire().await.expect("connection");
    outbox::publish(&mut connection, "o", Kind::AssessmentCompleted, "a-1", NOW)
        .await
        .expect("publish");
    drop(connection);
    let consumers = [Consumer {
        name: "slow",
        timeout: HANDLER_TIMEOUT,
        handle: Arc::new(|_| -> Handling {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(2)).await;
                Err("failed")
            })
        }),
    }];
    let round = async |now| {
        outbox::run_once(&pool, &consumers, now)
            .await
            .expect("round")
    };

    assert_eq!(round(NOW).await, 1);
    // 2 s of handler plus the 10 s wait.
    assert_eq!(round(NOW + 11).await, 0);
    assert_eq!(round(NOW + 60).await, 1);
}
