//! Uploaded files: the bytes in the data directory, their metadata per owner in the database.
//! A module that uses attachments keeps its own link table; its foreign key protects the file.

mod api;
mod domain;
mod repository;
mod store;

pub(crate) use api::router;
pub(crate) use domain::extensions;
pub(crate) use repository::{record, release};
pub(crate) use store::Attachments;
