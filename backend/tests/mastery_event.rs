//! An assessment and its event are stored together or not at all (CH-38 requirement 18).

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use skillkeeper::{AuthSettings, app, open_database};
use sqlx::SqlitePool;
use std::fs;
use tower::ServiceExt;

const TOKEN: &str = "setup-token-for-tests-only";

/// Sends JSON and returns the status, the session cookie and the body.
async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    (cookie, csrf): (&str, &str),
    body: &Value,
) -> (StatusCode, String, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("cookie", cookie)
        .header("x-csrf-token", csrf)
        .body(Body::from(body.to_string()))
        .expect("valid request");
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .to_owned();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, cookie, json)
}

/// Numbers of assessments, copied criteria and events.
async fn stored(pool: &SqlitePool) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM assessments), (SELECT COUNT(*) FROM assessment_criteria), \
         (SELECT COUNT(*) FROM outbox_events WHERE type = 'AssessmentCompleted')",
    )
    .fetch_one(pool)
    .await
    .expect("counts")
}

#[tokio::test]
async fn an_assessment_without_its_event_is_not_stored() {
    let files = tempfile::tempdir().expect("temporary directory");
    fs::write(files.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    let pool = open_database(&files.path().join("data"))
        .await
        .expect("database");
    let auth = AuthSettings {
        pool: pool.clone(),
        setup_token: Some(TOKEN.to_owned()),
        secure_cookies: true,
    };
    let router = app(files.path(), auth).expect("valid app");

    // Generated per run, so no password is hard-coded.
    let password = format!("{:016x}", getrandom::u64().expect("random"));
    let body = json!({"setupToken": TOKEN, "username": "alice", "password": password});
    let (status, cookie, account) =
        send(&router, "POST", "/api/v1/auth/setup", ("", ""), &body).await;
    assert!(status.is_success(), "{status} {account}");
    let login = (
        cookie.as_str(),
        account["csrfToken"].as_str().expect("token"),
    );

    let body = json!({"name": "Ownership", "type": "KNOWLEDGE"});
    let (status, _, created) = send(&router, "POST", "/api/v1/competencies", login, &body).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let uri = format!(
        "/api/v1/competencies/{}",
        created["id"].as_str().expect("id")
    );
    let body = json!({"version": 0, "criteria": [
        {"dimension": "UNDERSTANDING", "level": 2, "description": "Explain borrowing"},
    ]});
    let (status, _, reply) = send(&router, "PUT", &format!("{uri}/rubric"), login, &body).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{reply}");

    sqlx::query(
        "CREATE TRIGGER no_events BEFORE INSERT ON outbox_events \
         BEGIN SELECT RAISE(ABORT, 'no events'); END",
    )
    .execute(&pool)
    .await
    .expect("create trigger");
    let uri = format!("{uri}/assessments");
    let body = json!({
        "dimension": "UNDERSTANDING",
        "level": 2,
        "rubricVersion": 1,
        "revision": 0,
        "confirmed": true,
    });
    let (status, _, reply) = send(&router, "POST", &uri, login, &body).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{reply}");
    assert_eq!(stored(&pool).await, (0, 0, 0));

    // Only the event was in the way: the same request now stores everything.
    sqlx::query("DROP TRIGGER no_events")
        .execute(&pool)
        .await
        .expect("drop trigger");
    let (status, _, reply) = send(&router, "POST", &uri, login, &body).await;
    assert_eq!(status, StatusCode::CREATED, "{reply}");
    assert_eq!(stored(&pool).await, (1, 1, 1));
}
