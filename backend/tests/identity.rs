//! First-run identity, authentication and owner authorization (spec requirements R1-R14).

use argon2::{Argon2, PasswordHasher};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use skillkeeper::{AuthSettings, app, open_database};
use sqlx::SqlitePool;
use std::{
    fs,
    sync::LazyLock,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tower::ServiceExt;

const TOKEN: &str = "setup-token-for-tests-only";
const SETUP: &str = "/api/v1/auth/setup";
const LOGIN: &str = "/api/v1/auth/login";
const SESSION: &str = "/api/v1/auth/session";
const SESSIONS: &str = "/api/v1/auth/sessions";
const LOGOUT: &str = "/api/v1/auth/logout";

/// Generated per run, so no password is hard-coded.
fn random_password() -> String {
    format!("{:016x}", getrandom::u64().expect("random"))
}

fn password() -> &'static str {
    static PASSWORD: LazyLock<String> = LazyLock::new(random_password);
    &PASSWORD
}

struct Server {
    files: TempDir,
    pool: SqlitePool,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    text: String,
    json: Value,
}

struct Login {
    cookie: String,
    token: String,
    csrf: String,
    user_id: String,
}

async fn server() -> Server {
    let files = tempfile::tempdir().expect("temporary directory");
    fs::write(files.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    let pool = open_database(&files.path().join("data"))
        .await
        .expect("database");
    Server { files, pool }
}

impl Server {
    /// Every router has its own rate-limit window.
    fn router_with(&self, setup_token: Option<&str>, secure_cookies: bool) -> Router {
        let auth = AuthSettings {
            pool: self.pool.clone(),
            setup_token: setup_token.map(str::to_owned),
            secure_cookies,
        };
        app(self.files.path(), auth).expect("valid app")
    }

    fn router(&self) -> Router {
        self.router_with(Some(TOKEN), true)
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.pool)
            .await
            .expect("count")
    }

    async fn users(&self) -> i64 {
        self.count("SELECT COUNT(*) FROM users").await
    }

    async fn sessions(&self) -> i64 {
        self.count("SELECT COUNT(*) FROM sessions").await
    }

    /// There is no API for a second account, so cross-user tests insert it directly.
    async fn insert_user(&self, id: &str, username: &str) {
        let hash = Argon2::default()
            .hash_password(password().as_bytes())
            .expect("hash")
            .to_string();
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES (?, ?, ?, 0)",
        )
        .bind(id)
        .bind(username)
        .bind(hash)
        .execute(&self.pool)
        .await
        .expect("insert user");
    }
}

async fn send(
    router: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<String>,
) -> Reply {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = router
        .clone()
        .oneshot(
            request
                .body(body.map_or_else(Body::empty, Body::from))
                .expect("valid request"),
        )
        .await
        .expect("route response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 65536).await.expect("body");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let json = serde_json::from_str(&text).unwrap_or(Value::Null);
    // R14 and R9: never cached, never shared across origins.
    assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{status}");
    assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    Reply {
        status,
        headers,
        text,
        json,
    }
}

async fn post(router: &Router, uri: &str, body: Value) -> Reply {
    let headers = [("content-type", "application/json")];
    send(router, Method::POST, uri, &headers, Some(body.to_string())).await
}

async fn get(router: &Router, uri: &str, cookie: &str) -> Reply {
    send(router, Method::GET, uri, &[("cookie", cookie)], None).await
}

async fn unsafe_request(
    router: &Router,
    method: Method,
    uri: &str,
    cookie: &str,
    csrf: Option<&str>,
) -> Reply {
    let mut headers = vec![("cookie", cookie)];
    if let Some(csrf) = csrf {
        headers.push(("x-csrf-token", csrf));
    }
    send(router, method, uri, &headers, None).await
}

fn setup_body(token: &str, username: &str, password: &str) -> Value {
    json!({"setupToken": token, "username": username, "password": password})
}

fn login_body(username: &str, password: &str) -> Value {
    json!({"username": username, "password": password})
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` missing in {value}"))
}

fn set_cookie(reply: &Reply) -> &str {
    reply.headers[header::SET_COOKIE]
        .to_str()
        .expect("cookie header")
}

fn attributes(set_cookie: &str) -> Vec<String> {
    set_cookie
        .split(';')
        .skip(1)
        .map(|part| part.trim().to_ascii_lowercase())
        .collect()
}

fn signed_in(reply: &Reply) -> Login {
    assert!(reply.status.is_success(), "{} {}", reply.status, reply.text);
    let cookie = set_cookie(reply)
        .split(';')
        .next()
        .expect("cookie pair")
        .to_owned();
    let token = cookie
        .strip_prefix("skillkeeper_session=")
        .expect("cookie name")
        .to_owned();
    Login {
        cookie,
        token,
        csrf: text(&reply.json, "csrfToken").to_owned(),
        user_id: text(&reply.json, "userId").to_owned(),
    }
}

async fn create_owner(router: &Router) -> Login {
    let reply = post(router, SETUP, setup_body(TOKEN, "alice", password())).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    signed_in(&reply)
}

async fn log_in(router: &Router, username: &str) -> Login {
    let reply = post(router, LOGIN, login_body(username, password())).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    signed_in(&reply)
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str) {
    assert_eq!(reply.status, status, "{}", reply.text);
    assert_eq!(reply.json, json!({ "error": code }));
}

// R1
#[tokio::test]
async fn database_is_created_configured_and_reopened_with_its_data() {
    let server = server().await;
    let data = server.files.path().join("data");
    assert!(data.join("skillkeeper.db").is_file());

    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&server.pool)
        .await
        .expect("journal mode");
    assert_eq!(mode, "wal");
    assert_eq!(server.count("PRAGMA foreign_keys").await, 1);
    assert!(server.count("PRAGMA busy_timeout").await > 0);
    let orphan = sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, csrf_token, created_at, expires_at) \
         VALUES ('s', 'nobody', x'00', 'c', 0, 0)",
    )
    .execute(&server.pool)
    .await;
    assert!(orphan.is_err(), "foreign keys must be enforced");

    let owner = create_owner(&server.router()).await;
    server.pool.close().await;
    let pool = open_database(&data).await.expect("reopen");
    let reopened = Server {
        files: server.files,
        pool,
    };
    assert_eq!(reopened.users().await, 1);
    let reply = get(&reopened.router(), SESSION, &owner.cookie).await;
    assert_eq!(reply.status, StatusCode::OK);
}

// R1
#[tokio::test]
async fn database_creates_missing_parent_directories() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let nested = dir.path().join("a/b/data");
    open_database(&nested).await.expect("database");
    assert!(nested.join("skillkeeper.db").is_file());
}

// R2
#[tokio::test]
async fn setup_is_refused_without_a_configured_or_matching_token() {
    let server = server().await;
    let disabled = server.router_with(None, true);
    for token in ["", TOKEN] {
        let reply = post(&disabled, SETUP, setup_body(token, "alice", password())).await;
        assert_error(&reply, StatusCode::FORBIDDEN, "invalid_setup_token");
        assert!(!reply.headers.contains_key(header::SET_COOKIE));
    }
    let reply = post(
        &server.router(),
        SETUP,
        setup_body("wrong-token-wrong-token", "alice", password()),
    )
    .await;
    assert_error(&reply, StatusCode::FORBIDDEN, "invalid_setup_token");
    // The token is checked before the input.
    let reply = post(
        &server.router(),
        SETUP,
        setup_body("wrong", "a", &password()[..5]),
    )
    .await;
    assert_error(&reply, StatusCode::FORBIDDEN, "invalid_setup_token");
    assert_eq!(server.users().await, 0);
}

// R3, R6
#[tokio::test]
async fn setup_creates_the_first_user_once() {
    let server = server().await;
    let router = server.router();
    let status = get(&router, SETUP, "").await;
    assert_eq!(status.status, StatusCode::OK);
    assert_eq!(status.json, json!({"required": true}));

    let reply = post(&router, SETUP, setup_body(TOKEN, "alice", password())).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    assert_eq!(text(&reply.json, "username"), "alice");
    let owner = signed_in(&reply);
    assert_eq!(
        get(&router, SETUP, "").await.json,
        json!({"required": false})
    );
    let session = get(&router, SESSION, &owner.cookie).await;
    assert_eq!(
        session.json,
        json!({"userId": owner.user_id, "username": "alice", "csrfToken": owner.csrf})
    );

    for token in [TOKEN, "wrong-token-wrong-token"] {
        let again = post(
            &server.router(),
            SETUP,
            setup_body(token, "mallory", password()),
        )
        .await;
        assert_error(&again, StatusCode::CONFLICT, "already_initialized");
    }
    let disabled = server.router_with(None, true);
    let again = post(&disabled, SETUP, setup_body("", "mallory", password())).await;
    assert_error(&again, StatusCode::CONFLICT, "already_initialized");
    assert_eq!(server.users().await, 1);
}

// R3
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_setups_create_exactly_one_user() {
    let server = server().await;
    // Separate routers, so only the database can make this atomic.
    let (first, second) = (server.router(), server.router());
    let (a, b) = tokio::join!(
        post(&first, SETUP, setup_body(TOKEN, "alice", password())),
        post(&second, SETUP, setup_body(TOKEN, "bob", password())),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);
    assert_eq!(server.users().await, 1);
    assert_eq!(server.sessions().await, 1);
}

// R4
#[tokio::test]
async fn setup_rejects_invalid_usernames_and_passwords() {
    let server = server().await;
    let long_name = "a".repeat(65);
    let long_password = "p".repeat(129);
    let cases = [
        ("ab", password()),
        ("   ab   ", password()),
        (long_name.as_str(), password()),
        ("ali\nce", password()),
        ("ali\u{0}ce", password()),
        ("alice", &password()[..11]),
        ("alice", long_password.as_str()),
    ];
    for (username, password) in cases {
        let body = setup_body(TOKEN, username, password);
        let reply = post(&server.router(), SETUP, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    assert_eq!(server.users().await, 0);
}

// R4: limits are inclusive and count characters, not bytes.
#[tokio::test]
async fn setup_accepts_the_length_limits() {
    for (username, password) in [
        ("äöü".to_owned(), "ü".repeat(12)),
        ("ä".repeat(64), "p".repeat(128)),
    ] {
        let server = server().await;
        let router = server.router();
        let body = setup_body(TOKEN, &username, &password);
        let reply = post(&router, SETUP, body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
        assert_eq!(text(&reply.json, "username"), username);
        let login = post(&router, LOGIN, login_body(&username, &password)).await;
        assert_eq!(login.status, StatusCode::OK, "{}", login.text);
    }
}

// R4
#[tokio::test]
async fn usernames_are_trimmed_and_unique_ignoring_case() {
    let server = server().await;
    let router = server.router();
    let reply = post(&router, SETUP, setup_body(TOKEN, "  Alice  ", password())).await;
    assert_eq!(text(&reply.json, "username"), "Alice");
    let login = post(&router, LOGIN, login_body("ALICE", password())).await;
    assert_eq!(login.status, StatusCode::OK, "{}", login.text);
    assert_eq!(text(&login.json, "username"), "Alice");
    let duplicate = sqlx::query(
        "INSERT INTO users (id, username, password_hash, created_at) VALUES ('b', 'aLiCe', 'h', 0)",
    )
    .execute(&server.pool)
    .await;
    assert!(duplicate.is_err());
}

// R4, R9
#[tokio::test]
async fn oversized_and_non_json_bodies_are_refused() {
    let server = server().await;
    let huge = "x".repeat(5000);
    let forms = [
        (SETUP, setup_body(TOKEN, "alice", password()).to_string()),
        (LOGIN, login_body("alice", password()).to_string()),
    ];
    for (uri, body) in forms {
        for content_type in ["text/plain", "application/x-www-form-urlencoded"] {
            let headers = [("content-type", content_type)];
            let router = server.router();
            let reply = send(&router, Method::POST, uri, &headers, Some(body.clone())).await;
            assert_eq!(reply.status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{uri}");
        }
        let oversized = setup_body(TOKEN, "alice", &huge);
        let reply = post(&server.router(), uri, oversized).await;
        assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE, "{uri}");
    }
    assert_eq!(server.users().await, 0);
}

// R5, R6
#[tokio::test]
async fn only_hashes_are_stored_and_no_secret_is_returned() {
    let server = server().await;
    let router = server.router();
    let reply = post(&router, SETUP, setup_body(TOKEN, "alice", password())).await;
    let owner = signed_in(&reply);

    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users")
        .fetch_one(&server.pool)
        .await
        .expect("password hash");
    assert!(hash.starts_with("$argon2id$"), "{hash}");

    assert_eq!(owner.token.len(), 64);
    assert!(owner.token.bytes().all(|b| b.is_ascii_hexdigit()));
    let (stored, csrf): (Vec<u8>, String) =
        sqlx::query_as("SELECT token_hash, csrf_token FROM sessions")
            .fetch_one(&server.pool)
            .await
            .expect("session row");
    assert_eq!(stored, Sha256::digest(owner.token.as_bytes()).to_vec());
    assert_eq!(csrf, owner.csrf);
    assert_ne!(owner.csrf, owner.token);

    let login = post(&router, LOGIN, login_body("alice", password())).await;
    let second = signed_in(&login);
    assert_ne!(second.token, owner.token);
    assert_ne!(second.csrf, owner.csrf);
    let session = get(&router, SESSION, &owner.cookie).await;
    let list = get(&router, SESSIONS, &owner.cookie).await;
    for body in [&reply.text, &login.text, &session.text, &list.text] {
        for secret in [password(), TOKEN, &owner.token, &second.token, "$argon2"] {
            assert!(!body.contains(secret), "{body}");
        }
    }
    assert!(!list.text.contains(&owner.csrf));
}

// R6
#[tokio::test]
async fn session_cookie_attributes_follow_the_secure_setting() {
    for secure in [true, false] {
        let server = server().await;
        let router = server.router_with(Some(TOKEN), secure);
        let setup = post(&router, SETUP, setup_body(TOKEN, "alice", password())).await;
        let login = post(&router, LOGIN, login_body("alice", password())).await;
        for reply in [setup, login] {
            let found = attributes(set_cookie(&reply));
            for wanted in ["httponly", "samesite=strict", "path=/", "max-age=604800"] {
                assert!(found.iter().any(|a| a == wanted), "{wanted}: {found:?}");
            }
            assert_eq!(found.iter().any(|a| a == "secure"), secure, "{found:?}");
        }
    }
}

// R6
#[tokio::test]
async fn sessions_expire_seven_days_after_login_without_renewal() {
    let server = server().await;
    let router = server.router();
    let owner = create_owner(&router).await;
    let lifetime = server
        .count("SELECT expires_at - created_at FROM sessions")
        .await;
    assert_eq!(lifetime, 604_800);

    sqlx::query("UPDATE sessions SET expires_at = expires_at - 1000")
        .execute(&server.pool)
        .await
        .expect("age session");
    let before = server.count("SELECT expires_at FROM sessions").await;
    assert_eq!(
        get(&router, SESSION, &owner.cookie).await.status,
        StatusCode::OK
    );
    assert_eq!(
        server.count("SELECT expires_at FROM sessions").await,
        before
    );
}

// R7
#[tokio::test]
async fn logout_deletes_the_session_and_rejects_a_replayed_cookie() {
    let server = server().await;
    let router = server.router();
    let owner = create_owner(&router).await;
    let reply = unsafe_request(
        &router,
        Method::POST,
        LOGOUT,
        &owner.cookie,
        Some(&owner.csrf),
    )
    .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    let cleared = set_cookie(&reply);
    assert!(cleared.starts_with("skillkeeper_session=;"), "{cleared}");
    assert!(attributes(cleared).iter().any(|a| a == "max-age=0"));
    assert_eq!(server.sessions().await, 0);
    let replay = get(&router, SESSION, &owner.cookie).await;
    assert_error(&replay, StatusCode::UNAUTHORIZED, "unauthenticated");
}

// R8
#[tokio::test]
async fn protected_routes_require_a_live_session() {
    let server = server().await;
    let router = server.router();
    let owner = create_owner(&router).await;
    let protected = [
        (Method::GET, SESSION),
        (Method::GET, SESSIONS),
        (Method::POST, LOGOUT),
        (Method::DELETE, "/api/v1/auth/sessions/anything"),
    ];
    let prefixed = format!("x{}", owner.cookie);
    let garbage = format!("skillkeeper_session={}", "0".repeat(64));
    for (method, uri) in &protected {
        for cookie in ["", "skillkeeper_session=", &garbage, &prefixed] {
            let reply =
                unsafe_request(&router, method.clone(), uri, cookie, Some(&owner.csrf)).await;
            assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        }
    }
    let among_others = format!("theme=dark; {}; lang=de", owner.cookie);
    let reply = get(&router, SESSION, &among_others).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);

    sqlx::query("UPDATE sessions SET expires_at = 1")
        .execute(&server.pool)
        .await
        .expect("expire session");
    for (method, uri) in &protected {
        let reply = unsafe_request(
            &router,
            method.clone(),
            uri,
            &owner.cookie,
            Some(&owner.csrf),
        )
        .await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
    }
}

// R9
#[tokio::test]
async fn unsafe_requests_need_the_sessions_csrf_token() {
    let server = server().await;
    let router = server.router();
    let owner = create_owner(&router).await;
    let other = log_in(&router, "alice").await;
    let own_id: String = sqlx::query_scalar("SELECT id FROM sessions WHERE token_hash = ?")
        .bind(Sha256::digest(other.token.as_bytes()).to_vec())
        .fetch_one(&server.pool)
        .await
        .expect("session id");
    let revoke = format!("{SESSIONS}/{own_id}");
    for (method, uri) in [(Method::POST, LOGOUT), (Method::DELETE, revoke.as_str())] {
        for csrf in [None, Some(""), Some("wrong"), Some(other.csrf.as_str())] {
            let reply = unsafe_request(&router, method.clone(), uri, &owner.cookie, csrf).await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    assert_eq!(server.sessions().await, 2);
    assert_eq!(
        get(&router, SESSION, &owner.cookie).await.status,
        StatusCode::OK
    );
}

// R9
#[tokio::test]
async fn cross_origin_preflight_gets_no_cors_permission() {
    let server = server().await;
    let response = server
        .router()
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri(LOGIN)
                .header("origin", "https://evil.example")
                .header("access-control-request-method", "POST")
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("route response");
    assert!(!response.status().is_success());
    for name in response.headers().keys() {
        assert!(!name.as_str().starts_with("access-control-"), "{name}");
    }
}

// R10
#[tokio::test]
async fn setup_and_login_share_ten_attempts_per_window() {
    let server = server().await;
    let router = server.router();
    let owner = create_owner(&router).await;
    let wrong = random_password();
    for _ in 0..9 {
        let reply = post(&router, LOGIN, login_body("alice", &wrong)).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "invalid_credentials");
    }
    let limited = post(&router, LOGIN, login_body("alice", password())).await;
    assert_error(&limited, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(!limited.headers.contains_key(header::SET_COOKIE));
    let setup = post(&router, SETUP, setup_body(TOKEN, "bob", password())).await;
    assert_error(&setup, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    // Only setup and login are limited.
    assert_eq!(
        get(&router, SESSION, &owner.cookie).await.status,
        StatusCode::OK
    );
    assert_eq!(get(&router, SETUP, "").await.status, StatusCode::OK);
    log_in(&server.router(), "alice").await;
}

// R11
#[tokio::test]
async fn unknown_user_and_wrong_password_are_indistinguishable() {
    let server = server().await;
    create_owner(&server.router()).await;
    let router = server.router();
    let mut fastest = [Duration::MAX; 2];
    let wrong = random_password();
    for _ in 0..3 {
        for (index, username) in ["alice", "nobody"].into_iter().enumerate() {
            let started = Instant::now();
            let reply = post(&router, LOGIN, login_body(username, &wrong)).await;
            fastest[index] = fastest[index].min(started.elapsed());
            assert_error(&reply, StatusCode::UNAUTHORIZED, "invalid_credentials");
            assert!(!reply.headers.contains_key(header::SET_COOKIE));
        }
    }
    // Skipping Argon2 for an unknown user would be orders of magnitude faster.
    let [known, unknown] = fastest;
    assert!(unknown > known / 4, "unknown {unknown:?}, known {known:?}");
    assert_eq!(server.sessions().await, 1);
}

// R8, R12
#[tokio::test]
async fn users_see_and_revoke_only_their_own_sessions() {
    let server = server().await;
    let router = server.router();
    let first = create_owner(&router).await;
    server.insert_user("user-b", "bob").await;
    let bob = log_in(&router, "bob").await;
    let second = log_in(&router, "alice").await;
    assert_eq!(bob.user_id, "user-b");
    let whoami = get(
        &router,
        &format!("{SESSION}?userId={}", first.user_id),
        &bob.cookie,
    )
    .await;
    assert_eq!(text(&whoami.json, "userId"), "user-b");

    let list = get(&router, SESSIONS, &first.cookie).await;
    assert_eq!(list.status, StatusCode::OK);
    let entries = list.json.as_array().expect("session list");
    assert_eq!(entries.len(), 2);
    for entry in entries {
        let lifetime = entry["expiresAt"].as_i64().expect("expiresAt")
            - entry["createdAt"].as_i64().expect("createdAt");
        assert_eq!(lifetime, 604_800);
    }
    let current: Vec<_> = entries.iter().filter(|e| e["current"] == true).collect();
    assert_eq!(current.len(), 1);
    let first_id = text(current[0], "id").to_owned();
    let other = entries
        .iter()
        .find(|e| e["current"] == false)
        .expect("other");
    let second_id = text(other, "id").to_owned();

    let bob_list = get(&router, SESSIONS, &bob.cookie).await;
    assert_eq!(bob_list.json.as_array().map(Vec::len), Some(1));
    let bob_id = text(&bob_list.json[0], "id").to_owned();
    assert!(entries.iter().all(|e| text(e, "id") != bob_id));

    for id in [bob_id.as_str(), "does-not-exist"] {
        let uri = format!("{SESSIONS}/{id}");
        let reply = unsafe_request(
            &router,
            Method::DELETE,
            &uri,
            &first.cookie,
            Some(&first.csrf),
        )
        .await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    assert_eq!(
        get(&router, SESSION, &bob.cookie).await.status,
        StatusCode::OK
    );
    assert_eq!(server.sessions().await, 3);

    for (id, gone) in [(second_id, &second), (first_id, &first)] {
        let uri = format!("{SESSIONS}/{id}");
        let reply = unsafe_request(
            &router,
            Method::DELETE,
            &uri,
            &first.cookie,
            Some(&first.csrf),
        )
        .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
        let replay = get(&router, SESSION, &gone.cookie).await;
        assert_error(&replay, StatusCode::UNAUTHORIZED, "unauthenticated");
    }
    assert_eq!(server.sessions().await, 1);
}

// R12
#[tokio::test]
async fn expired_sessions_are_not_listed() {
    let server = server().await;
    let router = server.router();
    let old = create_owner(&router).await;
    let new = log_in(&router, "alice").await;
    sqlx::query("UPDATE sessions SET expires_at = 1 WHERE token_hash = ?")
        .bind(Sha256::digest(old.token.as_bytes()).to_vec())
        .execute(&server.pool)
        .await
        .expect("expire session");
    let list = get(&router, SESSIONS, &new.cookie).await;
    assert_eq!(list.json.as_array().map(Vec::len), Some(1));
    assert_eq!(list.json[0]["current"], true);
}

#[tokio::test]
async fn unknown_api_paths_are_not_found_and_never_cached() {
    let server = server().await;
    let router = server.router();
    // `send` asserts `Cache-Control: no-store` on every reply.
    for uri in ["/api/v1/", "/api/v1/unknown", "/api/v1/auth/sessions/"] {
        assert_eq!(get(&router, uri, "").await.status, StatusCode::NOT_FOUND);
    }
}
