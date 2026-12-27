//! Skills, competencies and memberships (spec requirements R1-R13), and the
//! prerequisites between competencies (CH-42, requirements P1-P13).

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
const SKILLS: &str = "/api/v1/skills";
const COMPETENCIES: &str = "/api/v1/competencies";
const GRAPH: &str = "/api/v1/graph";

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

    async fn skill(&self, user: &Login, name: &str) -> String {
        self.create(user, SKILLS, json!({ "name": name })).await
    }

    async fn competency(&self, user: &Login, name: &str) -> String {
        let body = json!({"name": name, "type": "KNOWLEDGE"});
        self.create(user, COMPETENCIES, body).await
    }

    async fn link(&self, user: &Login, skill: &str, competency: &str) -> Reply {
        let uri = format!("{SKILLS}/{skill}/competencies");
        self.post(user, &uri, json!({ "competencyId": competency }))
            .await
    }

    async fn unlink(&self, user: &Login, skill: &str, competency: &str) -> Reply {
        let uri = format!("{SKILLS}/{skill}/competencies/{competency}");
        self.write(user, Method::DELETE, &uri, None).await
    }

    async fn graph(&self, user: &Login) -> Value {
        let reply = self.get(user, GRAPH).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json
    }

    /// Learn `prerequisite` before `competency`, without a dimension or level.
    async fn require(
        &self,
        user: &Login,
        competency: &str,
        prerequisite: &str,
        revision: i64,
    ) -> Reply {
        let body = json!({"prerequisiteId": prerequisite, "graphRevision": revision});
        self.post(user, &prerequisites(competency), body).await
    }

    async fn unrequire(
        &self,
        user: &Login,
        competency: &str,
        prerequisite: &str,
        revision: i64,
    ) -> Reply {
        let uri = format!(
            "{}/{prerequisite}?revision={revision}",
            prerequisites(competency)
        );
        self.write(user, Method::DELETE, &uri, None).await
    }

    async fn list(&self, user: &Login, uri: &str) -> Vec<Value> {
        let reply = self.get(user, uri).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri} {}", reply.json);
        assert_eq!(reply.cache, "no-store");
        reply.json.as_array().expect("array").clone()
    }

    async fn names(&self, user: &Login, uri: &str) -> Vec<String> {
        let list = self.list(user, uri).await;
        list.iter().map(|item| text(item, "name")).collect()
    }

    async fn item(&self, user: &Login, collection: &str, id: &str) -> Value {
        self.list(user, &format!("{collection}?status=ALL"))
            .await
            .into_iter()
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("{id} missing in {collection}"))
    }

    /// Every curriculum row, to prove that a refused request changed nothing.
    async fn snapshot(&self) -> Vec<String> {
        let mut tables = Vec::new();
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, name, \
             description, target_description, priority, status, revision, created_at, updated_at) \
             AS r FROM skills ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(id, owner_id, name, \
             description, type, status, revision, created_at, updated_at) AS r \
             FROM competencies ORDER BY id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, skill_id, \
             competency_id, created_at) AS r FROM skill_memberships \
             ORDER BY skill_id, competency_id)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("snapshot"),
            );
        }
        tables
    }

    /// The prerequisites and graph revisions of all users.
    async fn graph_snapshot(&self) -> Vec<String> {
        let mut tables = Vec::new();
        for sql in [
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             competency_id, prerequisite_id, required_dimension, recommended_level, created_at) \
             AS r FROM competency_prerequisites ORDER BY competency_id, prerequisite_id)",
            "SELECT COALESCE(group_concat(r, ';'), '') FROM (SELECT json_array(owner_id, \
             revision) AS r FROM curriculum_graphs ORDER BY owner_id)",
        ] {
            tables.push(
                sqlx::query_scalar(sql)
                    .fetch_one(&self.pool)
                    .await
                    .expect("graph snapshot"),
            );
        }
        tables
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&self.pool)
            .await
            .expect("count")
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` missing in {value}"))
        .to_owned()
}

fn prerequisites(competency: &str) -> String {
    format!("{COMPETENCIES}/{competency}/prerequisites")
}

/// An edge as `GET /graph` shows it, without a dimension or level.
fn edge(competency: &str, prerequisite: &str) -> Value {
    json!({
        "competencyId": competency,
        "prerequisiteId": prerequisite,
        "requiredDimension": null,
        "recommendedLevel": null,
    })
}

fn assert_done(reply: &Reply) {
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str) {
    assert_eq!(reply.status, status, "{}", reply.json);
    assert_eq!(reply.json, json!({ "error": code }));
}

fn skill_update(name: &str, status: &str, revision: i64) -> Value {
    json!({
        "name": name,
        "description": "about",
        "targetDescription": "goal",
        "priority": "HIGH",
        "status": status,
        "revision": revision,
    })
}

fn competency_update(name: &str, status: &str, revision: i64) -> Value {
    json!({
        "name": name,
        "description": "about",
        "type": "MIXED",
        "status": status,
        "revision": revision,
    })
}

// R1, R2
#[tokio::test]
async fn creates_several_skills_and_competencies_with_defaults_and_order() {
    let server = server().await;
    let alice = server.owner().await;
    assert!(server.list(&alice, SKILLS).await.is_empty());
    assert!(server.list(&alice, COMPETENCIES).await.is_empty());

    for (name, priority) in [
        ("b-low", "LOW"),
        ("z-high", "HIGH"),
        ("m-normal", "NORMAL"),
        ("a-high", "HIGH"),
    ] {
        let body = json!({"name": name, "priority": priority});
        server.create(&alice, SKILLS, body).await;
    }
    let body = json!({
        "name": "  Rust  ",
        "description": "systems",
        "targetDescription": "ship a service",
    });
    let rust = server.create(&alice, SKILLS, body).await;
    assert_eq!(
        server.names(&alice, SKILLS).await,
        ["a-high", "z-high", "Rust", "m-normal", "b-low"]
    );

    let skill = server.item(&alice, SKILLS, &rust).await;
    let created = skill["createdAt"].as_i64().expect("createdAt");
    assert!(created > 0);
    assert_eq!(
        skill,
        json!({
            "id": rust,
            "name": "Rust",
            "description": "systems",
            "targetDescription": "ship a service",
            "priority": "NORMAL",
            "status": "ACTIVE",
            "revision": 1,
            "createdAt": created,
            "updatedAt": created,
            "competencyIds": [],
        })
    );

    for (name, kind) in [("c", "MIXED"), ("a", "KNOWLEDGE"), ("b", "PRACTICAL")] {
        let body = json!({"name": name, "type": kind});
        server.create(&alice, COMPETENCIES, body).await;
    }
    let list = server.list(&alice, COMPETENCIES).await;
    let got: Vec<_> = list
        .iter()
        .map(|item| (text(item, "name"), text(item, "type")))
        .collect();
    let want = [("a", "KNOWLEDGE"), ("b", "PRACTICAL"), ("c", "MIXED")]
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()));
    assert_eq!(got, want);
    let first = &list[0];
    assert_eq!(first["description"], "");
    assert_eq!(first["status"], "ACTIVE");
    assert_eq!(first["revision"], 1);
    assert!(first["createdAt"].is_i64() && first["updatedAt"].is_i64());
}

// R3, R13
#[tokio::test]
async fn updates_pauses_archives_and_reactivates_without_delete() {
    let server = server().await;
    let alice = server.owner().await;
    let skill = server.skill(&alice, "Rust").await;
    let competency = server.competency(&alice, "Ownership").await;

    for (collection, id, is_skill) in [(SKILLS, &skill, true), (COMPETENCIES, &competency, false)] {
        let uri = format!("{collection}/{id}");
        for (step, status) in ["ACTIVE", "PAUSED", "ARCHIVED", "ACTIVE"]
            .into_iter()
            .enumerate()
        {
            let revision = i64::try_from(step).expect("small") + 1;
            let body = if is_skill {
                skill_update("  Renamed ", status, revision)
            } else {
                competency_update("  Renamed ", status, revision)
            };
            let reply = server.put(&alice, &uri, body).await;
            assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
            let item = server.item(&alice, collection, id).await;
            assert_eq!(item["name"], "Renamed");
            assert_eq!(item["description"], "about");
            assert_eq!(item["status"], status);
            assert_eq!(item["revision"], revision + 1);
            if is_skill {
                assert_eq!(item["targetDescription"], "goal");
                assert_eq!(item["priority"], "HIGH");
            } else {
                assert_eq!(item["type"], "MIXED");
            }
        }

        // A stale revision (and one from the future) writes nothing.
        let before = server.snapshot().await;
        for revision in [1, 4, 99] {
            let body = if is_skill {
                skill_update("Stale", "ARCHIVED", revision)
            } else {
                competency_update("Stale", "ARCHIVED", revision)
            };
            let reply = server.put(&alice, &uri, body).await;
            assert_error(&reply, StatusCode::CONFLICT, "conflict");
        }
        assert_eq!(server.snapshot().await, before);

        let reply = server.write(&alice, Method::DELETE, &uri, None).await;
        assert!(
            matches!(
                reply.status,
                StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
            ),
            "{}",
            reply.status
        );
        assert_eq!(server.snapshot().await, before);
    }
}

// R4, R5, R6
#[tokio::test]
async fn a_competency_belongs_to_several_skills_once_each() {
    let server = server().await;
    let alice = server.owner().await;
    let rust = server.skill(&alice, "Rust").await;
    let go = server.skill(&alice, "Go").await;
    let testing = server.competency(&alice, "Testing").await;
    let unassigned = server.competency(&alice, "Unassigned").await;

    for skill in [&rust, &go] {
        let reply = server.link(&alice, skill, &testing).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }
    for skill in [&rust, &go] {
        let item = server.item(&alice, SKILLS, skill).await;
        assert_eq!(item["competencyIds"], json!([testing]));
    }
    assert_eq!(
        server.count("SELECT COUNT(*) FROM competencies").await,
        2,
        "membership must not copy the competency"
    );

    let before = server.snapshot().await;
    let reply = server.link(&alice, &rust, &testing).await;
    assert_error(&reply, StatusCode::CONFLICT, "duplicate");
    assert_eq!(server.snapshot().await, before);

    let reply = server.unlink(&alice, &rust, &testing).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let item = server.item(&alice, SKILLS, &rust).await;
    assert_eq!(item["competencyIds"], json!([]));
    let item = server.item(&alice, SKILLS, &go).await;
    assert_eq!(item["competencyIds"], json!([testing]));
    assert_eq!(server.count("SELECT COUNT(*) FROM skills").await, 2);
    assert_eq!(server.count("SELECT COUNT(*) FROM competencies").await, 2);
    server.item(&alice, COMPETENCIES, &unassigned).await;

    let reply = server.unlink(&alice, &rust, &testing).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
}

// R7, R8
#[tokio::test]
async fn lists_filter_by_status_and_archiving_keeps_fields_and_memberships() {
    let server = server().await;
    let alice = server.owner().await;
    let skill_active = server.skill(&alice, "active").await;
    let skill_paused = server.skill(&alice, "paused").await;
    let skill_archived = server.skill(&alice, "archived").await;
    let active = server.competency(&alice, "active").await;
    let paused = server.competency(&alice, "paused").await;
    let archived = server.competency(&alice, "archived").await;
    for (skill, competency) in [
        (&skill_archived, &active),
        (&skill_active, &archived),
        (&skill_active, &paused),
    ] {
        let reply = server.link(&alice, skill, competency).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }
    let memberships = server.snapshot().await[2].clone();

    for (collection, id, name, status) in [
        (SKILLS, &skill_paused, "paused", "PAUSED"),
        (SKILLS, &skill_archived, "archived", "ARCHIVED"),
        (COMPETENCIES, &paused, "paused", "PAUSED"),
        (COMPETENCIES, &archived, "archived", "ARCHIVED"),
    ] {
        let body = if collection == SKILLS {
            skill_update(name, status, 1)
        } else {
            competency_update(name, status, 1)
        };
        let reply = server
            .put(&alice, &format!("{collection}/{id}"), body)
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    }

    for collection in [SKILLS, COMPETENCIES] {
        assert_eq!(server.names(&alice, collection).await, ["active"]);
        for (status, name) in [("PAUSED", "paused"), ("ARCHIVED", "archived")] {
            let uri = format!("{collection}?status={status}");
            assert_eq!(server.names(&alice, &uri).await, [name]);
        }
        let all = server
            .names(&alice, &format!("{collection}?status=ALL"))
            .await;
        assert_eq!(all.len(), 3);
        for query in [
            "status=",
            "status=paused",
            "status=DELETED",
            "state=ALL",
            "status=ALL&limit=1",
        ] {
            let reply = server.get(&alice, &format!("{collection}?{query}")).await;
            assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
        }
    }

    assert_eq!(server.snapshot().await[2], memberships);
    let item = server.item(&alice, SKILLS, &skill_archived).await;
    assert_eq!(item["competencyIds"], json!([active]));
    assert_eq!(item["targetDescription"], "goal");
    let item = server.item(&alice, SKILLS, &skill_active).await;
    let mut ids = item["competencyIds"].as_array().expect("ids").clone();
    ids.sort_by_key(ToString::to_string);
    let mut want = vec![json!(archived), json!(paused)];
    want.sort_by_key(ToString::to_string);
    assert_eq!(ids, want);
    assert_eq!(item["status"], "ACTIVE");
}

// R9
#[tokio::test]
async fn another_users_ids_behave_like_unknown_ids() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_skill = server.skill(&alice, "a-skill").await;
    let a_competency = server.competency(&alice, "a-competency").await;
    let a_free = server.competency(&alice, "a-free").await;
    let reply = server.link(&alice, &a_skill, &a_competency).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let b_skill = server.skill(&bob, "b-skill").await;
    let b_competency = server.competency(&bob, "b-competency").await;

    for (collection, own) in [(SKILLS, "b-skill"), (COMPETENCIES, "b-competency")] {
        let uri = format!("{collection}?status=ALL");
        assert_eq!(server.names(&bob, &uri).await, [own]);
    }
    let item = server.item(&bob, SKILLS, &b_skill).await;
    assert_eq!(item["competencyIds"], json!([]));

    let before = server.snapshot().await;
    let unknown = "0123456789abcdef".to_owned();
    for (skill, competency) in [(&a_skill, &a_competency), (&unknown, &unknown)] {
        // A matching and a stale revision must look the same: never 409.
        for revision in [1, 7] {
            let uri = format!("{SKILLS}/{skill}");
            let body = skill_update("stolen", "ARCHIVED", revision);
            let reply = server.put(&bob, &uri, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
            let uri = format!("{COMPETENCIES}/{competency}");
            let body = competency_update("stolen", "ARCHIVED", revision);
            let reply = server.put(&bob, &uri, body).await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
    }
    for (skill, competency) in [
        (&b_skill, &a_free),
        (&a_skill, &b_competency),
        (&a_skill, &a_free),
        (&a_skill, &a_competency),
        (&unknown, &b_competency),
        (&b_skill, &unknown),
    ] {
        let reply = server.link(&bob, skill, competency).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    let reply = server.unlink(&bob, &a_skill, &a_competency).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    assert_eq!(server.snapshot().await, before);

    // The database itself refuses a cross-user membership.
    for owner in [&alice.user_id, &bob.user_id] {
        let result = sqlx::query(
            "INSERT INTO skill_memberships (owner_id, skill_id, competency_id, created_at) \
             VALUES (?, ?, ?, 0)",
        )
        .bind(owner)
        .bind(&a_skill)
        .bind(&b_competency)
        .execute(&server.pool)
        .await;
        assert!(result.is_err(), "cross-user membership accepted");
    }
}

// R10
#[tokio::test]
async fn writes_need_a_session_and_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let skill = server.skill(&alice, "Rust").await;
    let competency = server.competency(&alice, "Ownership").await;
    let free = server.competency(&alice, "Borrowing").await;
    let reply = server.link(&alice, &skill, &competency).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.json);
    let before = server.snapshot().await;

    let writes = [
        (Method::POST, SKILLS.to_owned(), Some(json!({"name": "x"}))),
        (
            Method::POST,
            COMPETENCIES.to_owned(),
            Some(json!({"name": "x", "type": "MIXED"})),
        ),
        (
            Method::PUT,
            format!("{SKILLS}/{skill}"),
            Some(skill_update("x", "ARCHIVED", 1)),
        ),
        (
            Method::PUT,
            format!("{COMPETENCIES}/{competency}"),
            Some(competency_update("x", "ARCHIVED", 1)),
        ),
        (
            Method::POST,
            format!("{SKILLS}/{skill}/competencies"),
            Some(json!({ "competencyId": free })),
        ),
        (
            Method::DELETE,
            format!("{SKILLS}/{skill}/competencies/{competency}"),
            None,
        ),
    ];
    for (method, uri, body) in writes {
        let reply = server.send(method.clone(), &uri, &[], body.clone()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        for headers in [
            vec![("cookie", alice.cookie.as_str())],
            vec![("cookie", alice.cookie.as_str()), ("x-csrf-token", "wrong")],
        ] {
            let reply = server
                .send(method.clone(), &uri, &headers, body.clone())
                .await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    for uri in [SKILLS, COMPETENCIES] {
        let reply = server.send(Method::GET, uri, &[], None).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
    }
    assert_eq!(server.snapshot().await, before);
}

// R11
#[tokio::test]
async fn name_and_text_limits_are_enforced() {
    let server = server().await;
    let alice = server.owner().await;
    let skill = server.skill(&alice, "Rust").await;
    let competency = server.competency(&alice, "Ownership").await;
    let before = server.snapshot().await;

    let long_name = "n".repeat(121);
    let long_text = "t".repeat(2001);
    let bad = [
        ("name", ""),
        ("name", "   "),
        ("name", long_name.as_str()),
        ("name", "a\nb"),
        ("name", "a\u{7}b"),
        ("description", long_text.as_str()),
        ("targetDescription", long_text.as_str()),
    ];
    for (field, value) in bad {
        for (collection, id, is_skill) in
            [(SKILLS, &skill, true), (COMPETENCIES, &competency, false)]
        {
            if !is_skill && field == "targetDescription" {
                continue;
            }
            let (mut create, mut update) = if is_skill {
                (json!({"name": "ok"}), skill_update("ok", "ACTIVE", 1))
            } else {
                (
                    json!({"name": "ok", "type": "MIXED"}),
                    competency_update("ok", "ACTIVE", 1),
                )
            };
            create[field] = json!(value);
            update[field] = json!(value);
            let reply = server.post(&alice, collection, create).await;
            assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
            let uri = format!("{collection}/{id}");
            let reply = server.put(&alice, &uri, update).await;
            assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
        }
    }
    assert_eq!(server.snapshot().await, before);

    // Limits count characters, not bytes; 2 × 2000 emoji is far above 4 KiB.
    let name = "é".repeat(120);
    let emoji = "🦀".repeat(2000);
    let body = json!({
        "name": format!("  {name}  "),
        "description": emoji,
        "targetDescription": emoji,
    });
    let id = server.create(&alice, SKILLS, body).await;
    let item = server.item(&alice, SKILLS, &id).await;
    assert_eq!(item["name"], name);
    assert_eq!(item["description"], emoji);
    assert_eq!(item["targetDescription"], emoji);
}

// R12
#[tokio::test]
async fn missing_fields_and_unknown_values_write_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let skill = server.skill(&alice, "Rust").await;
    let competency = server.competency(&alice, "Ownership").await;
    let before = server.snapshot().await;

    for (uri, body) in [
        (SKILLS, json!({})),
        (SKILLS, json!({"name": "x", "priority": "URGENT"})),
        (COMPETENCIES, json!({"name": "x"})),
        (COMPETENCIES, json!({"type": "MIXED"})),
        (COMPETENCIES, json!({"name": "x", "type": "THEORY"})),
    ] {
        let reply = server.post(&alice, uri, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }

    let skill_uri = format!("{SKILLS}/{skill}");
    let competency_uri = format!("{COMPETENCIES}/{competency}");
    for (uri, full, enums) in [
        (
            &skill_uri,
            skill_update("x", "ACTIVE", 1),
            ["priority", "status"],
        ),
        (
            &competency_uri,
            competency_update("x", "ACTIVE", 1),
            ["type", "status"],
        ),
    ] {
        let fields = full.as_object().expect("object");
        for missing in fields.keys() {
            let mut body = full.clone();
            body.as_object_mut().expect("object").remove(missing);
            let reply = server.put(&alice, uri, body).await;
            assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{missing}");
        }
        for field in enums {
            let mut body = full.clone();
            body[field] = json!("NOPE");
            let reply = server.put(&alice, uri, body).await;
            assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
        }
    }
    assert_eq!(server.snapshot().await, before);
}

// P1, P2, P3, P4, P5
#[tokio::test]
async fn prerequisites_are_added_read_back_and_removed() {
    let server = server().await;
    let alice = server.owner().await;
    let [a, b, c, d] = [
        server.competency(&alice, "a").await,
        server.competency(&alice, "b").await,
        server.competency(&alice, "c").await,
        server.competency(&alice, "d").await,
    ];
    let competencies = server.snapshot().await[1].clone();
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 0, "edges": []})
    );

    assert_done(&server.require(&alice, &a, &b, 0).await);
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 1, "edges": [edge(&a, &b)]})
    );

    let mut level = edge(&a, &c);
    level["requiredDimension"] = json!("UNDERSTANDING");
    level["recommendedLevel"] = json!(5);
    let mut dimension = edge(&a, &d);
    dimension["requiredDimension"] = json!("APPLICATION");
    for (revision, edge) in [(1, &level), (2, &dimension)] {
        // Unset fields may be sent as null, too.
        let body = json!({
            "prerequisiteId": edge["prerequisiteId"],
            "graphRevision": revision,
            "requiredDimension": edge["requiredDimension"],
            "recommendedLevel": edge["recommendedLevel"],
        });
        assert_done(&server.post(&alice, &prerequisites(&a), body).await);
    }

    // Oldest first.
    for (time, prerequisite) in [(3, &b), (1, &c), (2, &d)] {
        sqlx::query("UPDATE competency_prerequisites SET created_at = ? WHERE prerequisite_id = ?")
            .bind(time)
            .bind(prerequisite)
            .execute(&server.pool)
            .await
            .expect("set time");
    }
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 3, "edges": [level, dimension, edge(&a, &b)]})
    );

    assert_done(&server.unrequire(&alice, &a, &b, 3).await);
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 4, "edges": [level, dimension]})
    );
    assert_eq!(server.snapshot().await[1], competencies);
}

// P4: edges of the same second are ordered by both ids.
#[tokio::test]
async fn edges_of_the_same_time_are_ordered_by_ids() {
    let server = server().await;
    let alice = server.owner().await;
    let mut ids = Vec::new();
    for name in ["a", "b", "c", "d"] {
        ids.push(server.competency(&alice, name).await);
    }
    ids.sort();
    let pairs = [(1, 3), (1, 2), (0, 3), (0, 1)];
    for (revision, (competency, prerequisite)) in (0..).zip(pairs) {
        let reply = server
            .require(&alice, &ids[competency], &ids[prerequisite], revision)
            .await;
        assert_done(&reply);
    }
    sqlx::query("UPDATE competency_prerequisites SET created_at = 7")
        .execute(&server.pool)
        .await
        .expect("same time");
    let want = [(0, 1), (0, 3), (1, 2), (1, 3)]
        .map(|(competency, prerequisite)| edge(&ids[competency], &ids[prerequisite]));
    assert_eq!(server.graph(&alice).await["edges"], json!(want));
}

// P2, P6
#[tokio::test]
async fn malformed_prerequisite_edits_write_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let a = server.competency(&alice, "a").await;
    let b = server.competency(&alice, "b").await;
    let c = server.competency(&alice, "c").await;
    assert_done(&server.require(&alice, &a, &b, 0).await);
    let before = (server.snapshot().await, server.graph_snapshot().await);

    let unknown = "0123456789abcdef".to_owned();
    for (dimension, level) in [
        (json!("UNDERSTANDING"), json!(0)),
        (json!("UNDERSTANDING"), json!(6)),
        (json!("APPLICATION"), json!(-1)),
        (Value::Null, json!(3)),
    ] {
        // The input is checked before the ids and the revision.
        for (prerequisite, revision) in [(&c, 1), (&unknown, 1), (&c, 0)] {
            let body = json!({
                "prerequisiteId": prerequisite,
                "graphRevision": revision,
                "requiredDimension": dimension,
                "recommendedLevel": level,
            });
            let reply = server.post(&alice, &prerequisites(&a), body).await;
            assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
        }
    }
    let body = json!({"prerequisiteId": c, "graphRevision": 1, "recommendedLevel": 3});
    let reply = server.post(&alice, &prerequisites(&a), body).await;
    assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");

    for body in [
        json!({"prerequisiteId": c}),
        json!({"graphRevision": 1}),
        json!({"prerequisiteId": c, "graphRevision": "1"}),
        json!({"prerequisiteId": c, "graphRevision": 1, "requiredDimension": "RETENTION"}),
        json!({"prerequisiteId": c, "graphRevision": 1, "requiredDimension": "understanding"}),
    ] {
        let reply = server.post(&alice, &prerequisites(&a), body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }

    for query in [
        "",
        "?",
        "?revision",
        "?revision=",
        "?revision=x",
        "?revision=1.0",
        "?revision=1&x=1",
        "?rev=1",
    ] {
        let uri = format!("{}/{b}{query}", prerequisites(&a));
        let reply = server.write(&alice, Method::DELETE, &uri, None).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_input");
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );
}

// P7
#[tokio::test]
async fn cycles_of_any_length_are_refused_across_skills_and_statuses() {
    let server = server().await;
    let alice = server.owner().await;
    let [a, b, c, d] = [
        server.competency(&alice, "a").await,
        server.competency(&alice, "b").await,
        server.competency(&alice, "c").await,
        server.competency(&alice, "d").await,
    ];
    // a and b are in different skills; c and d are in none.
    for (name, competency) in [("one", &a), ("two", &b)] {
        let skill = server.skill(&alice, name).await;
        assert_done(&server.link(&alice, &skill, competency).await);
    }

    let empty = (server.snapshot().await, server.graph_snapshot().await);
    let reply = server.require(&alice, &a, &a, 0).await;
    assert_error(&reply, StatusCode::CONFLICT, "cycle");
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        empty
    );

    // a needs b, b needs c, c needs d.
    for (revision, (competency, prerequisite)) in (0..).zip([(&a, &b), (&b, &c), (&c, &d)]) {
        assert_done(
            &server
                .require(&alice, competency, prerequisite, revision)
                .await,
        );
    }
    let uri = format!("{COMPETENCIES}/{c}");
    let reply = server
        .put(&alice, &uri, competency_update("c", "ARCHIVED", 1))
        .await;
    assert_done(&reply);

    let before = (server.snapshot().await, server.graph_snapshot().await);
    for (competency, prerequisite) in [
        (&b, &a),
        (&c, &a),
        (&d, &a),
        (&c, &b),
        (&d, &b),
        (&d, &c),
        (&d, &d),
    ] {
        let reply = server.require(&alice, competency, prerequisite, 3).await;
        assert_error(&reply, StatusCode::CONFLICT, "cycle");
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );

    // Without the middle edge the way back is free.
    assert_done(&server.unrequire(&alice, &b, &c, 3).await);
    assert_done(&server.require(&alice, &d, &a, 4).await);
}

// P7: two ways to the same foundation are no cycle.
#[tokio::test]
async fn a_diamond_is_accepted() {
    let server = server().await;
    let alice = server.owner().await;
    let [a, b, c, d] = [
        server.competency(&alice, "a").await,
        server.competency(&alice, "b").await,
        server.competency(&alice, "c").await,
        server.competency(&alice, "d").await,
    ];
    let pairs = [(&b, &d), (&c, &d), (&a, &b), (&a, &c), (&a, &d)];
    for (revision, (competency, prerequisite)) in (0..).zip(pairs) {
        assert_done(
            &server
                .require(&alice, competency, prerequisite, revision)
                .await,
        );
    }
    let graph = server.graph(&alice).await;
    assert_eq!(graph["revision"], 5);
    assert_eq!(graph["edges"].as_array().expect("edges").len(), 5);
}

// P5, P6, P8, P9
#[tokio::test]
async fn duplicates_repeats_and_stale_edits_change_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let a = server.competency(&alice, "a").await;
    let b = server.competency(&alice, "b").await;
    let c = server.competency(&alice, "c").await;
    let body = json!({
        "prerequisiteId": b,
        "graphRevision": 0,
        "requiredDimension": "APPLICATION",
        "recommendedLevel": 2,
    });
    assert_done(&server.post(&alice, &prerequisites(&a), body.clone()).await);
    let before = (server.snapshot().await, server.graph_snapshot().await);

    // The same request again, then other values with the old and the current revision.
    let reply = server.post(&alice, &prerequisites(&a), body).await;
    assert_error(&reply, StatusCode::CONFLICT, "duplicate");
    for revision in [0, 1] {
        let reply = server.require(&alice, &a, &b, revision).await;
        assert_error(&reply, StatusCode::CONFLICT, "duplicate");
    }

    for revision in [0, 2, 99] {
        // Stale wins over a cycle: the client has to look at the new graph first.
        for (competency, prerequisite) in [(&a, &c), (&b, &a), (&c, &c)] {
            let reply = server
                .require(&alice, competency, prerequisite, revision)
                .await;
            assert_error(&reply, StatusCode::CONFLICT, "conflict");
        }
        let reply = server.unrequire(&alice, &a, &b, revision).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );

    assert_done(&server.unrequire(&alice, &a, &b, 1).await);
    let before = (server.snapshot().await, server.graph_snapshot().await);
    for revision in [1, 2] {
        let reply = server.unrequire(&alice, &a, &b, revision).await;
        assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 2, "edges": []})
    );
}

// P11
#[tokio::test]
async fn of_two_simultaneous_edits_exactly_one_is_accepted() {
    let server = server().await;
    let alice = server.owner().await;
    for round in 0..20 {
        let a = server.competency(&alice, &format!("a{round}")).await;
        let b = server.competency(&alice, &format!("b{round}")).await;
        let (one, two) = tokio::join!(
            server.require(&alice, &a, &b, round),
            server.require(&alice, &b, &a, round),
        );
        let (loser, competency, prerequisite) = if one.status == StatusCode::NO_CONTENT {
            (two, &b, &a)
        } else {
            assert_done(&two);
            (one, &a, &b)
        };
        assert_error(&loser, StatusCode::CONFLICT, "conflict");

        let graph = server.graph(&alice).await;
        assert_eq!(graph["revision"], round + 1);
        let stored = graph["edges"].as_array().expect("edges");
        assert_eq!(i64::try_from(stored.len()), Ok(round + 1));
        assert!(stored.contains(&edge(prerequisite, competency)), "{graph}");

        // With the new revision the loser learns that it would close a cycle.
        let reply = server
            .require(&alice, competency, prerequisite, round + 1)
            .await;
        assert_error(&reply, StatusCode::CONFLICT, "cycle");
    }
}

// P10
#[tokio::test]
async fn another_users_graph_is_neither_shown_nor_changed() {
    let server = server().await;
    let alice = server.owner().await;
    let bob = server.second_user().await;
    let a_one = server.competency(&alice, "a-one").await;
    let a_two = server.competency(&alice, "a-two").await;
    let a_free = server.competency(&alice, "a-free").await;
    let b_one = server.competency(&bob, "b-one").await;
    let b_two = server.competency(&bob, "b-two").await;
    assert_done(&server.require(&alice, &a_one, &a_two, 0).await);
    assert_eq!(
        server.graph(&bob).await,
        json!({"revision": 0, "edges": []})
    );

    let before = (server.snapshot().await, server.graph_snapshot().await);
    let unknown = "0123456789abcdef".to_owned();
    // A matching and a stale revision must look the same: never 409.
    for revision in [0, 1, 7] {
        for (competency, prerequisite) in [
            (&a_one, &a_free),
            (&a_one, &a_two),
            (&a_two, &a_one),
            (&a_one, &a_one),
            (&a_one, &b_one),
            (&b_one, &a_one),
            (&unknown, &b_one),
            (&b_one, &unknown),
            (&unknown, &unknown),
        ] {
            let reply = server
                .require(&bob, competency, prerequisite, revision)
                .await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
        for (competency, prerequisite) in [(&a_one, &a_two), (&b_one, &b_two), (&unknown, &a_two)] {
            let reply = server
                .unrequire(&bob, competency, prerequisite, revision)
                .await;
            assert_error(&reply, StatusCode::NOT_FOUND, "not_found");
        }
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );

    // Each user has their own revision.
    assert_done(&server.require(&bob, &b_one, &b_two, 0).await);
    assert_eq!(
        server.graph(&bob).await,
        json!({"revision": 1, "edges": [edge(&b_one, &b_two)]})
    );
    assert_eq!(
        server.graph(&alice).await,
        json!({"revision": 1, "edges": [edge(&a_one, &a_two)]})
    );

    // The database itself refuses a cross-user edge.
    for owner in [&alice.user_id, &bob.user_id] {
        for (competency, prerequisite) in [(&a_free, &b_one), (&b_one, &a_free)] {
            let error = sqlx::query(
                "INSERT INTO competency_prerequisites \
                 (owner_id, competency_id, prerequisite_id, created_at) VALUES (?, ?, ?, 0)",
            )
            .bind(owner)
            .bind(competency)
            .bind(prerequisite)
            .execute(&server.pool)
            .await
            .expect_err("cross-user edge accepted");
            assert!(error.to_string().contains("FOREIGN KEY"), "{error}");
        }
    }
}

// P12
#[tokio::test]
async fn the_graph_needs_a_session_and_its_edits_the_csrf_token() {
    let server = server().await;
    let alice = server.owner().await;
    let a = server.competency(&alice, "a").await;
    let b = server.competency(&alice, "b").await;
    let c = server.competency(&alice, "c").await;
    assert_done(&server.require(&alice, &a, &b, 0).await);
    let before = (server.snapshot().await, server.graph_snapshot().await);

    let reply = server.send(Method::GET, GRAPH, &[], None).await;
    assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
    for (method, uri, body) in [
        (
            Method::POST,
            prerequisites(&a),
            Some(json!({"prerequisiteId": c, "graphRevision": 1})),
        ),
        (
            Method::DELETE,
            format!("{}/{b}?revision=1", prerequisites(&a)),
            None,
        ),
    ] {
        let reply = server.send(method.clone(), &uri, &[], body.clone()).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthenticated");
        for headers in [
            vec![("cookie", alice.cookie.as_str())],
            vec![("cookie", alice.cookie.as_str()), ("x-csrf-token", "wrong")],
        ] {
            let reply = server
                .send(method.clone(), &uri, &headers, body.clone())
                .await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    assert_eq!(
        (server.snapshot().await, server.graph_snapshot().await),
        before
    );
}

// P13, P17
#[tokio::test]
async fn prerequisites_survive_a_status_change_and_lock_nothing() {
    let server = server().await;
    let alice = server.owner().await;
    let a = server.competency(&alice, "a").await;
    let b = server.competency(&alice, "b").await;
    assert_done(&server.require(&alice, &a, &b, 0).await);
    let graph = server.graph(&alice).await;
    for id in [&a, &b] {
        for (revision, status) in [(1, "PAUSED"), (2, "ARCHIVED"), (3, "ACTIVE")] {
            let uri = format!("{COMPETENCIES}/{id}");
            let body = competency_update("renamed", status, revision);
            assert_done(&server.put(&alice, &uri, body).await);
            assert_eq!(server.graph(&alice).await, graph);
        }
    }

    let skill = server.skill(&alice, "Rust").await;
    assert_done(&server.link(&alice, &skill, &a).await);
    let body = json!({
        "title": "Kata",
        "mode": "PRACTICE",
        "durationMinutes": 25,
        "competencyIds": [a],
    });
    let exercise = server.create(&alice, "/api/v1/exercises", body).await;
    let body = json!({"exerciseId": exercise});
    server.create(&alice, "/api/v1/sessions", body).await;
    assert_eq!(server.graph(&alice).await, graph);
}
