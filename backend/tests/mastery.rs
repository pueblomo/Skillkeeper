//! Rubrics and confirmed self-assessments (CH-38 requirements 1-18).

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
const COMPETENCIES: &str = "/api/v1/competencies";
const SESSIONS: &str = "/api/v1/sessions";
/// Competency types with the dimensions they allow.
const TYPES: [(&str, &[&str]); 3] = [
    ("KNOWLEDGE", &["UNDERSTANDING"]),
    ("PRACTICAL", &["APPLICATION"]),
    ("MIXED", &["UNDERSTANDING", "APPLICATION"]),
];

/// Generated per run, so no password is hard-coded.
fn password() -> &'static str {
    static PASSWORD: LazyLock<String> =
        LazyLock::new(|| format!("{:016x}", getrandom::u64().expect("random")));
    &PASSWORD
}

struct Server {
    _files: TempDir,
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
        _files: files,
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

    async fn competency(&self, user: &Login, name: &str, kind: &str) -> String {
        let body = json!({"name": name, "type": kind});
        self.create(user, COMPETENCIES, body).await
    }

    async fn rubric(&self, user: &Login, id: &str) -> Value {
        self.read(user, &rubric_uri(id)).await
    }

    async fn mastery(&self, user: &Login, id: &str) -> Value {
        self.read(user, &assessments_uri(id)).await
    }

    async fn read(&self, user: &Login, uri: &str) -> Value {
        let reply = self.get(user, uri).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri} {}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json
    }

    async fn save_rubric(&self, user: &Login, id: &str, version: i64, criteria: Value) {
        let body = json!({"version": version, "criteria": criteria});
        let reply = self.put(user, &rubric_uri(id), body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }

    async fn assess(&self, user: &Login, id: &str, body: Value) -> String {
        self.create(user, &assessments_uri(id), body).await
    }

    /// Replaces name, type and status of a competency.
    async fn change(&self, user: &Login, id: &str, revision: i64, kind: &str, status: &str) {
        let body = json!({
            "name": "Renamed",
            "description": "changed",
            "type": kind,
            "status": status,
            "revision": revision,
        });
        let reply = self.put(user, &format!("{COMPETENCIES}/{id}"), body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }

    /// Every rubric and assessment row, to prove that a request changed nothing.
    async fn rows(&self) -> Vec<String> {
        let mut tables = Vec::new();
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(competency_id, \
             owner_id, version, updated_at) AS r FROM rubrics ORDER BY competency_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             competency_id, position, dimension, level, description) AS r FROM rubric_criteria \
             ORDER BY competency_id, position)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, \
             competency_id, revision, dimension, level, rubric_version, notes, evidence, \
             created_at) AS r FROM assessments ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             assessment_id, position, level, description, met) AS r FROM assessment_criteria \
             ORDER BY assessment_id, position)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("mastery rows"),
            );
        }
        tables
    }

    /// Owner and subject of every `AssessmentCompleted` event.
    async fn events(&self) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT owner_id, subject_id FROM outbox_events WHERE type = 'AssessmentCompleted' \
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .expect("events")
    }
}

fn rubric_uri(id: &str) -> String {
    format!("{COMPETENCIES}/{id}/rubric")
}

fn assessments_uri(id: &str) -> String {
    format!("{COMPETENCIES}/{id}/assessments")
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

fn criterion(dimension: &str, level: i64, description: &str) -> Value {
    json!({"dimension": dimension, "level": level, "description": description})
}

/// A confirmed assessment with the required fields only.
fn assessment(dimension: &str, level: i64, rubric_version: i64, revision: i64) -> Value {
    json!({
        "dimension": dimension,
        "level": level,
        "rubricVersion": rubric_version,
        "revision": revision,
        "confirmed": true,
    })
}

/// `body` with one field replaced.
fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

fn without(mut body: Value, key: &str) -> Value {
    body.as_object_mut().expect("object").remove(key);
    body
}

/// Two criteria for each dimension, mixed on purpose: positions 0 and 2 are Understanding.
fn mixed_criteria() -> Value {
    json!([
        criterion("UNDERSTANDING", 2, "Explain borrowing"),
        criterion("APPLICATION", 1, "Write a function"),
        criterion("UNDERSTANDING", 1, "Name the rules"),
        criterion("APPLICATION", 3, "Design a module"),
    ])
}

// Requirements 1, 2
#[tokio::test]
async fn a_rubric_starts_empty_and_each_save_replaces_it() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let other = server.competency(&alice, "Testing", "MIXED").await;
    assert_eq!(
        server.rubric(&alice, &id).await,
        json!({"version": 0, "criteria": []})
    );

    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    assert_eq!(
        server.rubric(&alice, &id).await,
        json!({"version": 1, "criteria": mixed_criteria()})
    );

    let next = json!([criterion("APPLICATION", 5, "  Teach it  ")]);
    server.save_rubric(&alice, &id, 1, next).await;
    assert_eq!(
        server.rubric(&alice, &id).await,
        json!({"version": 2, "criteria": [criterion("APPLICATION", 5, "Teach it")]})
    );

    server.save_rubric(&alice, &id, 2, json!([])).await;
    assert_eq!(
        server.rubric(&alice, &id).await,
        json!({"version": 3, "criteria": []})
    );
    assert_eq!(
        server.rubric(&alice, &other).await,
        json!({"version": 0, "criteria": []})
    );
}

// Requirement 4
#[tokio::test]
async fn a_stale_rubric_save_is_a_conflict_and_changes_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let uri = rubric_uri(&id);
    let body = |version: i64| json!({"version": version, "criteria": []});
    let reply = server.put(&alice, &uri, body(1)).await;
    assert_error(&reply, StatusCode::CONFLICT, "conflict");

    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    server.save_rubric(&alice, &id, 1, mixed_criteria()).await;
    let before = server.rows().await;
    for version in [-1, 0, 1, 3] {
        let reply = server.put(&alice, &uri, body(version)).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
    }
    assert_eq!(server.rows().await, before);
}

// Requirement 3
#[tokio::test]
async fn invalid_rubrics_are_refused() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let uri = rubric_uri(&id);
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    let before = server.rows().await;

    let good = criterion("UNDERSTANDING", 1, "Good");
    let long = "x".repeat(301);
    let mut refused = vec![json!(vec![good.clone(); 41])];
    for bad in [
        criterion("UNDERSTANDING", 0, "Level"),
        criterion("UNDERSTANDING", 6, "Level"),
        criterion("UNDERSTANDING", -1, "Level"),
        criterion("UNDERSTANDING", 1, ""),
        criterion("UNDERSTANDING", 1, "   "),
        criterion("UNDERSTANDING", 1, &long),
        criterion("UNDERSTANDING", 1, "two\nlines"),
        criterion("UNDERSTANDING", 1, "a\u{0}b"),
    ] {
        refused.push(json!([good, bad]));
    }
    for criteria in refused {
        let body = json!({"version": 1, "criteria": criteria});
        let reply = server.put(&alice, &uri, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    for body in [
        json!({"version": 1, "criteria": [criterion("RETENTION", 1, "Unknown")]}),
        json!({"version": 1, "criteria": [criterion("understanding", 1, "Case")]}),
        json!({"criteria": []}),
        json!({"version": 1}),
    ] {
        let reply = server.put(&alice, &uri, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    assert_eq!(server.rows().await, before);

    // The criteria are checked before the version and the id.
    let bad = json!({"version": 9, "criteria": [criterion("APPLICATION", 9, "Level")]});
    for uri in [uri, rubric_uri("missing")] {
        let reply = server.put(&alice, &uri, bad.clone()).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
}

// Requirement 3
#[tokio::test]
async fn the_largest_rubric_is_accepted() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let longest = "\u{1F980}".repeat(300);
    let criteria: Vec<_> = (0..40)
        .map(|index| criterion("APPLICATION", index % 5 + 1, &longest))
        .collect();
    server.save_rubric(&alice, &id, 0, json!(criteria)).await;
    assert_eq!(
        server.rubric(&alice, &id).await,
        json!({"version": 1, "criteria": criteria})
    );
}

// Requirements 7, 8
#[tokio::test]
async fn unassessed_is_null_and_differs_from_level_zero() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    assert_eq!(
        server.mastery(&alice, &id).await,
        json!({
            "revision": 0,
            "understandingLevel": null,
            "applicationLevel": null,
            "assessments": [],
        })
    );

    let body = assessment("UNDERSTANDING", 0, 0, 0);
    let first = server.assess(&alice, &id, body).await;
    let mastery = server.mastery(&alice, &id).await;
    let created = mastery["assessments"][0]["createdAt"]
        .as_i64()
        .expect("createdAt");
    assert!(created > 0);
    assert_eq!(
        mastery,
        json!({
            "revision": 1,
            "understandingLevel": 0,
            "applicationLevel": null,
            "assessments": [{
                "id": first,
                "revision": 1,
                "dimension": "UNDERSTANDING",
                "level": 0,
                "rubricVersion": 0,
                "notes": "",
                "evidence": "",
                "createdAt": created,
                "criteria": [],
            }],
        })
    );
}

// Requirement 5
#[tokio::test]
async fn the_type_decides_which_dimension_can_be_assessed() {
    let server = server().await;
    let alice = server.owner().await;
    for (kind, allowed) in TYPES {
        for dimension in ["UNDERSTANDING", "APPLICATION"] {
            let id = server.competency(&alice, "Any", kind).await;
            let body = assessment(dimension, 3, 0, 0);
            let reply = server.post(&alice, &assessments_uri(&id), body).await;
            let stored = if allowed.contains(&dimension) {
                assert_eq!(reply.status, StatusCode::CREATED, "{kind} {dimension}");
                1
            } else {
                assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
                0
            };
            assert_eq!(server.mastery(&alice, &id).await["revision"], stored);
        }
    }
}

// Requirements 6, 9, 10
#[tokio::test]
async fn invalid_or_unconfirmed_assessments_store_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let uri = assessments_uri(&id);
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    let before = server.rows().await;

    let good = assessment("UNDERSTANDING", 2, 1, 0);
    let long = "x".repeat(2001);
    for (key, value) in [
        ("level", json!(-1)),
        ("level", json!(6)),
        ("confirmed", json!(false)),
        ("notes", json!(long)),
        ("evidence", json!(long)),
        // Unknown, negative, repeated, and two of the other dimension.
        ("metCriteria", json!([4])),
        ("metCriteria", json!([-1])),
        ("metCriteria", json!([0, 0])),
        ("metCriteria", json!([1])),
        ("metCriteria", json!([0, 3])),
    ] {
        let body = with(good.clone(), key, value);
        let reply = server.post(&alice, &uri, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    for body in [
        with(good.clone(), "level", json!(2.5)),
        with(good.clone(), "dimension", json!("RETENTION")),
        without(good.clone(), "confirmed"),
        without(good.clone(), "level"),
        without(good.clone(), "dimension"),
        without(good.clone(), "rubricVersion"),
        without(good.clone(), "revision"),
    ] {
        let reply = server.post(&alice, &uri, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    assert_eq!(server.rows().await, before);
    assert!(server.events().await.is_empty());

    // Level, then id, then versions, then the criteria: the first failure wins.
    let unconfirmed = with(good.clone(), "confirmed", json!(false));
    let reply = server
        .post(&alice, &assessments_uri("missing"), unconfirmed)
        .await;
    assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    let stale = with(
        assessment("UNDERSTANDING", 2, 0, 0),
        "metCriteria",
        json!([9]),
    );
    let reply = server.post(&alice, &uri, stale).await;
    assert_error(&reply, StatusCode::CONFLICT, "conflict");
}

// Requirements 6, 10
#[tokio::test]
async fn the_longest_texts_and_both_level_bounds_are_accepted() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "PRACTICAL").await;
    let notes = "\u{1F980}".repeat(2000);
    let evidence = format!("  line one\nline two{}", " ".repeat(1981));
    assert_eq!(evidence.chars().count(), 2000);
    let mut body = assessment("APPLICATION", 5, 0, 0);
    body["notes"] = json!(notes);
    body["evidence"] = json!(evidence);
    server.assess(&alice, &id, body).await;
    let mastery = server.mastery(&alice, &id).await;
    assert_eq!(mastery["applicationLevel"], 5);
    assert_eq!(mastery["assessments"][0]["notes"], json!(notes));
    assert_eq!(mastery["assessments"][0]["evidence"], json!(evidence));

    server
        .assess(&alice, &id, assessment("APPLICATION", 0, 0, 1))
        .await;
    assert_eq!(server.mastery(&alice, &id).await["applicationLevel"], 0);
}

// Requirements 8, 13, 18
#[tokio::test]
async fn the_latest_assessment_counts_upwards_and_downwards() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let mut ids = Vec::new();
    // (dimension, level, then both current levels)
    for (revision, (dimension, level, understanding, application)) in [
        ("UNDERSTANDING", 2, json!(2), json!(null)),
        ("UNDERSTANDING", 4, json!(4), json!(null)),
        ("APPLICATION", 3, json!(4), json!(3)),
        ("UNDERSTANDING", 1, json!(1), json!(3)),
    ]
    .into_iter()
    .enumerate()
    {
        let revision = i64::try_from(revision).expect("revision");
        let body = assessment(dimension, level, 0, revision);
        ids.insert(0, server.assess(&alice, &id, body).await);
        // All within the same second, so only the revision can order them.
        sqlx::query("UPDATE assessments SET created_at = 1800000000")
            .execute(&server.pool)
            .await
            .expect("same second");
        let mastery = server.mastery(&alice, &id).await;
        assert_eq!(mastery["revision"], revision + 1);
        assert_eq!(mastery["understandingLevel"], understanding);
        assert_eq!(mastery["applicationLevel"], application);
        let listed: Vec<_> = mastery["assessments"]
            .as_array()
            .expect("assessments")
            .iter()
            .map(|entry| text(entry, "id"))
            .collect();
        assert_eq!(listed, ids);
    }
    let levels: Vec<_> = server.mastery(&alice, &id).await["assessments"]
        .as_array()
        .expect("assessments")
        .iter()
        .map(|entry| entry["level"].clone())
        .collect();
    assert_eq!(levels, [1, 3, 4, 2]);

    let mut events = server.events().await;
    let mut expected: Vec<_> = ids
        .into_iter()
        .map(|subject| (alice.user_id.clone(), subject))
        .collect();
    events.sort();
    expected.sort();
    assert_eq!(events, expected);
}

// Requirements 11, 12
#[tokio::test]
async fn an_assessment_keeps_its_own_copy_of_the_criteria() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    let mut body = assessment("UNDERSTANDING", 2, 1, 0);
    body["metCriteria"] = json!([2]);
    body["notes"] = json!("Read twice");
    body["evidence"] = json!("https://example.com/notes");
    server.assess(&alice, &id, body).await;
    let mut body = assessment("APPLICATION", 3, 1, 1);
    body["metCriteria"] = json!([3, 1]);
    server.assess(&alice, &id, body).await;

    let before = server.mastery(&alice, &id).await;
    let entries = &before["assessments"];
    assert_eq!(
        entries[1]["criteria"],
        json!([
            {"level": 2, "description": "Explain borrowing", "met": false},
            {"level": 1, "description": "Name the rules", "met": true},
        ])
    );
    assert_eq!(entries[1]["rubricVersion"], 1);
    assert_eq!(entries[1]["notes"], "Read twice");
    assert_eq!(entries[1]["evidence"], "https://example.com/notes");
    assert_eq!(
        entries[0]["criteria"],
        json!([
            {"level": 1, "description": "Write a function", "met": true},
            {"level": 3, "description": "Design a module", "met": true},
        ])
    );

    let rewritten = json!([criterion("UNDERSTANDING", 5, "Something else")]);
    server.save_rubric(&alice, &id, 1, rewritten).await;
    assert_eq!(server.mastery(&alice, &id).await, before);
    server.save_rubric(&alice, &id, 2, json!([])).await;
    server.change(&alice, &id, 1, "KNOWLEDGE", "ACTIVE").await;
    assert_eq!(server.mastery(&alice, &id).await, before);
    server.change(&alice, &id, 2, "PRACTICAL", "ARCHIVED").await;
    assert_eq!(server.mastery(&alice, &id).await, before);
    assert_eq!(before["understandingLevel"], 2);
    assert_eq!(before["applicationLevel"], 3);
}

// Requirement 13
#[tokio::test]
async fn no_route_changes_or_deletes_an_assessment() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let entry = server
        .assess(&alice, &id, assessment("APPLICATION", 3, 0, 0))
        .await;
    let before = server.rows().await;
    let uri = assessments_uri(&id);
    for method in [Method::PUT, Method::PATCH, Method::DELETE] {
        let body = Some(assessment("APPLICATION", 1, 0, 1));
        let reply = server
            .write(&alice, method.clone(), &uri, body.clone())
            .await;
        assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
        let reply = server
            .write(&alice, method.clone(), &format!("{uri}/{entry}"), body)
            .await;
        assert!(reply.status.is_client_error(), "{method} {}", reply.status);
    }
    assert_eq!(server.rows().await, before);
}

// Requirement 14
#[tokio::test]
async fn stale_and_repeated_assessments_are_conflicts() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let uri = assessments_uri(&id);
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    let body = assessment("UNDERSTANDING", 2, 1, 0);
    server.assess(&alice, &id, body.clone()).await;

    let before = server.rows().await;
    for (rubric_version, revision) in [(1, 0), (1, 2), (1, -1), (0, 1), (2, 1)] {
        let stale = assessment("UNDERSTANDING", 2, rubric_version, revision);
        let reply = server.post(&alice, &uri, stale).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
    }
    // The very same request again.
    let reply = server.post(&alice, &uri, body).await;
    assert_error(&reply, StatusCode::CONFLICT, "conflict");
    assert_eq!(server.rows().await, before);
    assert_eq!(server.events().await.len(), 1);
}

// Requirements 14, 18
#[tokio::test]
async fn of_two_assessments_at_once_exactly_one_is_stored() {
    let server = server().await;
    let alice = server.owner().await;
    for round in 1..=20 {
        let id = server.competency(&alice, "Ownership", "MIXED").await;
        let uri = assessments_uri(&id);
        let (one, two) = tokio::join!(
            server.post(&alice, &uri, assessment("UNDERSTANDING", 1, 0, 0)),
            server.post(&alice, &uri, assessment("UNDERSTANDING", 2, 0, 0)),
        );
        let (stored, refused) = if one.status == StatusCode::CREATED {
            (one, two)
        } else {
            (two, one)
        };
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.json);
        assert_error(&refused, StatusCode::CONFLICT, "conflict");
        let mastery = server.mastery(&alice, &id).await;
        assert_eq!(mastery["revision"], 1);
        assert_eq!(mastery["assessments"].as_array().map(Vec::len), Some(1));
        assert_eq!(mastery["assessments"][0]["id"], stored.json["id"]);
        assert_eq!(server.events().await.len(), round);
    }
}

// Requirement 15
#[tokio::test]
async fn sessions_and_time_change_no_mastery() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    server
        .assess(&alice, &id, assessment("APPLICATION", 3, 1, 0))
        .await;
    let before = server.rows().await;
    let mastery = server.mastery(&alice, &id).await;

    let start = json!({"mode": "PRACTICE", "competencyIds": [id]});
    for outcome in ["STRUGGLED", "MOSTLY_WORKED", "CONFIDENT"] {
        let session = server.create(&alice, SESSIONS, start.clone()).await;
        let body = json!({"durationMinutes": 30, "outcome": outcome});
        let uri = format!("{SESSIONS}/{session}/complete");
        let reply = server.post(&alice, &uri, body).await;
        assert!(reply.status.is_success(), "{outcome} {}", reply.json);
        assert_eq!(server.rows().await, before, "{outcome}");
    }
    let session = server.create(&alice, SESSIONS, start).await;
    let uri = format!("{SESSIONS}/{session}/abandon");
    let reply = server.write(&alice, Method::POST, &uri, None).await;
    assert!(reply.status.is_success(), "{}", reply.json);
    assert_eq!(server.rows().await, before);
    assert_eq!(server.mastery(&alice, &id).await, mastery);

    // Ten years without practice.
    let changed = sqlx::query("UPDATE assessments SET created_at = created_at - 315360000")
        .execute(&server.pool)
        .await
        .expect("age the assessment");
    assert_eq!(changed.rows_affected(), 1);
    let later = server.mastery(&alice, &id).await;
    assert_eq!(later["applicationLevel"], 3);
    assert_eq!(later["understandingLevel"], Value::Null);
}

// Requirement 16
#[tokio::test]
async fn another_users_competency_looks_like_an_unknown_one() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    server.save_rubric(&alice, &id, 0, mixed_criteria()).await;
    server
        .assess(&alice, &id, assessment("UNDERSTANDING", 4, 1, 0))
        .await;
    let before = server.rows().await;

    for id in [id.as_str(), "missing"] {
        let (rubric, assessments) = (rubric_uri(id), assessments_uri(id));
        for uri in [&rubric, &assessments] {
            let reply = server.get(&bob, uri).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
        for version in [0, 1] {
            let body = json!({"version": version, "criteria": mixed_criteria()});
            let reply = server.put(&bob, &rubric, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
            let body = assessment("UNDERSTANDING", 1, version, version);
            let reply = server.post(&bob, &assessments, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
    }
    assert_eq!(server.rows().await, before);
    assert_eq!(server.events().await.len(), 1);

    // Bob's own competency shows only Bob's data.
    let own = server.competency(&bob, "Ownership", "MIXED").await;
    assert_eq!(server.rubric(&bob, &own).await["version"], 0);
    assert_eq!(server.mastery(&bob, &own).await["revision"], 0);
}

// Requirement 16: the database itself refuses rows that mix two owners.
#[tokio::test]
async fn the_database_refuses_rows_of_mixed_owners() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    for sql in [
        "INSERT INTO rubrics (competency_id, owner_id, version, updated_at) VALUES (?, ?, 1, 0)",
        "INSERT INTO assessments (competency_id, owner_id, id, revision, dimension, level, \
         rubric_version, notes, evidence, created_at) \
         VALUES (?, ?, 'mixed', 1, 'UNDERSTANDING', 1, 0, '', '', 0)",
    ] {
        let insert = |owner: String| sqlx::query(sql).bind(&id).bind(owner).execute(&server.pool);
        let error = insert(bob.user_id.clone()).await.expect_err("mixed owners");
        assert!(error.to_string().contains("FOREIGN KEY"), "{error}");
        insert(alice.user_id.clone()).await.expect("same owner");
    }
}

// Requirement 17
#[tokio::test]
async fn every_route_needs_a_session_and_writes_need_the_csrf_header() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.competency(&alice, "Ownership", "MIXED").await;
    let before = server.rows().await;
    let rubric = json!({"version": 0, "criteria": mixed_criteria()});
    let routes = [
        (Method::GET, rubric_uri(&id), None),
        (Method::GET, assessments_uri(&id), None),
        (Method::PUT, rubric_uri(&id), Some(rubric)),
        (
            Method::POST,
            assessments_uri(&id),
            Some(assessment("UNDERSTANDING", 1, 0, 0)),
        ),
    ];
    for (method, uri, body) in routes {
        let reply = server.send(method.clone(), &uri, &[], body.clone()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        if method == Method::GET {
            server.read(&alice, &uri).await;
            continue;
        }
        let cookie = ("cookie", alice.cookie.as_str());
        for headers in [vec![cookie], vec![cookie, ("x-csrf-token", "wrong")]] {
            let reply = server
                .send(method.clone(), &uri, &headers, body.clone())
                .await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    assert_eq!(server.rows().await, before);
}
