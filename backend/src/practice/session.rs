//! Practice sessions. `sessions` in `identity` are sign-ins.

mod api;
mod evidence;
mod repository;

use crate::attachments::Attachments;
use axum::Router;
use sqlx::SqlitePool;

pub(super) fn router(pool: SqlitePool, attachments: Attachments) -> Router {
    api::router(pool).merge(evidence::router(attachments))
}
