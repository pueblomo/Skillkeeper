use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use skillkeeper::{AuthSettings, Config, app, open_database};
use std::{fs, io, path::Path, path::PathBuf};
use tempfile::TempDir;
use tower::ServiceExt;

async fn build(static_dir: &Path, data: &TempDir) -> io::Result<Router> {
    let auth = AuthSettings {
        pool: open_database(data.path()).await.expect("database"),
        setup_token: None,
        secure_cookies: true,
    };
    app(static_dir, auth)
}

async fn fixture() -> (TempDir, Router) {
    let dir = tempfile::tempdir().expect("temporary static directory");
    fs::create_dir(dir.path().join("assets")).expect("asset directory");
    fs::write(dir.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    fs::write(dir.path().join("assets/app.js"), "export const app = true;").expect("asset");
    fs::write(dir.path().join("private.txt"), "private").expect("private file");
    let data = tempfile::tempdir_in(dir.path()).expect("data directory");
    let router = build(dir.path(), &data).await.expect("valid app");
    // `/health` reads the database, so it lives as long as `dir`.
    let _ = data.keep();
    (dir, router)
}

async fn request(router: Router, method: Method, uri: &str) -> Response {
    router
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("route response")
}

#[test]
fn configuration_defaults_and_validation() {
    let default = Config::new(None, None).expect("valid defaults");
    assert_eq!(default.bind.to_string(), "127.0.0.1:8080");
    assert_eq!(default.static_dir, PathBuf::from("../frontend/dist"));
    let custom = Config::new(Some("0.0.0.0:9000"), Some(PathBuf::from("/app/static")))
        .expect("custom config");
    assert_eq!(custom.bind.to_string(), "0.0.0.0:9000");
    assert_eq!(custom.static_dir, PathBuf::from("/app/static"));
    assert!(Config::new(Some("invalid"), None).is_err());
}

#[tokio::test]
async fn missing_or_empty_index_is_a_startup_error() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let data = tempfile::tempdir().expect("data directory");
    assert!(build(dir.path(), &data).await.is_err());
    fs::write(dir.path().join("index.html"), "").expect("empty index");
    assert!(build(dir.path(), &data).await.is_err());
    fs::remove_file(dir.path().join("index.html")).expect("remove index");
    fs::create_dir(dir.path().join("index.html")).expect("directory in place of index");
    assert!(build(dir.path(), &data).await.is_err());
}

#[tokio::test]
async fn health_returns_non_cacheable_json() {
    let (_dir, router) = fixture().await;
    let response = request(router, Method::GET, "/health").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        response.headers()[header::X_CONTENT_TYPE_OPTIONS],
        "nosniff"
    );
    let bytes = to_bytes(response.into_body(), 1024).await.expect("body");
    assert_eq!(bytes.as_ref(), br#"{"status":"ok"}"#);
}

#[tokio::test]
async fn serves_index_and_compiled_assets_with_security_headers() {
    let (_dir, router) = fixture().await;
    let index = request(router.clone(), Method::GET, "/").await;
    assert_eq!(index.status(), StatusCode::OK);
    assert!(
        index.headers()[header::CONTENT_TYPE]
            .to_str()
            .expect("mime")
            .starts_with("text/html")
    );
    assert!(
        index.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .expect("csp")
            .contains("frame-ancestors 'none'")
    );
    assert_eq!(index.headers()["referrer-policy"], "no-referrer");
    let body = to_bytes(index.into_body(), 1024).await.expect("index body");
    assert_eq!(body.as_ref(), b"<h1>Skillkeeper</h1>");

    let asset = request(router, Method::GET, "/assets/app.js").await;
    assert_eq!(asset.status(), StatusCode::OK);
    let body = to_bytes(asset.into_body(), 1024).await.expect("asset body");
    assert_eq!(body.as_ref(), b"export const app = true;");
}

#[tokio::test]
async fn unknown_paths_and_private_files_are_not_served() {
    let (_dir, router) = fixture().await;
    for path in [
        "/api/v1/unknown",
        "/private.txt",
        "/assets/missing.js",
        "/assets/%2e%2e/private.txt",
    ] {
        let response = request(router.clone(), Method::GET, path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
    let response = request(router, Method::POST, "/health").await;
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}
