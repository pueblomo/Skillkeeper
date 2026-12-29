//! Uploaded files: the bytes in the data directory, their metadata per owner in the database.
//! A module that uses attachments keeps its own link table; its foreign key protects the file.

mod api;
mod domain;
mod links;
mod repository;
mod store;

pub(crate) use api::router;
pub(crate) use links::{FileList, Links};
pub(crate) use store::Attachments;
