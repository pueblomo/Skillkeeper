//! Delivery of outbox events to consumers (CH-37 requirements R1-R10).

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use skillkeeper::{
    AuthSettings, app, open_database,
    outbox::{self, Consumer, Delivery, HANDLER_TIMEOUT, Handling, Kind, POLL_INTERVAL},
};
use sqlx::SqlitePool;
use std::{
    fs,
    future::{Future, pending},
    process::Command,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;
use tokio::{
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
    time::timeout,
};
use tower::ServiceExt;

const OWNER: &str = "owner-1";
/// Later than every retry wait after `NOW`.
const LATER: i64 = 1_000_000_000;
const NOW: i64 = 1_000;
/// Generous, so a slow machine does not fail a test that waits for the worker.
const PATIENCE: Duration = Duration::from_secs(30);

/// A migrated data directory with one user.
async fn database() -> (TempDir, SqlitePool) {
    let files = tempfile::tempdir().expect("temporary directory");
    let pool = open_database(files.path()).await.expect("database");
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, created_at) VALUES (?, 'alice', '-', 0)",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .expect("user");
    (files, pool)
}

async fn publish(pool: &SqlitePool, kind: Kind, subject: &str) {
    let mut connection = pool.acquire().await.expect("connection");
    outbox::publish(&mut connection, OWNER, kind, subject, NOW)
        .await
        .expect("publish");
}

async fn round(pool: &SqlitePool, consumers: &[Consumer], now: i64) -> usize {
    outbox::run_once(pool, consumers, now).await.expect("round")
}

fn consumer<F, Fut>(name: &'static str, handle: F) -> Consumer
where
    F: Fn(Delivery) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), &'static str>> + Send + 'static,
{
    Consumer {
        name,
        timeout: HANDLER_TIMEOUT,
        handle: Arc::new(move |delivery| -> Handling { Box::pin(handle(delivery)) }),
    }
}

/// A consumer that always answers `result` and reports every delivery it gets.
fn recording(
    name: &'static str,
    result: Result<(), &'static str>,
) -> (Consumer, UnboundedReceiver<Delivery>) {
    let (sender, receiver) = unbounded_channel();
    let consumer = consumer(name, move |delivery| {
        sender.send(delivery).expect("test still listens");
        async move { result }
    });
    (consumer, receiver)
}

fn received(receiver: &mut UnboundedReceiver<Delivery>) -> Vec<Delivery> {
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

/// Consumer, subject, attempts, done and last error of every delivery.
async fn deliveries(pool: &SqlitePool) -> Vec<(String, String, i64, bool, Option<String>)> {
    sqlx::query_as(
        "SELECT d.consumer, e.subject_id, d.attempts, d.done_at IS NOT NULL, d.last_error \
         FROM event_deliveries d JOIN outbox_events e ON e.id = d.event_id \
         ORDER BY d.consumer, d.event_id",
    )
    .fetch_all(pool)
    .await
    .expect("deliveries")
}

async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

fn unix_now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock");
    i64::try_from(elapsed.as_secs()).expect("seconds")
}

// R1
#[tokio::test]
async fn publish_in_a_rolled_back_transaction_leaves_no_event() {
    let (_files, pool) = database().await;
    let (seen, mut calls) = recording("seen", Ok(()));
    let mut transaction = pool.begin().await.expect("transaction");
    outbox::publish(
        &mut transaction,
        OWNER,
        Kind::LearningSessionCompleted,
        "session-1",
        NOW,
    )
    .await
    .expect("publish");
    transaction.rollback().await.expect("rollback");

    assert_eq!(count(&pool, "SELECT COUNT(*) FROM outbox_events").await, 0);
    assert_eq!(round(&pool, &[seen], NOW).await, 0);
    assert!(received(&mut calls).is_empty());
}

// R2, R3
#[tokio::test]
async fn an_event_written_before_the_consumer_is_delivered_once() {
    let (_files, pool) = database().await;
    publish(&pool, Kind::LearningSessionCompleted, "session-1").await;
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;
    let types: Vec<String> = sqlx::query_scalar("SELECT type FROM outbox_events ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("types");
    assert_eq!(types, ["LearningSessionCompleted", "AssessmentCompleted"]);

    // Without a consumer nothing is marked, so a later one still gets everything.
    assert_eq!(round(&pool, &[], NOW).await, 0);
    assert!(deliveries(&pool).await.is_empty());

    let (first, mut first_calls) = recording("first", Ok(()));
    let (second, mut second_calls) = recording("second", Ok(()));
    let consumers = [first, second];
    assert_eq!(round(&pool, &consumers, NOW).await, 4);
    for (name, calls) in [("first", &mut first_calls), ("second", &mut second_calls)] {
        let got = received(calls);
        assert_eq!(got.len(), 2, "{name}");
        for delivery in &got {
            assert_eq!(delivery.consumer, name);
            assert_eq!(delivery.event.owner_id, OWNER);
            assert_eq!(delivery.event.created_at, NOW);
        }
        assert!(got[0].event.id < got[1].event.id);
        assert!(matches!(got[0].event.kind, Kind::LearningSessionCompleted));
        assert_eq!(got[0].event.subject_id, "session-1");
        assert!(matches!(got[1].event.kind, Kind::AssessmentCompleted));
        assert_eq!(got[1].event.subject_id, "assessment-1");
    }
    assert_eq!(round(&pool, &consumers, LATER).await, 0);

    let (late, mut late_calls) = recording("late", Ok(()));
    assert_eq!(round(&pool, &[late], LATER).await, 2);
    assert_eq!(received(&mut late_calls).len(), 2);
}

// R8, R9: the handler takes the write lock itself, so the worker must not hold it.
#[tokio::test]
async fn duplicate_delivery_records_one_consumption_key() {
    let (_files, pool) = database().await;
    sqlx::query("CREATE TABLE effects (consumer TEXT NOT NULL)")
        .execute(&pool)
        .await
        .expect("effects table");
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;

    let (sender, mut answers) = unbounded_channel();
    let consumers = ["first", "second"].map(|name| {
        let (pool, sender) = (pool.clone(), sender.clone());
        consumer(name, move |delivery| {
            let (pool, sender) = (pool.clone(), sender.clone());
            async move {
                for _ in 0..2 {
                    let mut transaction = pool
                        .begin_with("BEGIN IMMEDIATE")
                        .await
                        .map_err(|_| "locked")?;
                    let fresh = outbox::consume(&mut transaction, &delivery, NOW)
                        .await
                        .map_err(|_| "consume")?;
                    if fresh {
                        sqlx::query("INSERT INTO effects (consumer) VALUES (?)")
                            .bind(delivery.consumer)
                            .execute(&mut *transaction)
                            .await
                            .map_err(|_| "effect")?;
                    }
                    transaction.commit().await.map_err(|_| "commit")?;
                    sender.send(fresh).expect("test still listens");
                }
                Ok(())
            }
        })
    });
    assert_eq!(round(&pool, &consumers, NOW).await, 2);

    let answers: Vec<bool> = std::iter::from_fn(|| answers.try_recv().ok()).collect();
    assert_eq!(answers, [true, false, true, false]);
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM effects").await, 2);
    assert_eq!(
        deliveries(&pool).await,
        ["first", "second"].map(|name| (name.into(), "assessment-1".into(), 1, true, None))
    );
}

// R8
#[tokio::test]
async fn a_consumed_delivery_that_then_fails_is_not_repeated() {
    let (_files, pool) = database().await;
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;
    let shared = pool.clone();
    let consumers = [consumer("late-failure", move |delivery| {
        let pool = shared.clone();
        async move {
            let mut connection = pool.acquire().await.map_err(|_| "connection")?;
            outbox::consume(&mut connection, &delivery, NOW)
                .await
                .map_err(|_| "consume")?;
            Err("after consume")
        }
    })];
    assert_eq!(round(&pool, &consumers, NOW).await, 1);
    assert_eq!(round(&pool, &consumers, LATER).await, 0);
    assert_eq!(
        deliveries(&pool).await,
        [("late-failure".into(), "assessment-1".into(), 1, true, None)]
    );
    assert_eq!(outbox::failed(&pool).await.expect("failed"), 0);
}

// R4
#[tokio::test]
async fn an_interrupted_worker_delivers_again_after_restart() {
    let (files, pool) = database().await;
    publish(&pool, Kind::LearningSessionCompleted, "session-1").await;
    let (sender, mut started) = unbounded_channel();
    let hanging = consumer("restarted", move |_| {
        sender.send(()).expect("test still listens");
        pending()
    });
    let before = unix_now();
    let worker = tokio::spawn(outbox::run(
        pool.clone(),
        vec![hanging],
        Duration::from_millis(10),
    ));
    timeout(PATIENCE, started.recv())
        .await
        .expect("handler started")
        .expect("signal");
    worker.abort();
    assert!(worker.await.expect_err("aborted").is_cancelled());
    pool.close().await;

    let pool = open_database(files.path()).await.expect("database");
    let (again, mut calls) = recording("restarted", Ok(()));
    let consumers = [again];
    // The interrupted attempt counts, so its wait applies.
    assert_eq!(round(&pool, &consumers, before).await, 0);
    assert_eq!(round(&pool, &consumers, unix_now() + 3_600).await, 1);
    assert_eq!(received(&mut calls)[0].event.subject_id, "session-1");
    assert_eq!(
        deliveries(&pool).await,
        [("restarted".into(), "session-1".into(), 2, true, None)]
    );
}

// R5
#[tokio::test]
async fn failures_back_off_and_stop_after_five_attempts() {
    let (_files, pool) = database().await;
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;
    let (broken, mut calls) = recording("broken", Err("boom"));
    let consumers = [broken];

    let mut now = NOW;
    assert_eq!(round(&pool, &consumers, now).await, 1);
    for wait in [10, 60, 300, 1800] {
        assert_eq!(outbox::failed(&pool).await.expect("failed"), 0);
        assert_eq!(round(&pool, &consumers, now + wait - 1).await, 0, "{wait}");
        now += wait;
        assert_eq!(round(&pool, &consumers, now).await, 1, "{wait}");
    }
    assert_eq!(round(&pool, &consumers, LATER).await, 0);
    assert_eq!(received(&mut calls).len(), 5);
    assert_eq!(outbox::failed(&pool).await.expect("failed"), 1);
    assert_eq!(
        deliveries(&pool).await,
        [(
            "broken".into(),
            "assessment-1".into(),
            5,
            false,
            Some("boom".into())
        )]
    );
}

// R6, R9
#[tokio::test]
async fn poison_events_do_not_block_others() {
    let (_files, pool) = database().await;
    sqlx::query(
        "INSERT INTO outbox_events (owner_id, type, subject_id, created_at) \
         VALUES (?, 'SomethingElse', 'unknown', 0)",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .expect("unknown event");
    for subject in ["panic", "slow", "error", "good"] {
        publish(&pool, Kind::AssessmentCompleted, subject).await;
    }
    let mut poisoned = consumer("poisoned", |delivery| async move {
        match delivery.event.subject_id.as_str() {
            "panic" => panic!("handler panic"),
            "slow" => pending().await,
            "error" => Err("refused"),
            _ => Ok(()),
        }
    });
    poisoned.timeout = Duration::from_millis(50);
    let (healthy, mut calls) = recording("healthy", Ok(()));
    let consumers = [poisoned, healthy];

    // The unknown type reaches no handler.
    let handled = timeout(PATIENCE, round(&pool, &consumers, NOW))
        .await
        .expect("the slow handler is cut off");
    assert_eq!(handled, 8);
    let subjects: Vec<String> = received(&mut calls)
        .into_iter()
        .map(|delivery| delivery.event.subject_id)
        .collect();
    assert_eq!(subjects, ["panic", "slow", "error", "good"]);

    let rows: Vec<(String, String, i64, bool, bool)> = deliveries(&pool)
        .await
        .into_iter()
        .map(|(name, subject, attempts, done, error)| {
            (name, subject, attempts, done, error.is_some())
        })
        .collect();
    let expected = [
        ("healthy", "unknown", false),
        ("healthy", "panic", true),
        ("healthy", "slow", true),
        ("healthy", "error", true),
        ("healthy", "good", true),
        ("poisoned", "unknown", false),
        ("poisoned", "panic", false),
        ("poisoned", "slow", false),
        ("poisoned", "error", false),
        ("poisoned", "good", true),
    ]
    .map(|(name, subject, done)| (name.to_owned(), subject.to_owned(), 1, done, !done));
    assert_eq!(rows, expected);
}

// R7
#[tokio::test]
async fn a_round_is_bounded() {
    let (_files, pool) = database().await;
    for number in 0..25 {
        publish(&pool, Kind::AssessmentCompleted, &number.to_string()).await;
    }
    let (good, _good_calls) = recording("good", Ok(()));
    let consumers = [good];
    for expected in [20, 5, 0] {
        assert_eq!(round(&pool, &consumers, NOW).await, expected);
    }

    // Retries are bounded too: all 25 are due in the second round.
    let (broken, _broken_calls) = recording("broken", Err("boom"));
    let consumers = [broken];
    assert_eq!(round(&pool, &consumers, NOW).await, 20);
    assert_eq!(round(&pool, &consumers, NOW + 10).await, 20);
}

// R7
#[tokio::test]
async fn an_idle_round_changes_nothing() {
    assert_eq!(POLL_INTERVAL, Duration::from_secs(5));
    assert_eq!(HANDLER_TIMEOUT, Duration::from_secs(30));
    let (_files, pool) = database().await;
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;
    let (done, mut done_calls) = recording("done", Ok(()));
    let (waiting, mut waiting_calls) = recording("waiting", Err("boom"));
    let consumers = [done, waiting];
    assert_eq!(round(&pool, &consumers, NOW).await, 2);

    // `data_version` changes when another connection commits a change.
    let mut observer = pool.acquire().await.expect("observer");
    let before: i64 = sqlx::query_scalar("PRAGMA data_version")
        .fetch_one(&mut *observer)
        .await
        .expect("version");
    assert_eq!(round(&pool, &consumers, NOW + 1).await, 0);
    let after: i64 = sqlx::query_scalar("PRAGMA data_version")
        .fetch_one(&mut *observer)
        .await
        .expect("version");
    assert_eq!(after, before);
    assert_eq!(received(&mut done_calls).len(), 1);
    assert_eq!(received(&mut waiting_calls).len(), 1);
}

// R6, R7
#[tokio::test]
async fn the_running_worker_picks_up_new_events() {
    let (_files, pool) = database().await;
    let (sender, mut calls) = unbounded_channel();
    let fragile = consumer("fragile", move |delivery| {
        sender
            .send(delivery.event.subject_id.clone())
            .expect("test still listens");
        async move {
            assert_ne!(delivery.event.subject_id, "panic", "handler panic");
            Ok(())
        }
    });
    let worker = tokio::spawn(outbox::run(
        pool.clone(),
        vec![fragile],
        Duration::from_millis(10),
    ));
    for subject in ["panic", "good"] {
        publish(&pool, Kind::AssessmentCompleted, subject).await;
        let got = timeout(PATIENCE, calls.recv()).await.expect("delivered");
        assert_eq!(got.as_deref(), Some(subject));
    }
    assert!(!worker.is_finished());
    worker.abort();
}

// R10: the log goes to stderr, so this test reads it from a second run of itself.
#[tokio::test]
async fn each_failed_attempt_is_logged() {
    const CHILD: &str = "SKILLKEEPER_TEST_LOG_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let (_files, pool) = database().await;
        sqlx::query(
            "INSERT INTO outbox_events (id, owner_id, type, subject_id, created_at) \
             VALUES (987654, ?, 'AssessmentCompleted', 'assessment-1', 0)",
        )
        .bind(OWNER)
        .execute(&pool)
        .await
        .expect("event");
        let (broken, _calls) = recording("logged-consumer", Err("boom"));
        let consumers = [broken];
        round(&pool, &consumers, NOW).await;
        round(&pool, &consumers, LATER).await;
        return;
    }
    let output = Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", "each_failed_attempt_is_logged", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .expect("child run");
    assert!(output.status.success(), "{output:?}");
    let log = String::from_utf8(output.stderr).expect("UTF-8 log");
    let lines: Vec<String> = log
        .lines()
        .filter(|line| line.contains("logged-consumer"))
        .map(|line| {
            assert!(line.contains("987654"), "{line}");
            assert!(line.contains("AssessmentCompleted"), "{line}");
            line.replace("987654", "")
        })
        .collect();
    assert_eq!(lines.len(), 2, "{log}");
    assert!(lines[0].contains('1'), "{log}");
    assert!(lines[1].contains('2'), "{log}");
}

async fn health(router: &Router) -> (StatusCode, Value) {
    let request = Request::builder()
        .uri("/health")
        .body(Body::empty())
        .expect("request");
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, serde_json::from_slice(&bytes).expect("JSON"))
}

// R10
#[tokio::test]
async fn health_reports_given_up_deliveries() {
    let (files, pool) = database().await;
    fs::write(files.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    let auth = AuthSettings {
        pool: pool.clone(),
        setup_token: None,
        secure_cookies: true,
    };
    let router = app(files.path(), auth).expect("valid app");
    publish(&pool, Kind::AssessmentCompleted, "assessment-1").await;
    publish(&pool, Kind::LearningSessionCompleted, "session-1").await;
    let (broken, _calls) = recording("broken", Err("boom"));
    let consumers = [broken];

    let mut now = NOW;
    for wait in [10, 60, 300, 1800] {
        round(&pool, &consumers, now).await;
        now += wait;
    }
    // Retrying is not given up yet.
    assert_eq!(
        health(&router).await,
        (StatusCode::OK, json!({"status": "ok"}))
    );
    round(&pool, &consumers, now).await;
    assert_eq!(
        health(&router).await,
        (StatusCode::OK, json!({"status": "ok", "failedEvents": 2}))
    );

    sqlx::query("DROP TABLE event_deliveries")
        .execute(&pool)
        .await
        .expect("drop");
    assert_eq!(
        health(&router).await,
        (StatusCode::OK, json!({"status": "degraded"}))
    );
}
