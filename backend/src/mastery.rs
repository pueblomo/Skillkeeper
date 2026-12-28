//! Confirmed self-assessments per competency and dimension, all per owner. The current level is the
//! newest one, so nothing else can change it.

mod api;
mod domain;
mod repository;

pub(crate) use api::router;
