//! HTTP entry point for Skillkeeper. Skills and competencies live in `curriculum`,
//! exercises and practice sessions in `practice`.

mod curriculum;
mod database;
pub mod identity;
mod practice;
mod text;
mod web;

pub use database::open_database;
pub use identity::AuthSettings;

use axum::{
    Json, Router,
    http::{HeaderName, HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::{any, get},
};
use serde::Serialize;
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
}

async fn health() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(Health { status: "ok" }),
    )
}

/// Build the HTTP service. Only the compiled index and assets are served, not the data volume.
/// Missing frontend builds are a startup error instead of a misleading healthy deployment.
pub fn app(static_dir: &Path, auth: AuthSettings) -> io::Result<Router> {
    let index = static_dir.join("index.html");
    let metadata = index.metadata()?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frontend index must be a non-empty file",
        ));
    }

    let features = curriculum::router(auth.pool.clone()).merge(practice::router(auth.pool.clone()));
    Ok(Router::new()
        .route("/health", get(health))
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
