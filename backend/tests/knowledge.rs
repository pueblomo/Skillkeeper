//! Knowledge items: capture, triage, limits, ownership and files (CH-34 requirements R1-R14).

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
const KNOWLEDGE: &str = "/api/v1/knowledge";
const COMPETENCIES: &str = "/api/v1/competencies";
const STATUSES: [&str; 5] = ["INBOX", "SAVED", "IN_PROGRESS", "COMPLETED", "ARCHIVED"];
/// The default upload limit, as for session evidence.
const MAX_FILE: usize = 25 * 1024 * 1024;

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

struct Login {
    cookie: String,
    csrf: String,
}

struct Reply {
    status: StatusCode,
    cache: String,
    cookie: String,
    disposition: String,
    bytes: Vec<u8>,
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
        body: impl Into<Body>,
    ) -> Reply {
        let mut request = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(body.into()).expect("valid request"))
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
        let disposition = value(header::CONTENT_DISPOSITION);
        let bytes = to_bytes(response.into_body(), 1 << 22)
            .await
            .expect("body")
            .to_vec();
        Reply {
            status,
            cache,
            cookie,
            disposition,
            json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            bytes,
        }
    }

    async fn sign_in(&self, uri: &str, body: Value) -> Login {
        let headers = [("content-type", "application/json")];
        let reply = self
            .send(Method::POST, uri, &headers, body.to_string())
            .await;
        assert!(reply.status.is_success(), "{} {}", reply.status, reply.json);
        Login {
            cookie: reply
                .cookie
                .split(';')
                .next()
                .unwrap_or_default()
                .to_owned(),
            csrf: text(&reply.json, "csrfToken"),
        }
    }

    async fn owner(&self) -> Login {
        let body = json!({"setupToken": TOKEN, "username": "alice", "password": password()});
        self.sign_in("/api/v1/auth/setup", body).await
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
        self.sign_in("/api/v1/auth/login", body).await
    }

    async fn get(&self, user: &Login, uri: &str) -> Reply {
        let headers = [("cookie", user.cookie.as_str())];
        self.send(Method::GET, uri, &headers, Body::empty()).await
    }

    async fn write(&self, user: &Login, method: Method, uri: &str, body: impl Into<Body>) -> Reply {
        let headers = [
            ("cookie", user.cookie.as_str()),
            ("x-csrf-token", user.csrf.as_str()),
            ("content-type", "application/json"),
        ];
        self.send(method, uri, &headers, body).await
    }

    async fn post(&self, user: &Login, uri: &str, body: &Value) -> Reply {
        self.write(user, Method::POST, uri, body.to_string()).await
    }

    async fn put(&self, user: &Login, id: &str, body: &Value) -> Reply {
        let uri = format!("{KNOWLEDGE}/{id}");
        self.write(user, Method::PUT, &uri, body.to_string()).await
    }

    async fn create(&self, user: &Login, uri: &str, body: Value) -> String {
        let reply = self.post(user, uri, &body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{uri} {}", reply.json);
        let id = text(&reply.json, "id");
        assert_eq!(reply.json, json!({ "id": id }));
        id
    }

    async fn capture(&self, user: &Login, body: Value) -> String {
        self.create(user, KNOWLEDGE, body).await
    }

    async fn competency(&self, user: &Login, name: &str) -> String {
        let body = json!({"name": name, "type": "KNOWLEDGE"});
        self.create(user, COMPETENCIES, body).await
    }

    async fn list(&self, user: &Login) -> Vec<Value> {
        let reply = self.get(user, KNOWLEDGE).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json.as_array().expect("array").clone()
    }

    async fn item(&self, user: &Login, id: &str) -> Value {
        self.list(user)
            .await
            .into_iter()
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("item {id} missing"))
    }

    async fn files(&self, user: &Login, id: &str) -> Value {
        let reply = self.get(user, &format!("{KNOWLEDGE}/{id}/files")).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json
    }

    async fn upload(&self, user: &Login, id: &str, name: &str, bytes: Vec<u8>) -> Reply {
        let uri = format!("{KNOWLEDGE}/{id}/files/{name}");
        self.write(user, Method::POST, &uri, bytes).await
    }

    async fn remove(&self, user: &Login, id: &str, file: &str) -> Reply {
        let uri = format!("{KNOWLEDGE}/{id}/files/{file}");
        self.write(user, Method::DELETE, &uri, Body::empty()).await
    }

    fn stored(&self) -> Vec<String> {
        let directory = self.files.path().join("data").join("attachments");
        let mut names: Vec<_> = fs::read_dir(directory)
            .into_iter()
            .flatten()
            .map(|entry| {
                let name = entry.expect("directory entry").file_name();
                name.into_string().expect("UTF-8 file name")
            })
            .collect();
        names.sort();
        names
    }

    /// Every knowledge and attachment row, to prove that a refused request changed nothing.
    async fn rows(&self) -> Vec<String> {
        let mut tables = Vec::new();
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, kind, \
             title, source, body, status, revision, created_at, updated_at) AS r \
             FROM knowledge_items ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, item_id, \
             tag) AS r FROM knowledge_item_tags ORDER BY item_id, tag)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, item_id, \
             competency_id) AS r FROM knowledge_item_competencies \
             ORDER BY item_id, competency_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, item_id, \
             attachment_id) AS r FROM knowledge_item_files ORDER BY item_id, attachment_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, name) \
             AS r FROM attachments ORDER BY id)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("knowledge rows"),
            );
        }
        tables
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` missing in {value}"))
        .to_owned()
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str, context: &str) {
    assert_eq!(reply.status, status, "{context} {}", reply.json);
    assert_eq!(reply.json, json!({ "error": code }), "{context}");
}

/// A string array of the item, sorted; the API promises no order.
fn set(item: &Value, key: &str) -> Vec<String> {
    let mut values: Vec<_> = item[key]
        .as_array()
        .unwrap_or_else(|| panic!("`{key}` missing in {item}"))
        .iter()
        .map(|value| value.as_str().expect("string").to_owned())
        .collect();
    values.sort();
    values
}

fn sorted(values: &[&str]) -> Vec<String> {
    let mut values: Vec<_> = values.iter().map(|&value| value.to_owned()).collect();
    values.sort();
    values
}

/// A valid edit of a note.
fn edit(revision: i64) -> Value {
    json!({
        "title": "Edited",
        "source": "",
        "body": "Edited body",
        "status": "SAVED",
        "tags": [],
        "competencyIds": [],
        "revision": revision,
    })
}

/// `base` with one field replaced.
fn with(base: &Value, key: &str, value: Value) -> Value {
    let mut changed = base.clone();
    changed[key] = value;
    changed
}

fn note() -> Value {
    json!({"kind": "NOTE", "title": "A note", "body": "Text"})
}

// R1, R2
#[tokio::test]
async fn captures_every_kind_with_only_the_required_fields() {
    let server = server().await;
    let alice = server.owner().await;
    assert!(server.list(&alice).await.is_empty());

    for (request, title, source, body) in [
        (
            json!({"kind": "LINK", "source": "https://example.com/post"}),
            "https://example.com/post",
            "https://example.com/post",
            "",
        ),
        (
            json!({"kind": "BOOK", "title": "  Refactoring  "}),
            "Refactoring",
            "",
            "",
        ),
        (
            json!({"kind": "NOTE", "title": "Idea", "body": "Try it"}),
            "Idea",
            "",
            "Try it",
        ),
        (
            json!({"kind": "QUESTION", "title": "Why?", "body": "Why is it so?"}),
            "Why?",
            "",
            "Why is it so?",
        ),
    ] {
        let kind = text(&request, "kind");
        let id = server.capture(&alice, request).await;
        let item = server.item(&alice, &id).await;
        let created = item["createdAt"].as_i64().expect("createdAt");
        assert!(created > 0);
        assert_eq!(
            item,
            json!({
                "id": id,
                "kind": kind,
                "title": title,
                "source": source,
                "body": body,
                "status": "INBOX",
                "revision": 1,
                "createdAt": created,
                "updatedAt": created,
                "tags": [],
                "competencyIds": [],
                "fileCount": 0,
            })
        );
    }
}

// R3, R4
#[tokio::test]
async fn triage_replaces_every_field_and_both_sets() {
    let server = server().await;
    let alice = server.owner().await;
    let first = server.competency(&alice, "Testing").await;
    let second = server.competency(&alice, "Ownership").await;
    let id = server
        .capture(
            &alice,
            json!({
                "kind": "BOOK",
                "title": "Draft",
                "tags": ["old"],
                "competencyIds": [first],
            }),
        )
        .await;
    let item = server.item(&alice, &id).await;
    assert_eq!(item["status"], "INBOX");
    assert_eq!(set(&item, "tags"), sorted(&["old"]));
    assert_eq!(set(&item, "competencyIds"), sorted(&[&first]));

    let change = json!({
        "title": "  Read later  ",
        "source": "chapter 3, page 41",
        "body": "Worth it",
        "status": "IN_PROGRESS",
        "tags": ["  rust ", "testing"],
        "competencyIds": [first, second],
        "revision": 1,
    });
    let reply = server.put(&alice, &id, &change).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.item(&alice, &id).await;
    assert_eq!(item["kind"], "BOOK");
    assert_eq!(item["title"], "Read later");
    assert_eq!(item["source"], "chapter 3, page 41");
    assert_eq!(item["body"], "Worth it");
    assert_eq!(item["status"], "IN_PROGRESS");
    assert_eq!(item["revision"], 2);
    assert_eq!(set(&item, "tags"), sorted(&["rust", "testing"]));
    assert_eq!(set(&item, "competencyIds"), sorted(&[&first, &second]));

    // Any status can change to any other.
    let mut revision = 2;
    for from in STATUSES {
        for to in STATUSES {
            for status in [from, to] {
                let change = with(&edit(revision), "status", json!(status));
                let reply = server.put(&alice, &id, &change).await;
                assert_eq!(reply.status, StatusCode::NO_CONTENT, "{from} {to}");
                revision += 1;
            }
            assert_eq!(server.item(&alice, &id).await["status"], to);
        }
    }

    // Empty sets remove every tag and link.
    let item = server.item(&alice, &id).await;
    assert_eq!(item["tags"], json!([]));
    assert_eq!(item["competencyIds"], json!([]));
    assert_eq!(item["source"], "");

    // There is no delete.
    let uri = format!("{KNOWLEDGE}/{id}");
    let reply = server
        .write(&alice, Method::DELETE, &uri, Body::empty())
        .await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(server.list(&alice).await.len(), 1);
}

// R4
#[tokio::test]
async fn a_stale_revision_is_a_conflict_and_writes_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let id = server.capture(&alice, note()).await;
    let reply = server.put(&alice, &id, &edit(1)).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let before = server.rows().await;

    for revision in [1, 3] {
        let change = json!({
            "title": "Stale",
            "source": "",
            "body": "Stale",
            "status": "ARCHIVED",
            "tags": ["stale"],
            "competencyIds": [competency],
            "revision": revision,
        });
        let reply = server.put(&alice, &id, &change).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict", "stale");
    }
    assert_eq!(server.rows().await, before);

    let reply = server.put(&alice, "missing", &edit(1)).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "unknown id");
}

// R5
#[tokio::test]
async fn items_survive_a_restart_unchanged_and_are_listed_newest_first() {
    let server = server().await;
    let alice = server.owner().await;
    let body = "  # Title\r\n\n<script>alert(1)</script>\n\t\"quoted\" 'single' Ünicode 🦀\n";
    let request = json!({"kind": "NOTE", "title": "first", "body": body});
    let first = server.capture(&alice, request).await;
    let second = server
        .capture(&alice, with(&note(), "title", json!("second")))
        .await;
    let third = server
        .capture(&alice, with(&note(), "title", json!("third")))
        .await;
    // As if captured at different times; the clock only counts seconds.
    for (id, at) in [(&first, 1000), (&third, 3000), (&second, 2000)] {
        sqlx::query("UPDATE knowledge_items SET created_at = ? WHERE id = ?")
            .bind(at)
            .bind(id)
            .execute(&server.pool)
            .await
            .expect("shift creation");
    }
    let before = server.list(&alice).await;

    server.pool.close().await;
    let server = serve(server.files).await;
    let list = server.list(&alice).await;
    assert_eq!(list, before);
    let titles: Vec<_> = list.iter().map(|item| text(item, "title")).collect();
    assert_eq!(titles, ["third", "second", "first"]);
    assert_eq!(server.item(&alice, &first).await["body"], body);

    // An edit does not move an item, and a query is ignored.
    let change = with(&edit(1), "status", json!("ARCHIVED"));
    let reply = server.put(&alice, &first, &change).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let reply = server
        .get(&alice, &format!("{KNOWLEDGE}?status=INBOX&tag=x"))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.json);
    let ids: Vec<_> = reply
        .json
        .as_array()
        .expect("array")
        .iter()
        .map(|item| text(item, "id"))
        .collect();
    assert_eq!(ids, [third, second, first]);
}

// R7
#[tokio::test]
async fn link_urls_are_checked() {
    let server = server().await;
    let alice = server.owner().await;
    let longest = format!("https://example.com/{}", "a".repeat(1980));
    assert_eq!(longest.len(), 2000);

    for url in [
        "https://example.com",
        "HTTPS://example.com/a?b#c",
        "Http://example.com:0/",
        "http://example.com:65535/x",
        "http://[::1]:8080/",
        "http://127.0.0.1/a@b?c=d@e#f@g",
        longest.as_str(),
    ] {
        let id = server
            .capture(&alice, json!({"kind": "LINK", "source": url}))
            .await;
        let item = server.item(&alice, &id).await;
        assert_eq!(item["source"], url);
        // R6: an empty title becomes the first 120 characters of the URL.
        let title: String = url.chars().take(120).collect();
        assert_eq!(item["title"], title, "{url}");
    }

    let id = server.capture(&alice, note()).await;
    let link = server
        .capture(
            &alice,
            json!({"kind": "LINK", "title": "t", "source": "http://a.example"}),
        )
        .await;
    let before = server.rows().await;
    let too_long = format!("{longest}a");
    for url in [
        "",
        "example.com",
        "//example.com",
        "ftp://example.com",
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "file:///etc/passwd",
        "http:/example.com",
        "http://",
        "http:///path",
        "http://?q",
        "http://:80/",
        "http://user@example.com",
        "http://user:secret@example.com/",
        "http://exa mple.com",
        "http://example.com/a b",
        "http://example.com/\n",
        "http://example.com/\t",
        "http://example.com/\u{7f}",
        "http://example.com\\path",
        "http://example.com:70000/",
        "http://example.com:65536",
        "http://example.com:port/",
        too_long.as_str(),
    ] {
        let request = json!({"kind": "LINK", "title": "t", "source": url});
        let reply = server.post(&alice, KNOWLEDGE, &request).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", url);
        let change = with(&edit(1), "source", json!(url));
        let reply = server.put(&alice, &link, &change).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", url);
    }
    // A link needs its URL; a note and a question must not have a source.
    for request in [
        json!({"kind": "LINK", "title": "t"}),
        with(&note(), "source", json!("http://a.example")),
        json!({"kind": "QUESTION", "title": "t", "body": "b", "source": "x"}),
    ] {
        let reply = server.post(&alice, KNOWLEDGE, &request).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", "source");
    }
    let change = with(&edit(1), "source", json!("x"));
    let reply = server.put(&alice, &id, &change).await;
    assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", "note");
    assert_eq!(server.rows().await, before);
}

// R6, R7, R8, R9, R10
#[tokio::test]
async fn text_limits_are_enforced_on_capture_and_edit() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;

    // Everything at its limit. Lengths count characters, not bytes.
    let tags: Vec<_> = (0..20).map(|n| format!("{n:é>40}")).collect();
    let longest = json!({
        "kind": "BOOK",
        "title": "ü".repeat(120),
        "source": "ß".repeat(500),
        "body": "é".repeat(10_000),
        "tags": tags,
    });
    let id = server.capture(&alice, longest.clone()).await;
    let item = server.item(&alice, &id).await;
    for field in ["title", "source", "body"] {
        assert_eq!(item[field], longest[field], "{field}");
    }
    let mut expected = tags.clone();
    expected.sort();
    assert_eq!(set(&item, "tags"), expected);

    let note_id = server.capture(&alice, note()).await;
    let before = server.rows().await;

    let many: Vec<_> = (0..21).map(|n| format!("tag{n}")).collect();
    let common = [
        ("title", json!("")),
        ("title", json!("   ")),
        ("title", json!("ü".repeat(121))),
        ("title", json!("two\nlines")),
        ("title", json!("bell\u{7}here")),
        ("body", json!("é".repeat(10_001))),
        ("body", json!("")),
        ("body", json!("  \n\t ")),
        ("tags", json!(many)),
        ("tags", json!(["é".repeat(41)])),
        ("tags", json!([""])),
        ("tags", json!(["  "])),
        ("tags", json!(["a,b"])),
        ("tags", json!(["a\nb"])),
        ("tags", json!(["same", "same"])),
        ("tags", json!(["same", " same "])),
        ("competencyIds", json!([competency, competency])),
    ];
    for (key, value) in &common {
        let context = format!("{key} {value}");
        let request = with(&note(), key, value.clone());
        let reply = server.post(&alice, KNOWLEDGE, &request).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", &context);
        let change = with(&edit(1), key, value.clone());
        let reply = server.put(&alice, &note_id, &change).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", &context);
    }
    for request in [
        json!({"kind": "NOTE", "title": "t"}),
        json!({"kind": "QUESTION", "title": "t", "body": " "}),
        json!({"kind": "BOOK", "title": "t", "source": "ß".repeat(501)}),
        json!({"kind": "BOOK", "title": "t", "source": "two\nlines"}),
        json!({"kind": "BOOK"}),
    ] {
        let reply = server.post(&alice, KNOWLEDGE, &request).await;
        assert_error(
            &reply,
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "kind rule",
        );
    }
    assert_eq!(server.rows().await, before);
}

// R11
#[tokio::test]
async fn request_bodies_over_128_kib_are_refused() {
    let server = server().await;
    let alice = server.owner().await;
    let padded = |body: &Value, size: usize| {
        let body = body.to_string();
        let padding = " ".repeat(size - body.len());
        format!("{body}{padding}")
    };
    let fits = padded(&note(), 128 * 1024);
    let reply = server.write(&alice, Method::POST, KNOWLEDGE, fits).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.json);
    let id = text(&reply.json, "id");
    let before = server.rows().await;

    let large = padded(&note(), 128 * 1024 + 1);
    let reply = server.write(&alice, Method::POST, KNOWLEDGE, large).await;
    assert!(reply.status.is_client_error(), "{}", reply.status);
    let large = padded(&edit(1), 128 * 1024 + 1);
    let uri = format!("{KNOWLEDGE}/{id}");
    let reply = server.write(&alice, Method::PUT, &uri, large).await;
    assert!(reply.status.is_client_error(), "{}", reply.status);
    assert_eq!(server.rows().await, before);
}

// R1, R3: unknown values and missing fields
#[tokio::test]
async fn unknown_values_and_missing_fields_are_unprocessable() {
    let server = server().await;
    let alice = server.owner().await;
    let id = server.capture(&alice, note()).await;
    let before = server.rows().await;

    for request in [
        with(&note(), "kind", json!("VIDEO")),
        with(&note(), "kind", json!("note")),
        json!({"title": "t", "body": "b"}),
    ] {
        let reply = server.post(&alice, KNOWLEDGE, &request).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{request} {}",
            reply.json
        );
    }
    let mut changes = vec![with(&edit(1), "status", json!("DELETED"))];
    for field in [
        "title",
        "source",
        "body",
        "status",
        "tags",
        "competencyIds",
        "revision",
    ] {
        let mut change = edit(1);
        change.as_object_mut().expect("object").remove(field);
        changes.push(change);
    }
    for change in changes {
        let reply = server.put(&alice, &id, &change).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{change} {}",
            reply.json
        );
    }
    assert_eq!(server.rows().await, before);
}

// R3, R23: archiving keeps history
#[tokio::test]
async fn archived_items_and_competencies_keep_their_links() {
    let server = server().await;
    let alice = server.owner().await;
    let competency = server.competency(&alice, "Testing").await;
    let request = with(&note(), "competencyIds", json!([competency]));
    let id = server.capture(&alice, request).await;

    let archived = json!({
        "name": "Testing",
        "description": "",
        "type": "KNOWLEDGE",
        "status": "ARCHIVED",
        "revision": 1,
    });
    let uri = format!("{COMPETENCIES}/{competency}");
    let reply = server
        .write(&alice, Method::PUT, &uri, archived.to_string())
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.item(&alice, &id).await;
    assert_eq!(set(&item, "competencyIds"), sorted(&[&competency]));

    let change = with(
        &with(&edit(1), "status", json!("ARCHIVED")),
        "competencyIds",
        json!([competency]),
    );
    let reply = server.put(&alice, &id, &change).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.item(&alice, &id).await;
    assert_eq!(item["status"], "ARCHIVED");
    assert_eq!(set(&item, "competencyIds"), sorted(&[&competency]));
}

// R12
#[tokio::test]
async fn another_user_cannot_read_or_change_anything() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let hers = server.competency(&alice, "Testing").await;
    let item = server.capture(&alice, note()).await;
    let reply = server
        .upload(&alice, &item, "secret.txt", b"secret".to_vec())
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.json);
    let file = text(&reply.json, "id");
    let his = server.capture(&bob, note()).await;
    let rows = server.rows().await;
    let stored = server.stored();

    let titles = server.list(&bob).await;
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0]["id"], his);

    let missing = |reply: &Reply, context: &str| {
        assert_error(reply, StatusCode::NOT_FOUND, "not_found", context);
    };
    for id in [item.as_str(), "missing"] {
        missing(&server.put(&bob, id, &edit(1)).await, "edit");
        let uri = format!("{KNOWLEDGE}/{id}/files");
        missing(&server.get(&bob, &uri).await, "file list");
        let reply = server.upload(&bob, id, "x.txt", b"x".to_vec()).await;
        missing(&reply, "upload");
        missing(&server.remove(&bob, id, &file).await, "remove");
    }
    // His own item with her file.
    missing(&server.remove(&bob, &his, &file).await, "foreign file");
    let uri = format!("/api/v1/attachments/{file}");
    assert_eq!(server.get(&bob, &uri).await.status, StatusCode::NOT_FOUND);
    // Her competency in his item, and an unknown one.
    for competency in [hers.as_str(), "missing"] {
        let request = with(&note(), "competencyIds", json!([competency]));
        let reply = server.post(&bob, KNOWLEDGE, &request).await;
        missing(&reply, "create with a foreign competency");
        let change = with(&edit(1), "competencyIds", json!([competency]));
        missing(&server.put(&bob, &his, &change).await, "link");
    }
    assert_eq!(server.rows().await, rows);
    assert_eq!(server.stored(), stored);
}

// R13
#[tokio::test]
async fn writes_need_a_session_and_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let item = server.capture(&alice, note()).await;
    let reply = server
        .upload(&alice, &item, "a.txt", b"text".to_vec())
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.json);
    let file = text(&reply.json, "id");
    let rows = server.rows().await;
    let stored = server.stored();

    let one = format!("{KNOWLEDGE}/{item}");
    let files = format!("{one}/files");
    for uri in [KNOWLEDGE, files.as_str()] {
        let reply = server.send(Method::GET, uri, &[], Body::empty()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated", uri);
    }
    for (method, uri, body) in [
        (Method::POST, KNOWLEDGE.to_owned(), note().to_string()),
        (Method::PUT, one.clone(), edit(1).to_string()),
        (Method::POST, format!("{files}/b.txt"), "text".to_owned()),
        (Method::DELETE, format!("{files}/{file}"), String::new()),
    ] {
        let json = ("content-type", "application/json");
        let reply = server
            .send(method.clone(), &uri, &[json], body.clone())
            .await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let headers = [json, ("cookie", alice.cookie.as_str())];
        let reply = server.send(method.clone(), &uri, &headers, body).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
    assert_eq!(server.rows().await, rows);
    assert_eq!(server.stored(), stored);
}

// R14
#[tokio::test]
async fn files_are_uploaded_listed_downloaded_and_removed() {
    let server = server().await;
    let alice = server.owner().await;
    let item = server.capture(&alice, note()).await;
    let other = server.capture(&alice, note()).await;

    // The same limits and types as session evidence.
    let session = server.create(&alice, "/api/v1/sessions", json!({})).await;
    let evidence = server
        .get(&alice, &format!("/api/v1/sessions/{session}/evidence"))
        .await
        .json;
    let empty = server.files(&alice, &item).await;
    assert_eq!(empty, evidence);
    assert_eq!(empty["maxBytes"], MAX_FILE);

    let reply = server
        .upload(&alice, &item, "notes.txt", b"my notes\n".to_vec())
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.json);
    let file = text(&reply.json, "id");
    assert_eq!(reply.json, json!({ "id": file }));

    let list = server.files(&alice, &item).await;
    let created = list["items"][0]["createdAt"].as_i64().expect("createdAt");
    assert_eq!(
        list["items"],
        json!([{
            "id": file,
            "name": "notes.txt",
            "mediaType": "text/plain; charset=utf-8",
            "byteSize": 9,
            "createdAt": created,
        }])
    );
    let download = server
        .get(&alice, &format!("/api/v1/attachments/{file}"))
        .await;
    assert_eq!(download.status, StatusCode::OK);
    assert_eq!(download.bytes, b"my notes\n");
    assert_eq!(
        download.disposition,
        "attachment; filename*=UTF-8''notes.txt"
    );
    let stored = server.item(&alice, &item).await;
    assert_eq!(stored["fileCount"], 1);
    assert_eq!(stored["revision"], 1);
    assert_eq!(server.item(&alice, &other).await["fileCount"], 0);

    let rows = server.rows().await;
    let reply = server
        .upload(&alice, &item, "page.html", b"<p>x</p>".to_vec())
        .await;
    assert_eq!(reply.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let large = vec![b'a'; MAX_FILE + 1];
    let reply = server.upload(&alice, &item, "large.txt", large).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    let reply = server.remove(&alice, &other, &file).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "other item");
    assert_eq!(server.rows().await, rows);
    assert_eq!(server.stored(), std::slice::from_ref(&file));

    let reply = server.remove(&alice, &item, &file).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    assert_eq!(server.files(&alice, &item).await["items"], json!([]));
    let stored = server.item(&alice, &item).await;
    assert_eq!(stored["fileCount"], 0);
    assert_eq!(stored["revision"], 1);
    assert_eq!(server.stored(), Vec::<String>::new());
    let reply = server.remove(&alice, &item, &file).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "removed twice");
}
