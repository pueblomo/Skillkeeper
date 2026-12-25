//! First-run setup, password sign-in, server-side sessions and the authenticated owner.

mod api;
mod domain;
mod repository;

pub use api::{AuthSettings, Owner, router, setup_required};
