//! HTTP entry point for Skillkeeper. Skills and competencies live in `curriculum`,
//! exercises and practice sessions in `practice`, confirmed assessments in `mastery`, uploaded files
//! in `attachments`, links, books, notes and
//! questions in `knowledge`, delivery of domain events in `outbox`.

mod attachments;
mod curriculum;
mod database;
pub mod identity;
mod knowledge;
mod mastery;
pub mod outbox;
mod practice;
mod text;
mod web;

pub use database::open_database;
pub use identity::AuthSettings;

use attachments::Attachments;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderName, HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::{any, get},
};
use serde::Serialize;
use sqlx::SqlitePool;
use std::{
    io,
    net::{AddrParseError, SocketAddr},
    path::{Path, PathBuf},
};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

pub const DEFAULT_BIND: &str = "127.0.0.1:8080";
pub const DEFAULT_STATIC_DIR: &str = "../frontend/dist";
pub const DEFAULT_DATA_DIR: &str = "../data";
pub const DEFAULT_MAX_UPLOAD_MB: u64 = 25;

/// The bind address is loopback-only unless explicitly configured otherwise.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub bind: SocketAddr,
    pub static_dir: PathBuf,
}

impl Config {
    pub fn new(bind: Option<&str>, static_dir: Option<PathBuf>) -> Result<Self, AddrParseError> {
        Ok(Self {
            bind: bind.unwrap_or(DEFAULT_BIND).parse()?,
            static_dir: static_dir.unwrap_or_else(|| PathBuf::from(DEFAULT_STATIC_DIR)),
        })
    }
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    /// Event deliveries given up: a total only, the route needs no sign-in.
    #[serde(rename = "failedEvents", skip_serializing_if = "Option::is_none")]
    failed_events: Option<i64>,
}

/// Always 200: a failed delivery must not restart the container.
async fn health(State(pool): State<SqlitePool>) -> impl IntoResponse {
    let (status, failed_events) = match outbox::failed(&pool).await {
        Ok(count) => ("ok", (count > 0).then_some(count)),
        Err(error) => {
            eprintln!("Health check failed: {error}");
            ("degraded", None)
        }
    };
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(Health {
            status,
            failed_events,
        }),
    )
}

/// [`app_with_uploads`] with the default upload limit.
pub fn app(static_dir: &Path, auth: AuthSettings) -> io::Result<Router> {
    app_with_uploads(static_dir, auth, DEFAULT_MAX_UPLOAD_MB)
}

/// Build the HTTP service. Only the compiled index and assets are served as static files, not the
/// data volume.
/// Missing frontend builds are a startup error instead of a misleading healthy deployment.
pub fn app_with_uploads(
    static_dir: &Path,
    auth: AuthSettings,
    max_upload_mb: u64,
) -> io::Result<Router> {
    let index = static_dir.join("index.html");
    let metadata = index.metadata()?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frontend index must be a non-empty file",
        ));
    }

    let attachments = Attachments::open(auth.pool.clone(), max_upload_mb * 1024 * 1024)?;
    let features = curriculum::router(auth.pool.clone())
        .merge(practice::router(auth.pool.clone(), attachments.clone()))
        .merge(mastery::router(auth.pool.clone()))
        .merge(knowledge::router(auth.pool.clone(), attachments.clone()))
        .merge(attachments::router(attachments));
    Ok(Router::new()
        .route("/health", get(health).with_state(auth.pool.clone()))
        .route_service("/", ServeFile::new(index))
        .nest_service("/assets", ServeDir::new(static_dir.join("assets")))
        .nest("/api/v1", identity::router(auth, features))
        // `nest` does not cover the bare trailing slash, so it needs its own `no-store`.
        .route(
            "/api/v1/",
            any(|| async { (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")]) }),
        )
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'self'",
            ),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("no-referrer"),
        )))
}
