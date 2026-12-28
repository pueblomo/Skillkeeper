//! Attachments and learning evidence (CH-39 requirements 1 to 17), over HTTP only.

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use skillkeeper::{AuthSettings, app, open_database};
use sqlx::SqlitePool;
use std::{
    fs,
    io::Write,
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tower::ServiceExt;

const TOKEN: &str = "setup-token-for-tests-only";
const SESSIONS: &str = "/api/v1/sessions";
const ATTACHMENTS: &str = "/api/v1/attachments";
const DEFAULT_LIMIT: usize = 25 * 1024 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR and the rest";

/// Extension, media type and the first bytes of a valid file.
const TYPES: [(&str, &str, &[u8]); 16] = [
    ("png", "image/png", b"\x89PNG\r\n\x1a\n"),
    ("jpg", "image/jpeg", b"\xff\xd8\xff"),
    ("jpeg", "image/jpeg", b"\xff\xd8\xff"),
    ("gif", "image/gif", b"GIF8"),
    ("webp", "image/webp", b"RIFF\x01\x02\x03\x04WEBP"),
    ("pdf", "application/pdf", b"%PDF-"),
    ("mp3", "audio/mpeg", b"ID3"),
    ("mp3", "audio/mpeg", b"\xff\xfb"),
    ("mp3", "audio/mpeg", b"\xff\xe0"),
    ("m4a", "audio/mp4", b"\0\0\0\x20ftyp"),
    ("wav", "audio/wav", b"RIFF\x01\x02\x03\x04WAVE"),
    ("ogg", "audio/ogg", b"OggS"),
    ("mp4", "video/mp4", b"\0\0\0\x20ftyp"),
    ("webm", "video/webm", b"\x1a\x45\xdf\xa3"),
    ("txt", "text/plain", "Grüße".as_bytes()),
    ("md", "text/markdown", b"# Notes"),
];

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
    user_id: String,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }

    fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }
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

fn directory(files: &TempDir) -> PathBuf {
    files.path().join("data").join("attachments")
}

/// The names of all stored files, finished or not. Empty if there is no directory.
fn names(directory: &Path) -> Vec<String> {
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

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

async fn count(pool: &SqlitePool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM attachments), \
         (SELECT COUNT(*) FROM learning_session_evidence)",
    )
    .fetch_one(pool)
    .await
    .expect("attachment tables")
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
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), 2 * DEFAULT_LIMIT)
            .await
            .expect("body");
        Reply {
            status,
            headers,
            bytes,
        }
    }

    async fn sign_in(&self, uri: &str, body: Value) -> Login {
        let headers = [("content-type", "application/json")];
        let reply = self
            .send(Method::POST, uri, &headers, body.to_string())
            .await;
        assert!(reply.status.is_success(), "{} {}", reply.status, uri);
        let cookie = reply.header("set-cookie").split(';').next();
        Login {
            cookie: cookie.unwrap_or_default().to_owned(),
            csrf: text(&reply.json(), "csrfToken"),
            user_id: text(&reply.json(), "userId"),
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

    async fn write(
        &self,
        user: &Login,
        method: Method,
        uri: &str,
        extra: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Reply {
        let mut headers = vec![
            ("cookie", user.cookie.as_str()),
            ("x-csrf-token", user.csrf.as_str()),
        ];
        headers.extend(extra);
        self.send(method, uri, &headers, body).await
    }

    async fn post(&self, user: &Login, uri: &str, body: Value) -> Reply {
        let json = [("content-type", "application/json")];
        self.write(user, Method::POST, uri, &json, body.to_string())
            .await
    }

    async fn start(&self, user: &Login) -> String {
        let reply = self.post(user, SESSIONS, json!({})).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.json());
        text(&reply.json(), "id")
    }

    async fn complete(&self, user: &Login, session: &str) {
        let uri = format!("{SESSIONS}/{session}/complete");
        let reply = self.post(user, &uri, json!({"durationMinutes": 5})).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json());
    }

    /// `name` as it is in the path, so percent-encoded.
    async fn try_upload(
        &self,
        user: &Login,
        session: &str,
        name: &str,
        body: impl Into<Body>,
    ) -> Reply {
        let uri = evidence(session, name);
        self.write(user, Method::POST, &uri, &[], body).await
    }

    async fn upload(
        &self,
        user: &Login,
        session: &str,
        name: &str,
        body: impl Into<Body>,
    ) -> String {
        let reply = self.try_upload(user, session, name, body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{name} {}", reply.json());
        let id = text(&reply.json(), "id");
        assert_eq!(reply.json(), json!({ "id": id }));
        id
    }

    async fn remove(&self, user: &Login, session: &str, id: &str) -> Reply {
        let uri = evidence(session, id);
        self.write(user, Method::DELETE, &uri, &[], Body::empty())
            .await
    }

    async fn download(&self, user: &Login, id: &str) -> Reply {
        self.get(user, &format!("{ATTACHMENTS}/{id}")).await
    }

    async fn evidence(&self, user: &Login, session: &str) -> Value {
        let reply = self
            .get(user, &format!("{SESSIONS}/{session}/evidence"))
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.json());
        assert_eq!(reply.header("cache-control"), "no-store");
        reply.json()
    }

    async fn items(&self, user: &Login, session: &str) -> Vec<Value> {
        let evidence = self.evidence(user, session).await;
        evidence["items"].as_array().expect("items").clone()
    }

    async fn ids(&self, user: &Login, session: &str) -> Vec<String> {
        let items = self.items(user, session).await;
        items.iter().map(|item| text(item, "id")).collect()
    }

    async fn session(&self, user: &Login, id: &str) -> Value {
        let reply = self.get(user, SESSIONS).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.json());
        let list = reply.json();
        let list = list.as_array().expect("array");
        list.iter()
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("session {id} missing"))
            .clone()
    }

    fn stored(&self) -> Vec<String> {
        names(&directory(&self.files))
    }

    /// Links an attachment to a session past the API, as a later module would.
    async fn link(&self, owner_id: &str, session: &str, id: &str) -> sqlx::Result<()> {
        sqlx::query(
            "INSERT INTO learning_session_evidence (owner_id, session_id, attachment_id) \
             VALUES (?, ?, ?)",
        )
        .bind(owner_id)
        .bind(session)
        .bind(id)
        .execute(&self.pool)
        .await
        .map(|_| ())
    }

    async fn assert_nothing_stored(&self, context: &str) {
        assert_eq!(count(&self.pool).await, (0, 0), "{context}");
        assert_eq!(self.stored(), Vec::<String>::new(), "{context}");
    }

    /// Serves the same app on a real socket, for requests that break off.
    async fn listen(&self) -> SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener");
        let address = listener.local_addr().expect("address");
        let router = self.router.clone();
        tokio::spawn(async move { axum::serve(listener, router).await });
        address
    }
}

fn evidence(session: &str, last: &str) -> String {
    format!("{SESSIONS}/{session}/evidence/{last}")
}

fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` missing in {value}"))
        .to_owned()
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str, context: &str) {
    assert_eq!(reply.status, status, "{context} {}", reply.json());
    assert_eq!(reply.json(), json!({ "error": code }), "{context}");
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A valid start, then data that is larger than one read and has every byte value.
fn sample(head: &[u8], binary: bool) -> Vec<u8> {
    let mut bytes = head.to_vec();
    if binary {
        bytes.extend((0..200_000_u32).map(|n| (n % 251) as u8));
        bytes.extend(0..=255_u8);
    } else {
        bytes.extend("\nNäxt line\r\n".repeat(10_000).as_bytes());
    }
    bytes
}

/// Writes the start of an upload to a socket and returns once the server has some of it on disk.
fn half_upload(
    address: SocketAddr,
    user: &Login,
    session: &str,
    directory: &Path,
    chunked: bool,
) -> TcpStream {
    let half = sample(PNG, true);
    let framing = if chunked {
        // The size of the first chunk follows the blank line.
        format!("Transfer-Encoding: chunked\r\n\r\n{:x}", half.len())
    } else {
        format!("Content-Length: {}\r\n", 2 * half.len())
    };
    let mut stream = TcpStream::connect(address).expect("connect");
    let head = format!(
        "POST {} HTTP/1.1\r\nHost: localhost\r\nCookie: {}\r\nX-CSRF-Token: {}\r\n{framing}\r\n",
        evidence(session, "half.png"),
        user.cookie,
        user.csrf,
    );
    stream.write_all(head.as_bytes()).expect("request head");
    stream.write_all(&half).expect("half a body");
    // Requirement 4: the bytes reach the disk before the request has ended.
    wait_until("the upload is written while it is received", || {
        fs::read_dir(directory)
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| entry.metadata().is_ok_and(|metadata| metadata.len() > 0))
    });
    stream
}

// Requirements 1, 2, 3, 7 and 11
#[tokio::test]
async fn every_supported_type_is_stored_and_comes_back_unchanged() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    for (extension, media_type, head) in TYPES {
        let bytes = sample(head, !media_type.starts_with("text/"));
        for extension in [extension.to_owned(), extension.to_uppercase()] {
            let name = format!("take.one.{extension}");
            let uri = evidence(&session, &name);
            // The request's own type is ignored.
            let html = [("content-type", "text/html")];
            let reply = server
                .write(&alice, Method::POST, &uri, &html, bytes.clone())
                .await;
            assert_eq!(reply.status, StatusCode::CREATED, "{name} {}", reply.json());
            let id = text(&reply.json(), "id");

            let stored = fs::read(directory(&server.files).join(&id)).expect("stored file");
            assert!(stored == bytes, "{name}: stored bytes differ");
            let row: (String, String, String, i64, String) = sqlx::query_as(
                "SELECT owner_id, name, media_type, byte_size, sha256 FROM attachments \
                 WHERE id = ?",
            )
            .bind(&id)
            .fetch_one(&server.pool)
            .await
            .expect("attachment row");
            let expected = (
                alice.user_id.clone(),
                name.clone(),
                media_type.to_owned(),
                i64::try_from(bytes.len()).expect("size"),
                sha256(&bytes),
            );
            assert_eq!(row, expected);

            let file = server.download(&alice, &id).await;
            assert_eq!(file.status, StatusCode::OK, "{name}");
            assert!(file.bytes == bytes, "{name}: downloaded bytes differ");
            assert_eq!(file.header("content-type"), media_type, "{name}");
            assert_eq!(
                file.header("content-disposition"),
                format!("attachment; filename*=UTF-8''{name}")
            );
            assert_eq!(file.header("x-content-type-options"), "nosniff");
            assert_eq!(file.header("cache-control"), "no-store");
        }
    }
}

// Requirements 2 and 3
#[tokio::test]
async fn ids_are_random_and_the_database_holds_no_file_bytes() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let marker = "only-in-the-file-7f3a91";
    let first = server.upload(&alice, &session, "same.txt", marker).await;
    let second = server.upload(&alice, &session, "same.txt", marker).await;
    assert_ne!(first, second);
    for id in [&first, &second] {
        assert!(id.len() >= 32, "{id}");
        assert!(id.bytes().all(|byte| byte.is_ascii_hexdigit()), "{id}");
    }
    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(server.stored(), expected);

    for file in ["skillkeeper.db", "skillkeeper.db-wal"] {
        let bytes = fs::read(server.files.path().join("data").join(file)).unwrap_or_default();
        let found = bytes
            .windows(marker.len())
            .any(|part| part == marker.as_bytes());
        assert!(!found, "file bytes in {file}");
    }
}

// Requirements 1 and 18
#[tokio::test]
async fn lists_evidence_oldest_first_with_the_limits_and_counts_it() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let empty = server.evidence(&alice, &session).await;
    assert_eq!(empty["items"], json!([]));
    assert_eq!(empty["maxBytes"], json!(DEFAULT_LIMIT));
    let extensions = empty["extensions"].as_array().expect("extensions");
    let mut extensions: Vec<_> = extensions.iter().filter_map(Value::as_str).collect();
    extensions.sort_unstable();
    let mut expected: Vec<_> = TYPES.iter().map(|(extension, ..)| *extension).collect();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(extensions, expected);
    assert_eq!(server.session(&alice, &session).await["evidenceCount"], 0);

    let new = server.upload(&alice, &session, "new.png", PNG).await;
    let old = server.upload(&alice, &session, "old.md", "# Old").await;
    let created = server.items(&alice, &session).await[0]["createdAt"].clone();
    assert!(created.as_i64().expect("createdAt") > 1_700_000_000);
    sqlx::query("UPDATE attachments SET created_at = 1000 WHERE id = ?")
        .bind(&old)
        .execute(&server.pool)
        .await
        .expect("move back");
    sqlx::query("UPDATE attachments SET created_at = 2000 WHERE id = ?")
        .bind(&new)
        .execute(&server.pool)
        .await
        .expect("move back");
    assert_eq!(
        json!(server.items(&alice, &session).await),
        json!([
            {"id": old, "name": "old.md", "mediaType": "text/markdown", "byteSize": 5, "createdAt": 1000},
            {"id": new, "name": "new.png", "mediaType": "image/png", "byteSize": PNG.len(), "createdAt": 2000},
        ])
    );
    assert_eq!(server.session(&alice, &session).await["evidenceCount"], 2);
}

// Requirement 1
#[tokio::test]
async fn ended_sessions_take_evidence_too() {
    let server = server().await;
    let alice = server.owner().await;
    let completed = server.start(&alice).await;
    server.complete(&alice, &completed).await;
    let abandoned = server.start(&alice).await;
    let uri = format!("{SESSIONS}/{abandoned}/abandon");
    let reply = server
        .write(&alice, Method::POST, &uri, &[], Body::empty())
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let running = server.start(&alice).await;

    for (session, status) in [(&completed, "COMPLETED"), (&abandoned, "ABANDONED")] {
        let id = server.upload(&alice, session, "a.png", PNG).await;
        assert_eq!(server.ids(&alice, session).await, [id]);
        let item = server.session(&alice, session).await;
        assert_eq!(item["status"], status);
        assert_eq!(item["evidenceCount"], 1);
    }
    assert_eq!(server.session(&alice, &running).await["evidenceCount"], 0);
    assert!(server.ids(&alice, &running).await.is_empty());
}

// Requirements 5 and 6
#[tokio::test]
async fn a_file_may_have_exactly_the_default_limit() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let uri = evidence(&session, "big.txt");
    let over = Bytes::from(vec![b'a'; DEFAULT_LIMIT + 1]);
    let length = over.len().to_string();

    let headers = [("content-length", length.as_str())];
    let reply = server
        .write(&alice, Method::POST, &uri, &headers, over.clone())
        .await;
    assert_error(&reply, StatusCode::PAYLOAD_TOO_LARGE, "too_large", "length");
    let reply = server
        .write(&alice, Method::POST, &uri, &[], over.clone())
        .await;
    assert_error(
        &reply,
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        "no length",
    );
    server.assert_nothing_stored("too large").await;

    let exact = over.slice(1..);
    let id = server
        .upload(&alice, &session, "big.txt", exact.clone())
        .await;
    let file = server.download(&alice, &id).await;
    assert!(file.bytes == exact, "downloaded bytes differ");
}

// Requirements 7 and 9
#[tokio::test]
async fn unsupported_types_and_wrong_content_store_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;

    let mut refused: Vec<(String, &[u8])> = Vec::new();
    for name in [
        "page.html",
        "page.htm",
        "image.svg",
        "a.png.exe",
        "a.zip",
        "png",
        "notes",
        "a.png%20b",
    ] {
        refused.push((name.to_owned(), PNG));
        refused.push((name.to_owned(), b"plain text"));
    }
    for (extension, media_type, head) in TYPES {
        if !media_type.starts_with("text/") {
            // Another type's content, and content that ends inside the expected start.
            refused.push((format!("a.{extension}"), b"plain text, long enough"));
            refused.push((format!("a.{extension}"), &head[..1]));
        }
    }
    for (name, bytes) in refused {
        let reply = server.try_upload(&alice, &session, &name, bytes).await;
        assert_error(
            &reply,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_type",
            &name,
        );
        server.assert_nothing_stored(&name).await;
    }

    // Containers that differ only after the first four bytes, and a frame sync that is none.
    let mut late_nul = b"text".repeat(100_000);
    late_nul.push(0);
    for (name, bytes) in [
        ("a.webp", b"RIFF\x01\x02\x03\x04WAVEfmt ".to_vec()),
        ("a.wav", b"RIFF\x01\x02\x03\x04WEBPVP8 ".to_vec()),
        ("a.mp3", b"\xff\x1f and more".to_vec()),
        ("a.png", b"\x89PNG\r\n\x1a".to_vec()),
        ("a.txt", late_nul.clone()),
        ("a.md", late_nul),
    ] {
        let uri = evidence(&session, name);
        let claimed = [("content-type", "image/png")];
        let reply = server
            .write(&alice, Method::POST, &uri, &claimed, bytes)
            .await;
        assert_error(
            &reply,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_type",
            name,
        );
        server.assert_nothing_stored(name).await;
    }
}

// Requirements 2, 8 and 9
#[tokio::test]
async fn invalid_names_and_empty_files_store_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let long = format!("{}.png", "a".repeat(117));
    for name in [
        "%20%20",
        "a%0Ab.png",
        "a%00.png",
        "a%7F.png",
        "..%2F..%2Fx.png",
        "%2Fetc%2Fx.png",
        "a%5Cb.png",
        long.as_str(),
    ] {
        let reply = server.try_upload(&alice, &session, name, PNG).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", name);
        server.assert_nothing_stored(name).await;
    }
    for name in ["empty.png", "empty.txt"] {
        let reply = server
            .try_upload(&alice, &session, name, Body::empty())
            .await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input", name);
        server.assert_nothing_stored(name).await;
    }
}

// Requirements 8 and 11
#[tokio::test]
async fn names_are_trimmed_and_come_back_encoded() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let umlauts = "%C3%BC".repeat(116);
    let longest = format!("{umlauts}.png");
    for (path, name, encoded) in [
        (
            "%20%20My%20take%201.png%20",
            "My take 1.png".to_owned(),
            "My%20take%201.png",
        ),
        (
            "%C3%9Cbung_%C3%A4-1.png",
            "Übung_ä-1.png".to_owned(),
            "%C3%9Cbung_%C3%A4-1.png",
        ),
        (
            "a%22b'c;%25d(1).png",
            "a\"b'c;%d(1).png".to_owned(),
            "a%22b%27c%3B%25d%281%29.png",
        ),
        // Characters count, not bytes.
        (
            longest.as_str(),
            format!("{}.png", "ü".repeat(116)),
            longest.as_str(),
        ),
    ] {
        let id = server.upload(&alice, &session, path, PNG).await;
        let items = server.items(&alice, &session).await;
        let item = items.iter().find(|item| item["id"] == json!(id));
        assert_eq!(item.expect("listed")["name"], json!(name));
        let file = server.download(&alice, &id).await;
        assert_eq!(file.status, StatusCode::OK, "{name}");
        assert_eq!(
            file.header("content-disposition"),
            format!("attachment; filename*=UTF-8''{encoded}")
        );
    }
}

// Requirements 4 and 9
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_upload_leaves_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let address = server.listen().await;
    let directory = directory(&server.files);

    // The client goes away in the middle.
    for chunked in [false, true] {
        drop(half_upload(address, &alice, &session, &directory, chunked));
        wait_until("the file of a lost client is removed", || {
            names(&directory).is_empty()
        });
        server.assert_nothing_stored("lost client").await;
    }

    // The body itself is broken, the client still waits.
    let mut stream = half_upload(address, &alice, &session, &directory, true);
    stream
        .write_all(b"\r\nnot a chunk size\r\n")
        .expect("broken chunk");
    wait_until("the file of a broken body is removed", || {
        names(&directory).is_empty()
    });
    server.assert_nothing_stored("broken body").await;
    drop(stream);

    server.upload(&alice, &session, "again.png", PNG).await;
    assert_eq!(count(&server.pool).await, (1, 1));
}

// Requirement 9
#[test]
fn a_cancelled_upload_leaves_nothing() {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let (server, alice, session, address) = runtime.block_on(async {
        let server = server().await;
        let alice = server.owner().await;
        let session = server.start(&alice).await;
        let address = server.listen().await;
        (server, alice, session, address)
    });
    let directory = directory(&server.files);
    let stream = half_upload(address, &alice, &session, &directory, false);
    // Drops the running request without a word from the client. The app is not opened again before
    // the check, because the start would clean up as well.
    drop(runtime);
    wait_until("the file of a cancelled request is removed", || {
        names(&directory).is_empty()
    });
    drop(stream);

    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let rows = runtime.block_on(async {
        let pool = open_database(&server.files.path().join("data"))
            .await
            .expect("database");
        count(&pool).await
    });
    assert_eq!(rows, (0, 0));
}

// Requirements 10 and 17
#[tokio::test]
async fn evidence_survives_a_restart_that_removes_only_half_written_files() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let id = server.upload(&alice, &session, "a.png", PNG).await;
    let before = server.evidence(&alice, &session).await;
    let directory = directory(&server.files);
    let partial = "00000000000000000000000000000001.part";
    let complete = "00000000000000000000000000000002";
    fs::write(directory.join(partial), "half").expect("half-written file");
    fs::write(directory.join(complete), "whole").expect("complete file");

    server.pool.close().await;
    let server = serve(server.files).await;
    let mut expected = vec![id.clone(), complete.to_owned()];
    expected.sort();
    assert_eq!(server.stored(), expected);
    assert_eq!(server.evidence(&alice, &session).await, before);
    assert_eq!(server.session(&alice, &session).await["evidenceCount"], 1);
    let file = server.download(&alice, &id).await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.bytes, PNG);
}

// Requirement 12
#[tokio::test]
async fn a_missing_file_breaks_only_its_download() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let id = server.upload(&alice, &session, "a.png", PNG).await;
    fs::remove_file(directory(&server.files).join(&id)).expect("lose the file");

    let reply = server.download(&alice, &id).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "missing file");
    assert_eq!(server.ids(&alice, &session).await, [id.as_str()]);
    assert_eq!(server.session(&alice, &session).await["evidenceCount"], 1);
    server.complete(&alice, &session).await;
    // The entry can still be cleaned up.
    let reply = server.remove(&alice, &session, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json());
    server.assert_nothing_stored("removed").await;
}

// Requirement 13
#[tokio::test]
async fn removing_evidence_deletes_link_row_and_file() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let id = server.upload(&alice, &session, "a.png", PNG).await;
    let other = server.upload(&alice, &session, "b.png", PNG).await;

    let reply = server.remove(&alice, &session, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json());
    assert_eq!(count(&server.pool).await, (1, 1));
    assert_eq!(server.stored(), [other.as_str()]);
    assert_eq!(server.ids(&alice, &session).await, [other]);
    let reply = server.download(&alice, &id).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "download");
    let reply = server.remove(&alice, &session, &id).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "second removal");
    assert_eq!(count(&server.pool).await, (1, 1));
}

// Requirement 13
#[tokio::test]
async fn a_file_stays_until_nothing_refers_to_it() {
    let server = server().await;
    let alice = server.owner().await;
    let first = server.start(&alice).await;
    let id = server.upload(&alice, &first, "a.png", PNG).await;
    server.complete(&alice, &first).await;
    let second = server.start(&alice).await;
    server
        .link(&alice.user_id, &second, &id)
        .await
        .expect("second link");

    let reply = server.remove(&alice, &first, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json());
    assert!(server.ids(&alice, &first).await.is_empty());
    assert_eq!(server.ids(&alice, &second).await, [id.as_str()]);
    assert_eq!(count(&server.pool).await, (1, 1));
    assert_eq!(server.download(&alice, &id).await.bytes, PNG);

    let reply = server.remove(&alice, &second, &id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json());
    server.assert_nothing_stored("last link removed").await;
}

// Requirement 14
#[tokio::test]
async fn the_database_protects_linked_attachments_and_owners() {
    fn refused(result: sqlx::Result<()>, context: &str) {
        let error = result.expect_err(context);
        let cause = error.as_database_error().expect("database error");
        assert!(cause.is_foreign_key_violation(), "{context}: {cause}");
    }
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_session = server.start(&alice).await;
    let b_session = server.start(&bob).await;
    let a_file = server.upload(&alice, &a_session, "a.png", PNG).await;
    let b_file = server.upload(&bob, &b_session, "b.png", PNG).await;

    let deleted = sqlx::query("DELETE FROM attachments WHERE id = ?")
        .bind(&a_file)
        .execute(&server.pool)
        .await;
    refused(deleted.map(|_| ()), "delete a linked attachment");
    for (owner, session, file) in [
        (&alice, &a_session, &b_file),
        (&alice, &b_session, &a_file),
        (&bob, &a_session, &b_file),
        (&bob, &b_session, &a_file),
    ] {
        let linked = server.link(&owner.user_id, session, file).await;
        refused(linked, "link across owners");
    }
    assert_eq!(count(&server.pool).await, (2, 2));
}

// Requirements 2 and 15
#[tokio::test]
async fn another_users_ids_behave_like_unknown_ids() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_session = server.start(&alice).await;
    let b_session = server.start(&bob).await;
    let a_file = server.upload(&alice, &a_session, "a.png", PNG).await;
    let b_file = server.upload(&bob, &b_session, "b.png", PNG).await;
    let stored = server.stored();

    let unknown = "0123456789abcdef0123456789abcdef";
    for session in [a_session.as_str(), unknown] {
        let uri = format!("{SESSIONS}/{session}/evidence");
        let reply = server.get(&bob, &uri).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "list");
        let reply = server.try_upload(&bob, session, "x.png", PNG).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "upload");
        for file in [&a_file, &b_file] {
            let reply = server.remove(&bob, session, file).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found", "remove");
        }
    }
    // The last two would leave the directory if they were used as a path.
    for file in [
        a_file.as_str(),
        unknown,
        "..%2Fskillkeeper.db",
        "..%2F..%2Findex.html",
    ] {
        let reply = server.download(&bob, file).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found", file);
        let reply = server.remove(&bob, &b_session, file).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found", file);
    }
    assert!(server.files.path().join("data/skillkeeper.db").is_file());
    assert!(server.files.path().join("index.html").is_file());

    assert_eq!(server.stored(), stored);
    assert_eq!(count(&server.pool).await, (2, 2));
    assert_eq!(server.ids(&alice, &a_session).await, [a_file.as_str()]);
    assert_eq!(server.ids(&bob, &b_session).await, [b_file]);
    assert_eq!(server.session(&bob, &b_session).await["evidenceCount"], 1);
    assert_eq!(server.download(&alice, &a_file).await.bytes, PNG);
}

// Requirement 16
#[tokio::test]
async fn evidence_needs_the_cookie_and_writes_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let session = server.start(&alice).await;
    let id = server.upload(&alice, &session, "a.png", PNG).await;

    for uri in [
        format!("{SESSIONS}/{session}/evidence"),
        format!("{ATTACHMENTS}/{id}"),
    ] {
        let reply = server.send(Method::GET, &uri, &[], Body::empty()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated", &uri);
    }
    for (method, last) in [(Method::POST, "b.png"), (Method::DELETE, id.as_str())] {
        let uri = evidence(&session, last);
        let reply = server.send(method.clone(), &uri, &[], PNG).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated", &uri);
        for headers in [
            vec![("cookie", alice.cookie.as_str())],
            vec![("cookie", alice.cookie.as_str()), ("x-csrf-token", "wrong")],
        ] {
            let reply = server.send(method.clone(), &uri, &headers, PNG).await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed", &uri);
        }
    }
    assert_eq!(count(&server.pool).await, (1, 1));
    assert_eq!(server.stored(), [id]);
}
