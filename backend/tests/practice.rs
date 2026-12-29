//! Exercises, their competency links and revision snapshots (CH-41 requirements R1-R13), and
//! practice sessions (CH-40 requirements S1-S15).

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use skillkeeper::{AuthSettings, app, open_database};
use sqlx::SqlitePool;
use std::{fs, sync::LazyLock};
use tempfile::TempDir;
use tower::ServiceExt;

const TOKEN: &str = "setup-token-for-tests-only";
const EXERCISES: &str = "/api/v1/exercises";
const COMPETENCIES: &str = "/api/v1/competencies";
const SESSIONS: &str = "/api/v1/sessions";

/// Generated per run, so no password is hard-coded.
fn password() -> &'static str {
    static PASSWORD: LazyLock<String> =
        LazyLock::new(|| format!("{:016x}", getrandom::u64().expect("random")));
    &PASSWORD
}

struct Server {
    files: TempDir,
    pool: SqlitePool,
    router: Router,
}

#[derive(Clone)]
struct Login {
    cookie: String,
    csrf: String,
    user_id: String,
}

struct Reply {
    status: StatusCode,
    cache: String,
    cookie: String,
    json: Value,
}

async fn server() -> Server {
    let files = tempfile::tempdir().expect("temporary directory");
    fs::write(files.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    serve(files).await
}

/// Opens the data directory in `files`, which may hold data already.
async fn serve(files: TempDir) -> Server {
    let pool = open_database(&files.path().join("data"))
        .await
        .expect("database");
    let auth = AuthSettings {
        pool: pool.clone(),
        setup_token: Some(TOKEN.to_owned()),
        secure_cookies: true,
    };
    let router = app(files.path(), auth).expect("valid app");
    Server {
        files,
        pool,
        router,
    }
}

impl Server {
    async fn send(
        &self,
        method: Method,
        uri: &str,
        headers: &[(&str, &str)],
        body: Option<Value>,
    ) -> Reply {
        let mut request = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if body.is_some() {
            request = request.header("content-type", "application/json");
        }
        let body = body.map_or_else(Body::empty, |body| Body::from(body.to_string()));
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).expect("valid request"))
            .await
            .expect("route response");
        let status = response.status();
        let value = |name| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        };
        let cache = value(header::CACHE_CONTROL);
        let cookie = value(header::SET_COOKIE);
        let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
        Reply {
            status,
            cache,
            cookie,
            json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    fn login(reply: &Reply) -> Login {
        assert!(reply.status.is_success(), "{} {}", reply.status, reply.json);
        Login {
            cookie: reply
                .cookie
                .split(';')
                .next()
                .unwrap_or_default()
                .to_owned(),
            csrf: text(&reply.json, "csrfToken"),
            user_id: text(&reply.json, "userId"),
        }
    }

    async fn owner(&self) -> Login {
        let body = json!({"setupToken": TOKEN, "username": "alice", "password": password()});
        Self::login(
            &self
                .send(Method::POST, "/api/v1/auth/setup", &[], Some(body))
                .await,
        )
    }

    /// There is no API for a second account: copy the owner's hash and sign in.
    async fn second_user(&self) -> Login {
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, created_at) \
             SELECT 'user-b', 'bob', password_hash, 0 FROM users WHERE username = 'alice'",
        )
        .execute(&self.pool)
        .await
        .expect("insert user");
        let body = json!({"username": "bob", "password": password()});
        Self::login(
            &self
                .send(Method::POST, "/api/v1/auth/login", &[], Some(body))
                .await,
        )
    }

    async fn get(&self, user: &Login, uri: &str) -> Reply {
        self.send(Method::GET, uri, &[("cookie", &user.cookie)], None)
            .await
    }

    async fn write(&self, user: &Login, method: Method, uri: &str, body: Option<Value>) -> Reply {
        let headers = [
            ("cookie", user.cookie.as_str()),
            ("x-csrf-token", user.csrf.as_str()),
        ];
        self.send(method, uri, &headers, body).await
    }

    async fn post(&self, user: &Login, uri: &str, body: Value) -> Reply {
        self.write(user, Method::POST, uri, Some(body)).await
    }

    async fn put(&self, user: &Login, uri: &str, body: Value) -> Reply {
        self.write(user, Method::PUT, uri, Some(body)).await
    }

    async fn create(&self, user: &Login, uri: &str, body: Value) -> String {
        let reply = self.post(user, uri, body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{uri} {}", reply.json);
        text(&reply.json, "id")
    }

    async fn competency(&self, user: &Login, name: &str) -> String {
        let body = json!({"name": name, "type": "KNOWLEDGE"});
        self.create(user, COMPETENCIES, body).await
    }

    async fn exercise(&self, user: &Login, title: &str, competencies: &[&String]) -> String {
        let body = json!({
            "title": title,
            "mode": "PRACTICE",
            "durationMinutes": 25,
            "competencyIds": competencies,
        });
        self.create(user, EXERCISES, body).await
    }

    async fn list(&self, user: &Login, uri: &str) -> Vec<Value> {
        let reply = self.get(user, uri).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri} {}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json.as_array().expect("array").clone()
    }

    async fn titles(&self, user: &Login, uri: &str) -> Vec<String> {
        let list = self.list(user, uri).await;
        list.iter().map(|item| text(item, "title")).collect()
    }

    async fn item(&self, user: &Login, id: &str) -> Value {
        self.list(user, &format!("{EXERCISES}?status=ALL"))
            .await
            .into_iter()
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("exercise {id} missing"))
    }

    /// Every practice row, to prove that a refused request changed nothing.
    async fn rows(&self) -> Vec<String> {
        let mut tables = Vec::new();
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, title, \
             instructions, mode, duration_minutes, difficulty, materials, success_criteria, status, \
             revision, created_at, updated_at) AS r FROM exercises ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             exercise_id, competency_id) AS r FROM exercise_competencies \
             ORDER BY exercise_id, competency_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             exercise_id, revision, snapshot, created_at) AS r FROM exercise_revisions \
             ORDER BY exercise_id, revision)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("practice rows"),
            );
        }
        tables
    }

    /// `rows` plus every session row and event.
    async fn session_rows(&self) -> Vec<String> {
        let mut tables = self.rows().await;
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, \
             exercise_id, exercise_revision, mode, status, started_at, ended_at, \
             duration_minutes, outcome, reflection) AS r FROM learning_sessions ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             session_id, competency_id) AS r FROM learning_session_competencies \
             ORDER BY session_id, competency_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, \
             type, subject_id, created_at) AS r FROM outbox_events ORDER BY id)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("session rows"),
            );
        }
        tables
    }

    /// Owner, type and subject of every event, oldest first.
    async fn events(&self) -> Vec<(String, String, String)> {
        sqlx::query_as("SELECT owner_id, type, subject_id FROM outbox_events ORDER BY id")
            .fetch_all(&self.pool)
            .await
            .expect("events")
    }

    async fn start(&self, user: &Login, body: Value) -> String {
        self.create(user, SESSIONS, body).await
    }

    async fn complete(&self, user: &Login, id: &str, body: Value) -> Reply {
        self.post(user, &format!("{SESSIONS}/{id}/complete"), body)
            .await
    }

    async fn abandon(&self, user: &Login, id: &str) -> Reply {
        let uri = format!("{SESSIONS}/{id}/abandon");
        self.write(user, Method::POST, &uri, None).await
    }

    async fn session(&self, user: &Login, id: &str) -> Value {
        self.list(user, SESSIONS)
            .await
            .into_iter()
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("session {id} missing"))
    }

    /// Moves the stored start, as if time had passed.
    async fn shift_start(&self, id: &str, seconds: i64) {
        let changed =
            sqlx::query("UPDATE learning_sessions SET started_at = started_at + ? WHERE id = ?")
                .bind(seconds)
                .bind(id)
                .execute(&self.pool)
                .await
                .expect("shift start");
        assert_eq!(changed.rows_affected(), 1);
    }

    /// The stored snapshots of one exercise, oldest first.
    async fn revisions(&self, id: &str) -> Vec<(i64, Value)> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT revision, snapshot FROM exercise_revisions WHERE exercise_id = ? \
             ORDER BY revision",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .expect("revisions");
        rows.into_iter()
            .map(|(revision, snapshot)| {
                let snapshot = serde_json::from_str(&snapshot).expect("snapshot JSON");
                (revision, snapshot)
            })
            .collect()
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` missing in {value}"))
        .to_owned()
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str) {
    assert_eq!(reply.status, status, "{}", reply.json);
    assert_eq!(reply.json, json!({ "error": code }));
}

fn sorted(ids: &[&String]) -> Value {
    let mut ids = ids.to_vec();
    ids.sort();
    json!(ids)
}

/// The linked ids; the API promises no order.
fn links(item: &Value) -> Value {
    let mut ids: Vec<_> = item["competencyIds"]
        .as_array()
        .expect("competencyIds")
        .iter()
        .map(|id| id.as_str().expect("id").to_owned())
        .collect();
    ids.sort();
    json!(ids)
}

fn new_exercise() -> Value {
    json!({"title": "x", "mode": "LEARN", "durationMinutes": 10})
}

fn update(title: &str, status: &str, revision: i64, competencies: &[&String]) -> Value {
    json!({
        "title": title,
        "instructions": "edited steps",
        "mode": "REVIEW",
        "durationMinutes": 40,
        "difficulty": "HARD",
        "materials": "edited materials",
        "successCriteria": "edited criteria",
        "status": status,
        "revision": revision,
        "competencyIds": competencies,
    })
}

// R1, R2, R3
#[tokio::test]
async fn creates_exercises_with_defaults_and_with_every_field() {
    let server = server().await;
    let alice = server.owner().await;
    assert!(server.list(&alice, EXERCISES).await.is_empty());
    let first = server.competency(&alice, "Testing").await;
    let second = server.competency(&alice, "Ownership").await;

    let body = json!({"title": "  Defaults  ", "mode": "PRACTICE", "durationMinutes": 25});
    let id = server.create(&alice, EXERCISES, body).await;
    let item = server.item(&alice, &id).await;
    let created = item["createdAt"].as_i64().expect("createdAt");
    assert!(created > 0);
    assert_eq!(
        item,
        json!({
            "id": id,
            "title": "Defaults",
            "instructions": "",
            "mode": "PRACTICE",
            "durationMinutes": 25,
            "difficulty": "MEDIUM",
            "materials": "",
            "successCriteria": "",
            "status": "ACTIVE",
            "revision": 1,
            "createdAt": created,
            "updatedAt": created,
            "competencyIds": [],
        })
    );

    let body = json!({
        "title": "Complete",
        "instructions": "1. Read\n2. Type",
        "mode": "APPLY",
        "durationMinutes": 90,
        "difficulty": "HARD",
        "materials": "a laptop",
        "successCriteria": "all tests pass",
        "competencyIds": [first, second],
    });
    let id = server.create(&alice, EXERCISES, body.clone()).await;
    let item = server.item(&alice, &id).await;
    for field in [
        "title",
        "instructions",
        "mode",
        "durationMinutes",
        "difficulty",
        "materials",
        "successCriteria",
    ] {
        assert_eq!(item[field], body[field], "{field}");
    }
    assert_eq!(links(&item), sorted(&[&first, &second]));
}

// R1, R2, spec "Ordered by title"
#[tokio::test]
async fn accepts_every_mode_and_difficulty_and_orders_by_title() {
    let server = server().await;
    let alice = server.owner().await;
    let cases = [
        ("d", "LEARN", "EASY"),
        ("b", "PRACTICE", "MEDIUM"),
        ("a", "REVIEW", "HARD"),
        ("c", "APPLY", "EASY"),
    ];
    for (title, mode, difficulty) in cases {
        let body = json!({
            "title": title,
            "mode": mode,
            "durationMinutes": 5,
            "difficulty": difficulty,
        });
        let id = server.create(&alice, EXERCISES, body).await;
        let item = server.item(&alice, &id).await;
        assert_eq!(item["mode"], mode);
        assert_eq!(item["difficulty"], difficulty);
    }
    assert_eq!(server.titles(&alice, EXERCISES).await, ["a", "b", "c", "d"]);
}

// R3, R5
#[tokio::test]
async fn links_are_shared_between_exercises_and_replaced_as_a_set() {
    let server = server().await;
    let alice = server.owner().await;
    let shared = server.competency(&alice, "Shared").await;
    let paused = server.competency(&alice, "Paused").await;
    let archived = server.competency(&alice, "Archived").await;
    for (id, status) in [(&paused, "PAUSED"), (&archived, "ARCHIVED")] {
        let body = json!({
            "name": status,
            "description": "",
            "type": "MIXED",
            "status": status,
            "revision": 1,
        });
        let reply = server
            .put(&alice, &format!("{COMPETENCIES}/{id}"), body)
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }
    let one = server.exercise(&alice, "one", &[&shared, &paused]).await;
    let two = server.exercise(&alice, "two", &[&shared]).await;

    let uri = format!("{EXERCISES}/{one}");
    let sets: [&[&String]; 3] = [&[&paused, &archived], &[], &[&shared]];
    for (revision, set) in (1..).zip(sets) {
        let body = update("one", "ACTIVE", revision, set);
        let reply = server.put(&alice, &uri, body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        assert_eq!(links(&server.item(&alice, &one).await), sorted(set));
        let other = server.item(&alice, &two).await;
        assert_eq!(links(&other), sorted(&[&shared]));
        assert_eq!(other["revision"], 1);
    }
}

// R2, R4, R6
#[tokio::test]
async fn edits_archives_and_reactivates_without_delete() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let id = server.exercise(&alice, "Original", &[&competency]).await;
    let created = server.item(&alice, &id).await["createdAt"].clone();
    let uri = format!("{EXERCISES}/{id}");

    for (revision, status) in (1..).zip(["ACTIVE", "ARCHIVED", "ACTIVE"]) {
        let body = update("  Renamed ", status, revision, &[&competency]);
        let reply = server.put(&alice, &uri, body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        let item = server.item(&alice, &id).await;
        assert_eq!(
            item,
            json!({
                "id": id,
                "title": "Renamed",
                "instructions": "edited steps",
                "mode": "REVIEW",
                "durationMinutes": 40,
                "difficulty": "HARD",
                "materials": "edited materials",
                "successCriteria": "edited criteria",
                "status": status,
                "revision": revision + 1,
                "createdAt": created,
                "updatedAt": item["updatedAt"],
                "competencyIds": [competency],
            })
        );
        assert!(item["updatedAt"].as_i64() >= created.as_i64());
    }

    let before = server.rows().await;
    let reply = server.write(&alice, Method::DELETE, &uri, None).await;
    assert!(
        matches!(
            reply.status,
            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
        ),
        "{}",
        reply.status
    );
    assert_eq!(server.rows().await, before);
}

// R8
#[tokio::test]
async fn lists_only_active_exercises_unless_asked() {
    let server = server().await;
    let alice = server.owner().await;
    server.exercise(&alice, "active", &[]).await;
    let archived = server.exercise(&alice, "archived", &[]).await;
    let uri = format!("{EXERCISES}/{archived}");
    let body = update("archived", "ARCHIVED", 1, &[]);
    let reply = server.put(&alice, &uri, body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);

    assert_eq!(server.titles(&alice, EXERCISES).await, ["active"]);
    let cases: [(&str, &[&str]); 3] = [
        ("ACTIVE", &["active"]),
        ("ARCHIVED", &["archived"]),
        ("ALL", &["active", "archived"]),
    ];
    for (status, want) in cases {
        let uri = format!("{EXERCISES}?status={status}");
        assert_eq!(server.titles(&alice, &uri).await, want, "{status}");
    }
    for query in [
        "status=",
        "status=PAUSED",
        "status=archived",
        "mode=LEARN",
        "status=ALL&limit=1",
    ] {
        let reply = server.get(&alice, &format!("{EXERCISES}?{query}")).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
}

// R7
#[tokio::test]
async fn every_revision_is_kept_as_an_unchanged_snapshot() {
    let server = server().await;
    let alice = server.owner().await;
    let first = server.competency(&alice, "First").await;
    let second = server.competency(&alice, "Second").await;
    let body = json!({
        "title": "Original",
        "instructions": "original steps",
        "mode": "LEARN",
        "durationMinutes": 15,
        "difficulty": "EASY",
        "materials": "original materials",
        "successCriteria": "original criteria",
        "competencyIds": [first, second],
    });
    let id = server.create(&alice, EXERCISES, body.clone()).await;
    let mut original = body;
    original["status"] = json!("ACTIVE");
    original["competencyIds"] = sorted(&[&first, &second]);
    let mut want = vec![(1, original)];
    assert_eq!(server.revisions(&id).await, want);

    let uri = format!("{EXERCISES}/{id}");
    let edits: [(&str, &str, &[&String]); 2] = [
        ("Second title", "ACTIVE", &[&second]),
        ("Third title", "ARCHIVED", &[]),
    ];
    for (revision, (title, status, set)) in (1..).zip(edits) {
        let body = update(title, status, revision, set);
        let reply = server.put(&alice, &uri, body.clone()).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        let mut snapshot = body;
        snapshot.as_object_mut().expect("object").remove("revision");
        want.push((revision + 1, snapshot));
        assert_eq!(server.revisions(&id).await, want);
    }
}

// R5, R6
#[tokio::test]
async fn a_stale_revision_conflicts_and_writes_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let id = server.exercise(&alice, "Original", &[&competency]).await;
    let uri = format!("{EXERCISES}/{id}");
    let body = update("Current", "ACTIVE", 1, &[&competency]);
    let reply = server.put(&alice, &uri, body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);

    let before = server.rows().await;
    for revision in [0, 1, 99] {
        let body = update("Stale", "ARCHIVED", revision, &[]);
        let reply = server.put(&alice, &uri, body).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
    }
    assert_eq!(server.rows().await, before);

    // Of two simultaneous edits of the same revision exactly one wins.
    let (left, right) = tokio::join!(
        server.put(&alice, &uri, update("Left", "ACTIVE", 2, &[])),
        server.put(&alice, &uri, update("Right", "ACTIVE", 2, &[])),
    );
    let mut statuses = [left.status, right.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::NO_CONTENT, StatusCode::CONFLICT]);
    assert_eq!(server.item(&alice, &id).await["revision"], 3);
    assert_eq!(server.revisions(&id).await.len(), 3);
}

// R9
#[tokio::test]
async fn duration_is_a_whole_number_of_minutes_within_a_day() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.exercise(&alice, "Original", &[]).await;
    let uri = format!("{EXERCISES}/{id}");
    let before = server.rows().await;

    // 4294967321 is 25 when cut to 32 bits.
    for (duration, status) in [
        (json!(0), StatusCode::BAD_REQUEST),
        (json!(-1), StatusCode::BAD_REQUEST),
        (json!(1441), StatusCode::BAD_REQUEST),
        (json!(4_294_967_321_i64), StatusCode::BAD_REQUEST),
        (json!(1.5), StatusCode::UNPROCESSABLE_ENTITY),
        (json!("30"), StatusCode::UNPROCESSABLE_ENTITY),
        (json!(null), StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let mut create = new_exercise();
        create["durationMinutes"] = duration.clone();
        let mut edit = update("x", "ACTIVE", 1, &[]);
        edit["durationMinutes"] = duration.clone();
        for reply in [
            server.post(&alice, EXERCISES, create).await,
            server.put(&alice, &uri, edit).await,
        ] {
            assert_eq!(reply.status, status, "{duration} {}", reply.json);
            if status == StatusCode::BAD_REQUEST {
                assert_eq!(reply.json, json!({"error": "invalid_input"}));
            }
        }
    }
    assert_eq!(server.rows().await, before);

    for duration in [1, 1440] {
        let mut body = new_exercise();
        body["durationMinutes"] = json!(duration);
        let id = server.create(&alice, EXERCISES, body).await;
        assert_eq!(server.item(&alice, &id).await["durationMinutes"], duration);
    }
}

// R10
#[tokio::test]
async fn text_limits_and_distinct_competencies_are_enforced() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let id = server.exercise(&alice, "Original", &[]).await;
    let uri = format!("{EXERCISES}/{id}");
    let before = server.rows().await;

    let long_text = json!("t".repeat(2001));
    for (field, value) in [
        ("title", json!("")),
        ("title", json!("   ")),
        ("title", json!("n".repeat(121))),
        ("title", json!("a\nb")),
        ("title", json!("a\u{7}b")),
        ("instructions", long_text.clone()),
        ("materials", long_text.clone()),
        ("successCriteria", long_text),
        ("competencyIds", json!([competency, competency])),
    ] {
        let mut create = new_exercise();
        create[field] = value.clone();
        let reply = server.post(&alice, EXERCISES, create).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
        let mut edit = update("x", "ACTIVE", 1, &[]);
        edit[field] = value;
        let reply = server.put(&alice, &uri, edit).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    assert_eq!(server.rows().await, before);

    // Limits count characters, not bytes.
    let title = "é".repeat(120);
    let emoji = "🦀".repeat(2000);
    let mut body = new_exercise();
    body["title"] = json!(format!("  {title}  "));
    for field in ["instructions", "materials", "successCriteria"] {
        body[field] = json!(emoji);
    }
    let id = server.create(&alice, EXERCISES, body).await;
    let item = server.item(&alice, &id).await;
    assert_eq!(item["title"], title);
    for field in ["instructions", "materials", "successCriteria"] {
        assert_eq!(item[field], emoji, "{field}");
    }
}

// R11
#[tokio::test]
async fn missing_fields_and_unknown_values_write_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.exercise(&alice, "Original", &[]).await;
    let uri = format!("{EXERCISES}/{id}");
    let before = server.rows().await;

    let edit = update("x", "ACTIVE", 1, &[]);
    for (is_edit, full, enums) in [
        (false, new_exercise(), vec!["mode", "difficulty"]),
        (true, edit, vec!["mode", "difficulty", "status"]),
    ] {
        let mut bodies = Vec::new();
        for missing in full.as_object().expect("object").keys() {
            let mut body = full.clone();
            body.as_object_mut().expect("object").remove(missing);
            bodies.push(body);
        }
        for field in enums {
            for value in ["NOPE", "PAUSED", ""] {
                let mut body = full.clone();
                body[field] = json!(value);
                bodies.push(body);
            }
        }
        for body in bodies {
            let reply = if is_edit {
                server.put(&alice, &uri, body.clone()).await
            } else {
                server.post(&alice, EXERCISES, body.clone()).await
            };
            assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        }
    }
    assert_eq!(server.rows().await, before);
}

// R5, R12
#[tokio::test]
async fn another_users_ids_behave_like_unknown_ids() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_competency = server.competency(&alice, "a-competency").await;
    let b_competency = server.competency(&bob, "b-competency").await;
    let a_exercise = server
        .exercise(&alice, "a-exercise", &[&a_competency])
        .await;
    let b_exercise = server.exercise(&bob, "b-exercise", &[&b_competency]).await;
    for (user, own) in [(&alice, "a-exercise"), (&bob, "b-exercise")] {
        for query in ["", "?status=ALL"] {
            let uri = format!("{EXERCISES}{query}");
            assert_eq!(server.titles(user, &uri).await, [own]);
        }
    }

    let before = server.rows().await;
    let unknown = "0123456789abcdef".to_owned();
    for exercise in [&a_exercise, &unknown] {
        // A matching and a stale revision must look the same: never 409.
        for revision in [1, 7] {
            let uri = format!("{EXERCISES}/{exercise}");
            let body = update("stolen", "ARCHIVED", revision, &[&b_competency]);
            let reply = server.put(&bob, &uri, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
    }
    // Also when a valid id comes first: nothing of the request may remain.
    let uri = format!("{EXERCISES}/{b_exercise}");
    for foreign in [&a_competency, &unknown] {
        let sets: [&[&String]; 2] = [&[foreign], &[&b_competency, foreign]];
        for set in sets {
            let mut body = new_exercise();
            body["competencyIds"] = json!(set);
            let reply = server.post(&bob, EXERCISES, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
            let body = update("changed", "ACTIVE", 1, set);
            let reply = server.put(&bob, &uri, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
    }
    assert_eq!(server.rows().await, before);

    // The database itself refuses a link between two users' items.
    for owner in [&alice.user_id, &bob.user_id] {
        let result = sqlx::query(
            "INSERT INTO exercise_competencies (owner_id, exercise_id, competency_id) \
             VALUES (?, ?, ?)",
        )
        .bind(owner)
        .bind(&a_exercise)
        .bind(&b_competency)
        .execute(&server.pool)
        .await;
        assert!(result.is_err(), "cross-user link accepted");
    }
}

// R13
#[tokio::test]
async fn requests_need_a_session_and_writes_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.exercise(&alice, "Original", &[]).await;
    let before = server.rows().await;

    for (method, uri, body) in [
        (Method::POST, EXERCISES.to_owned(), new_exercise()),
        (
            Method::PUT,
            format!("{EXERCISES}/{id}"),
            update("x", "ARCHIVED", 1, &[]),
        ),
    ] {
        let reply = server
            .send(method.clone(), &uri, &[], Some(body.clone()))
            .await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        for headers in [
            vec![("cookie", alice.cookie.as_str())],
            vec![("cookie", alice.cookie.as_str()), ("x-csrf-token", "wrong")],
        ] {
            let reply = server
                .send(method.clone(), &uri, &headers, Some(body.clone()))
                .await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    let reply = server.send(Method::GET, EXERCISES, &[], None).await;
    assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
    assert_eq!(server.rows().await, before);
}

fn done(id: &str, owner: &Login) -> (String, String, String) {
    (
        owner.user_id.clone(),
        "LearningSessionCompleted".to_owned(),
        id.to_owned(),
    )
}

// S1, S2, S13
#[tokio::test]
async fn starts_free_practice_with_defaults_and_with_mode_and_competencies() {
    let server = server().await;
    let alice = server.owner().await;
    assert!(server.list(&alice, SESSIONS).await.is_empty());
    let first = server.competency(&alice, "Testing").await;
    let second = server.competency(&alice, "Ownership").await;

    let id = server.start(&alice, json!({})).await;
    let mut item = server.session(&alice, &id).await;
    let started = item["startedAt"].as_i64().expect("startedAt");
    assert!(started > 0);
    let elapsed = item["elapsedSeconds"].take();
    assert!((0..60).contains(&elapsed.as_i64().expect("elapsedSeconds")));
    // CH-39 adds this field; tests/attachments.rs checks it.
    item.as_object_mut()
        .expect("object")
        .remove("evidenceCount");
    assert_eq!(
        item,
        json!({
            "id": id,
            "status": "STARTED",
            "mode": "PRACTICE",
            "startedAt": started,
            "endedAt": null,
            "elapsedSeconds": null,
            "durationMinutes": null,
            "outcome": null,
            "reflection": "",
            "competencyIds": [],
            "exerciseId": null,
            "title": null,
            "instructions": "",
            "materials": "",
            "successCriteria": "",
            "plannedMinutes": null,
            "difficulty": null,
        })
    );

    for mode in ["LEARN", "PRACTICE", "REVIEW", "APPLY"] {
        let running = server.list(&alice, SESSIONS).await;
        let running = running.iter().find(|item| item["status"] == "STARTED");
        let reply = server
            .abandon(&alice, &text(running.expect("running"), "id"))
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        let body = json!({"mode": mode, "competencyIds": [first, second]});
        let id = server.start(&alice, body).await;
        let item = server.session(&alice, &id).await;
        assert_eq!(item["mode"], mode);
        assert_eq!(links(&item), sorted(&[&first, &second]));
    }
}

// S1, S4, S13
#[tokio::test]
async fn a_session_keeps_the_exercise_as_it_was_at_the_start() {
    let server = server().await;
    let alice = server.owner().await;
    let first = server.competency(&alice, "Testing").await;
    let second = server.competency(&alice, "Ownership").await;
    let body = json!({
        "title": "Kata",
        "instructions": "1. Read",
        "mode": "APPLY",
        "durationMinutes": 90,
        "difficulty": "HARD",
        "materials": "a laptop",
        "successCriteria": "all green",
        "competencyIds": [first],
    });
    let exercise = server.create(&alice, EXERCISES, body).await;
    let id = server.start(&alice, json!({"exerciseId": exercise})).await;
    let check = |item: &Value, stage: &str| {
        for (key, want) in [
            ("exerciseId", json!(exercise)),
            ("title", json!("Kata")),
            ("instructions", json!("1. Read")),
            ("mode", json!("APPLY")),
            ("plannedMinutes", json!(90)),
            ("difficulty", json!("HARD")),
            ("materials", json!("a laptop")),
            ("successCriteria", json!("all green")),
            ("competencyIds", json!([first])),
        ] {
            assert_eq!(item[key], want, "{key} {stage}");
        }
    };
    check(&server.session(&alice, &id).await, "after the start");

    let uri = format!("{EXERCISES}/{exercise}");
    let edit = update("Edited", "ACTIVE", 1, &[&second]);
    let reply = server.put(&alice, &uri, edit).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    check(&server.session(&alice, &id).await, "after an edit");
    let reply = server
        .complete(&alice, &id, json!({"durationMinutes": 5}))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);

    // A new session takes the current revision.
    let next = server.start(&alice, json!({"exerciseId": exercise})).await;
    let edit = update("Archived", "ARCHIVED", 2, &[]);
    let reply = server.put(&alice, &uri, edit).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.session(&alice, &next).await;
    assert_eq!(item["title"], "Edited");
    assert_eq!(item["mode"], "REVIEW");
    assert_eq!(item["plannedMinutes"], 40);
    assert_eq!(links(&item), sorted(&[&second]));
    check(&server.session(&alice, &id).await, "after archiving");
}

// S2, S3
#[tokio::test]
async fn only_one_session_runs_per_user() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let exercise = server.exercise(&alice, "Kata", &[]).await;
    let bodies = [json!({}), json!({"exerciseId": exercise})];

    for (round, first) in bodies.iter().enumerate() {
        let id = server.start(&alice, first.clone()).await;
        let before = server.session_rows().await;
        for second in &bodies {
            let reply = server.post(&alice, SESSIONS, second.clone()).await;
            assert_error(&reply, StatusCode::CONFLICT, "conflict");
        }
        assert_eq!(server.session_rows().await, before);
        if round == 0 {
            // Another user is not affected.
            server.start(&bob, json!({})).await;
        }
        let reply = if round == 0 {
            server
                .complete(&alice, &id, json!({"durationMinutes": 5}))
                .await
        } else {
            server.abandon(&alice, &id).await
        };
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }
    server.start(&alice, json!({})).await;
    assert_eq!(server.list(&alice, SESSIONS).await.len(), 3);
}

// S3
#[tokio::test]
async fn two_starts_at_the_same_time_leave_one_session() {
    let server = server().await;
    let alice = server.owner().await;
    let (one, two) = tokio::join!(
        server.post(&alice, SESSIONS, json!({})),
        server.post(&alice, SESSIONS, json!({})),
    );
    let mut statuses = [one.status, two.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);
    assert_eq!(server.list(&alice, SESSIONS).await.len(), 1);
}

// S5, S6
#[tokio::test]
async fn a_refused_start_writes_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let exercise = server.exercise(&alice, "Kata", &[&competency]).await;
    let archived = server.exercise(&alice, "Old", &[]).await;
    let reply = server
        .put(
            &alice,
            &format!("{EXERCISES}/{archived}"),
            update("Old", "ARCHIVED", 1, &[]),
        )
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);

    let before = server.session_rows().await;
    for body in [
        json!({"exerciseId": archived}),
        json!({"exerciseId": "0123456789abcdef"}),
        json!({"competencyIds": ["0123456789abcdef"]}),
        json!({"competencyIds": [competency, "0123456789abcdef"]}),
    ] {
        let reply = server.post(&alice, SESSIONS, body).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    for body in [
        json!({"exerciseId": exercise, "mode": "PRACTICE"}),
        json!({"exerciseId": exercise, "competencyIds": [competency]}),
        json!({"competencyIds": [competency, competency]}),
    ] {
        let reply = server.post(&alice, SESSIONS, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    for mode in ["NOPE", "practice", ""] {
        let reply = server.post(&alice, SESSIONS, json!({"mode": mode})).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{mode}");
    }
    assert_eq!(server.session_rows().await, before);
}

// S7, S8, S9, S12
#[tokio::test]
async fn completing_stores_the_result_and_one_event() {
    let server = server().await;
    let alice = server.owner().await;
    let emoji = "🦀".repeat(2000);
    let cases = [
        (json!({"durationMinutes": 1}), json!(null), ""),
        (
            json!({"durationMinutes": 1440, "outcome": null, "reflection": ""}),
            json!(null),
            "",
        ),
        (
            json!({"durationMinutes": 30, "outcome": "STRUGGLED", "reflection": "Hard"}),
            json!("STRUGGLED"),
            "Hard",
        ),
        (
            json!({"durationMinutes": 30, "outcome": "MOSTLY_WORKED"}),
            json!("MOSTLY_WORKED"),
            "",
        ),
        // The limit counts characters, not bytes.
        (
            json!({"durationMinutes": 30, "outcome": "CONFIDENT", "reflection": emoji}),
            json!("CONFIDENT"),
            &emoji,
        ),
    ];
    let mut events = Vec::new();
    for (body, outcome, reflection) in cases {
        let id = server.start(&alice, json!({})).await;
        assert_eq!(server.events().await, events);
        let reply = server.complete(&alice, &id, body.clone()).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        let item = server.session(&alice, &id).await;
        assert_eq!(item["status"], "COMPLETED");
        assert_eq!(item["durationMinutes"], body["durationMinutes"]);
        assert_eq!(item["outcome"], outcome);
        assert_eq!(item["reflection"], reflection);
        assert!(item["endedAt"].as_i64() >= item["startedAt"].as_i64());
        events.push(done(&id, &alice));
        assert_eq!(server.events().await, events);
    }
}

// S7, S8
#[tokio::test]
async fn a_refused_completion_leaves_the_session_running() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.start(&alice, json!({})).await;
    let before = server.session_rows().await;

    for body in [
        json!({"durationMinutes": 0}),
        json!({"durationMinutes": -1}),
        json!({"durationMinutes": 1441}),
        json!({"durationMinutes": 5, "reflection": "x".repeat(2001)}),
    ] {
        let reply = server.complete(&alice, &id, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    for body in [
        json!({}),
        json!({"outcome": "CONFIDENT"}),
        json!({"durationMinutes": null}),
        json!({"durationMinutes": 1.5}),
        json!({"durationMinutes": "30"}),
        json!({"durationMinutes": 5, "outcome": "NOPE"}),
        json!({"durationMinutes": 5, "outcome": ""}),
    ] {
        let reply = server.complete(&alice, &id, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    assert_eq!(server.session_rows().await, before);
    assert_eq!(server.session(&alice, &id).await["status"], "STARTED");
}

// CH-37 R1
#[tokio::test]
async fn a_session_without_its_event_stays_running() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.start(&alice, json!({})).await;
    sqlx::query(
        "CREATE TRIGGER no_events BEFORE INSERT ON outbox_events \
         BEGIN SELECT RAISE(ABORT, 'no events'); END",
    )
    .execute(&server.pool)
    .await
    .expect("create trigger");
    let before = server.session_rows().await;
    let body = json!({"durationMinutes": 5});

    let reply = server.complete(&alice, &id, body.clone()).await;
    assert_eq!(
        reply.status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "{}",
        reply.json
    );
    assert_eq!(server.session_rows().await, before);

    // Only the event was in the way.
    sqlx::query("DROP TRIGGER no_events")
        .execute(&server.pool)
        .await
        .expect("drop trigger");
    let reply = server.complete(&alice, &id, body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    assert_eq!(server.events().await, [done(&id, &alice)]);
}

// S2, S10, S11, S12
#[tokio::test]
async fn an_ended_session_accepts_only_the_same_request_again() {
    let server = server().await;
    let alice = server.owner().await;

    for full in [
        json!({"durationMinutes": 30}),
        json!({"durationMinutes": 30, "outcome": "CONFIDENT", "reflection": "Good"}),
    ] {
        let id = server.start(&alice, json!({})).await;
        for _ in 0..2 {
            let reply = server.complete(&alice, &id, full.clone()).await;
            assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        }
        // Moved, so that a second write would show in `ended_at`.
        server.shift_start(&id, -600).await;
        sqlx::query("UPDATE learning_sessions SET ended_at = started_at + 60 WHERE id = ?")
            .bind(&id)
            .execute(&server.pool)
            .await
            .expect("move end");
        let before = server.session_rows().await;
        let reply = server.complete(&alice, &id, full.clone()).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        for (field, value) in [
            ("durationMinutes", json!(31)),
            ("outcome", json!("STRUGGLED")),
            ("reflection", json!("Other")),
        ] {
            let mut body = full.clone();
            body[field] = value;
            let reply = server.complete(&alice, &id, body).await;
            assert_error(&reply, StatusCode::CONFLICT, "conflict");
        }
        if full["outcome"].is_string() {
            let reply = server
                .complete(&alice, &id, json!({"durationMinutes": 30}))
                .await;
            assert_error(&reply, StatusCode::CONFLICT, "conflict");
        }
        let reply = server.abandon(&alice, &id).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
        assert_eq!(server.session_rows().await, before);
    }
    assert_eq!(server.events().await.len(), 2);

    let id = server.start(&alice, json!({})).await;
    let reply = server.abandon(&alice, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.session(&alice, &id).await;
    assert_eq!(item["status"], "ABANDONED");
    assert!(item["endedAt"].is_i64());
    assert!(item["durationMinutes"].is_null());
    let before = server.session_rows().await;
    let reply = server.abandon(&alice, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let reply = server
        .complete(&alice, &id, json!({"durationMinutes": 30}))
        .await;
    assert_error(&reply, StatusCode::CONFLICT, "conflict");
    assert_eq!(server.session_rows().await, before);
    assert_eq!(server.events().await.len(), 2);
}

// S10, S12
#[tokio::test]
async fn two_completions_at_the_same_time_write_one_event() {
    let server = server().await;
    let alice = server.owner().await;
    for (other, want) in [(30, StatusCode::NO_CONTENT), (31, StatusCode::CONFLICT)] {
        let id = server.start(&alice, json!({})).await;
        let (one, two) = tokio::join!(
            server.complete(&alice, &id, json!({"durationMinutes": 30})),
            server.complete(&alice, &id, json!({"durationMinutes": other})),
        );
        let mut statuses = [one.status, two.status];
        statuses.sort();
        assert_eq!(statuses, [StatusCode::NO_CONTENT, want]);
        let winner = if one.status == StatusCode::NO_CONTENT {
            30
        } else {
            other
        };
        let item = server.session(&alice, &id).await;
        assert_eq!(item["durationMinutes"], winner);
        let events = server.events().await;
        let own = events.iter().filter(|event| event.2 == id).count();
        assert_eq!(own, 1);
    }
    assert_eq!(server.list(&alice, SESSIONS).await.len(), 2);
}

// S13, S16
#[tokio::test]
async fn elapsed_time_follows_the_stored_start_and_is_never_negative() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.start(&alice, json!({})).await;
    server.shift_start(&id, -3600).await;
    let elapsed = |item: Value| item["elapsedSeconds"].as_i64().expect("elapsedSeconds");
    let running = elapsed(server.session(&alice, &id).await);
    assert!((3600..3660).contains(&running), "{running}");

    // The clock was set back after the start.
    server.shift_start(&id, 7200).await;
    assert_eq!(elapsed(server.session(&alice, &id).await), 0);
    let reply = server
        .complete(&alice, &id, json!({"durationMinutes": 30}))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.session(&alice, &id).await;
    assert_eq!(item["endedAt"], item["startedAt"]);
    assert_eq!(elapsed(item), 0);

    // An ended session counts to its end, not to now.
    server.shift_start(&id, -90).await;
    assert_eq!(elapsed(server.session(&alice, &id).await), 90);
}

// S13
#[tokio::test]
async fn sessions_survive_a_restart_and_are_listed_newest_first() {
    let server = server().await;
    let alice = server.owner().await;
    let exercise = server.exercise(&alice, "Kata", &[]).await;
    let mut ids = Vec::new();
    // Not in the order of insertion.
    for shift in [-200, -300, -100] {
        let id = server.start(&alice, json!({"exerciseId": exercise})).await;
        server.shift_start(&id, shift).await;
        let body = json!({"durationMinutes": 5, "outcome": "CONFIDENT", "reflection": "Good"});
        let reply = server.complete(&alice, &id, body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
        ids.push(id);
    }
    let running = server.start(&alice, json!({"exerciseId": exercise})).await;
    let order = [&running, &ids[2], &ids[0], &ids[1]];
    let before = server.list(&alice, SESSIONS).await;
    let started = server.session(&alice, &running).await["startedAt"].clone();

    server.pool.close().await;
    let server = serve(server.files).await;
    // The query string is ignored.
    for uri in [
        SESSIONS.to_owned(),
        format!("{SESSIONS}?status=ALL"),
        format!("{SESSIONS}?status=NOPE"),
    ] {
        let list = server.list(&alice, &uri).await;
        let listed: Vec<_> = list.iter().map(|item| text(item, "id")).collect();
        assert_eq!(listed.iter().collect::<Vec<_>>(), order, "{uri}");
        assert_eq!(list[1..], before[1..], "{uri}");
        assert_eq!(list[0]["status"], "STARTED");
        assert_eq!(list[0]["title"], "Kata");
        assert_eq!(list[0]["startedAt"], started);
    }
    let reply = server
        .complete(&alice, &running, json!({"durationMinutes": 5}))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    assert_eq!(server.events().await.len(), 4);
}

// S5, S14
#[tokio::test]
async fn another_users_sessions_behave_like_unknown_sessions() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_competency = server.competency(&alice, "a-competency").await;
    let b_competency = server.competency(&bob, "b-competency").await;
    let a_exercise = server
        .exercise(&alice, "a-exercise", &[&a_competency])
        .await;

    let body = json!({"durationMinutes": 5});
    let completed = server
        .start(&alice, json!({"exerciseId": a_exercise}))
        .await;
    let reply = server.complete(&alice, &completed, body.clone()).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let abandoned = server.start(&alice, json!({})).await;
    let reply = server.abandon(&alice, &abandoned).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let running = server.start(&alice, json!({})).await;

    assert!(server.list(&bob, SESSIONS).await.is_empty());
    let before = server.session_rows().await;
    for id in [&completed, &abandoned, &running, "0123456789abcdef"] {
        let reply = server.complete(&bob, id, body.clone()).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        let reply = server.abandon(&bob, id).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    // Also when a valid id comes first: nothing of the request may remain.
    for body in [
        json!({"exerciseId": a_exercise}),
        json!({"competencyIds": [a_competency]}),
        json!({"competencyIds": [b_competency, a_competency]}),
    ] {
        let reply = server.post(&bob, SESSIONS, body).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    assert_eq!(server.session_rows().await, before);

    // Each user lists only their own.
    let own = server.start(&bob, json!({})).await;
    let list = server.list(&bob, SESSIONS).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], json!(own));
    assert_eq!(server.list(&alice, SESSIONS).await.len(), 3);
}

// S15
#[tokio::test]
async fn session_requests_need_the_cookie_and_writes_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.start(&alice, json!({})).await;
    let before = server.session_rows().await;

    for (uri, body) in [
        (SESSIONS.to_owned(), Some(json!({}))),
        (
            format!("{SESSIONS}/{id}/complete"),
            Some(json!({"durationMinutes": 5})),
        ),
        (format!("{SESSIONS}/{id}/abandon"), None),
    ] {
        let reply = server.send(Method::POST, &uri, &[], body.clone()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        for headers in [
            vec![("cookie", alice.cookie.as_str())],
            vec![("cookie", alice.cookie.as_str()), ("x-csrf-token", "wrong")],
        ] {
            let reply = server
                .send(Method::POST, &uri, &headers, body.clone())
                .await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    let reply = server.send(Method::GET, SESSIONS, &[], None).await;
    assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
    assert_eq!(server.session_rows().await, before);
}
