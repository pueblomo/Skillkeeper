//! Exercises, the competencies they train, a snapshot of every revision, and practice sessions,
//! all per owner.

mod api;
mod domain;
mod repository;
mod session;

pub(crate) use domain::distinct;

use crate::attachments::Attachments;
use axum::Router;
use sqlx::SqlitePool;

/// Owner-scoped routes: `identity::router` adds the session and CSRF check.
pub(crate) fn router(pool: SqlitePool, attachments: Attachments) -> Router {
    api::router(pool.clone()).merge(session::router(pool, attachments))
}
