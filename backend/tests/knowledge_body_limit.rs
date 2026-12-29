//! An oversized knowledge request answers like any other broken input limit (CH-34 R11).

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header, response::Parts},
};
use serde_json::{Value, json};
use skillkeeper::{AuthSettings, app, open_database};
use tower::ServiceExt;

const TOKEN: &str = "setup-token-for-tests-only";

async fn send(
    router: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: String,
) -> (Parts, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::from(body)).expect("valid request"))
        .await
        .expect("route response");
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.expect("body");
    (parts, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn an_oversized_body_is_invalid_input() {
    let files = tempfile::tempdir().expect("temporary directory");
    std::fs::write(files.path().join("index.html"), "ok").expect("index");
    let pool = open_database(&files.path().join("data"))
        .await
        .expect("database");
    let auth = AuthSettings {
        pool,
        setup_token: Some(TOKEN.to_owned()),
        secure_cookies: true,
    };
    let router = app(files.path(), auth).expect("valid app");

    let password = format!("{:016x}", getrandom::u64().expect("random"));
    let setup = json!({"setupToken": TOKEN, "username": "alice", "password": password});
    let uri = "/api/v1/auth/setup";
    let (parts, login) = send(&router, Method::POST, uri, &[], setup.to_string()).await;
    let cookie = parts.headers[header::SET_COOKIE].to_str().expect("cookie");
    let headers = [
        ("cookie", cookie.split(';').next().unwrap_or_default()),
        ("x-csrf-token", login["csrfToken"].as_str().expect("token")),
    ];

    let large = " ".repeat(128 * 1024 + 1);
    for (method, uri) in [
        (Method::POST, "/api/v1/knowledge"),
        (Method::PUT, "/api/v1/knowledge/any"),
    ] {
        let (parts, body) = send(&router, method, uri, &headers, large.clone()).await;
        assert_eq!(parts.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(body["error"], "invalid_input", "{uri}");
    }
}
