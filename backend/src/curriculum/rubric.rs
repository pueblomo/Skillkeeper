//! The criteria of a competency, per dimension and level. Every save replaces them all.

mod api;
mod repository;

pub(super) use api::router;
pub(crate) use repository::rubric;
