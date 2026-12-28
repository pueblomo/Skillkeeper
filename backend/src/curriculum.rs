//! Skills, competencies, which competency belongs to which skill, and the rubric of a competency,
//! all per owner.

mod api;
mod domain;
mod repository;
mod rubric;

use axum::Router;
use sqlx::SqlitePool;

pub(crate) use domain::Dimension;
pub(crate) use rubric::rubric;

/// Owner-scoped routes: `identity::router` adds the session and CSRF check.
pub(crate) fn router(pool: SqlitePool) -> Router {
    api::router(pool.clone()).merge(rubric::router(pool))
}
