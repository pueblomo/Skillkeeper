//! The files in `attachments/` beside the database. A path is only ever made from a random id.

use super::domain::{self, HEAD_BYTES};
use crate::{
    text,
    web::{ApiError, INVALID, internal, random_hex},
};
use axum::{
    body::{Body, HttpBody},
    http::StatusCode,
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::{fs, future::poll_fn, io, path::PathBuf, pin::Pin, sync::Arc, time::Duration};
use tokio::{io::AsyncWriteExt, time::timeout};

const IDLE: Duration = Duration::from_secs(60);

const UNSUPPORTED: ApiError = ApiError(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_type");
const TOO_LARGE: ApiError = ApiError(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
const TIMEOUT: ApiError = ApiError(StatusCode::REQUEST_TIMEOUT, "upload_timeout");

#[derive(Clone)]
pub(crate) struct Attachments {
    pub(crate) pool: SqlitePool,
    pub(crate) max_bytes: u64,
    directory: Arc<PathBuf>,
    /// How long an upload may send nothing.
    idle: Duration,
}

/// A complete file. It is deleted again when this is dropped without `keep`.
pub(crate) struct Upload {
    pub(crate) id: String,
    pub(super) name: String,
    pub(super) media_type: &'static str,
    pub(super) byte_size: u64,
    pub(super) sha256: String,
    file: Unfinished,
}

impl Upload {
    /// To be called once the database has the attachment.
    pub(crate) fn keep(mut self) {
        self.file.0 = None;
    }
}

/// Deletes the file at its path when dropped, so a cancelled request cleans up too.
struct Unfinished(Option<PathBuf>);

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(path) = self.0.take()
            && let Err(error) = fs::remove_file(path)
        {
            eprintln!("Could not delete a refused upload: {error}");
        }
    }
}

impl Attachments {
    /// Creates the directory if needed and deletes what a crash left half-written. A complete file
    /// is never deleted here, even without a row: the database may be an older, restored one.
    pub(crate) fn open(pool: SqlitePool, max_bytes: u64) -> io::Result<Self> {
        let directory = pool
            .connect_options()
            .get_filename()
            .with_file_name("attachments");
        fs::create_dir_all(&directory)?;
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "part")
            {
                fs::remove_file(path)?;
            }
        }
        Ok(Self {
            pool,
            max_bytes,
            directory: Arc::new(directory),
            idle: IDLE,
        })
    }

    pub(super) fn path(&self, id: &str) -> PathBuf {
        self.directory.join(id)
    }

    /// Streams the body to disk. Whatever fails, no file stays behind.
    pub(crate) async fn receive(&self, name: &str, mut body: Body) -> Result<Upload, ApiError> {
        let name = text::name(name)
            .filter(|name| !name.contains(['/', '\\']))
            .ok_or(INVALID)?;
        let media_type = domain::media_type(name).ok_or(UNSUPPORTED)?;
        // The `Content-Length`, if the request has one.
        if body.size_hint().lower() > self.max_bytes {
            return Err(TOO_LARGE);
        }

        let id = random_hex::<16>()?;
        let part = self.path(&format!("{id}.part"));
        // Creating and renaming block shortly on purpose: a request cancelled while another thread
        // does it could leave a file that nobody deletes.
        let created = fs::File::create_new(&part).map_err(internal)?;
        let mut unfinished = Unfinished(Some(part.clone()));
        let mut file = tokio::fs::File::from_std(created);
        let mut byte_size = 0;
        let mut hash = Sha256::new();
        let mut head = Vec::with_capacity(HEAD_BYTES);
        loop {
            let next = poll_fn(|context| Pin::new(&mut body).poll_frame(context));
            let Some(frame) = timeout(self.idle, next).await.map_err(|_| TIMEOUT)? else {
                break;
            };
            // An error here is a broken request, not a failure of the server.
            let Ok(chunk) = frame.map_err(|_| INVALID)?.into_data() else {
                continue;
            };
            byte_size += chunk.len() as u64;
            if byte_size > self.max_bytes {
                return Err(TOO_LARGE);
            }
            if !domain::valid_part(media_type, &chunk) {
                return Err(UNSUPPORTED);
            }
            head.extend(chunk.iter().take(HEAD_BYTES - head.len()));
            hash.update(&chunk);
            file.write_all(&chunk).await.map_err(internal)?;
        }
        if byte_size == 0 {
            return Err(INVALID);
        }
        if !domain::matches(media_type, &head) {
            return Err(UNSUPPORTED);
        }

        // `sync_all` alone would hide a failed write.
        file.flush().await.map_err(internal)?;
        file.sync_all().await.map_err(internal)?;
        let path = self.path(&id);
        fs::rename(&part, &path).map_err(internal)?;
        unfinished.0 = Some(path);
        let directory = tokio::fs::File::open(self.directory.as_path())
            .await
            .map_err(internal)?;
        directory.sync_all().await.map_err(internal)?;
        Ok(Upload {
            id,
            name: name.to_owned(),
            media_type,
            byte_size,
            sha256: hash
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            file: unfinished,
        })
    }

    /// For an attachment the database no longer has. A failure only wastes space.
    pub(crate) async fn remove(&self, id: &str) {
        if let Err(error) = tokio::fs::remove_file(self.path(id)).await {
            eprintln!("Could not delete the file of attachment {id}: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Attachments;
    use crate::open_database;
    use axum::{Router, body::Body, extract::State, routing::post};
    use std::{error::Error, fs, time::Duration};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    #[tokio::test]
    async fn a_stalled_upload_times_out_and_leaves_no_file() -> Result<(), Box<dyn Error>> {
        let data = tempfile::tempdir()?;
        let pool = open_database(data.path())
            .await
            .map_err(|error| error.to_string())?;
        let mut attachments = Attachments::open(pool, 1000)?;
        attachments.idle = Duration::from_millis(10);
        let receive = |State(store): State<Attachments>, body: Body| async move {
            store.receive("a.txt", body).await.map(|_| ())
        };
        let router = Router::new()
            .route("/", post(receive))
            .with_state(attachments);
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let mut client = TcpStream::connect(listener.local_addr()?).await?;
        tokio::spawn(async move { axum::serve(listener, router).await });

        client
            .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 10\r\n\r\nhalf")
            .await?;
        let mut response = String::new();
        client.read_to_string(&mut response).await?;
        assert!(response.starts_with("HTTP/1.1 408"), "{response}");
        assert!(response.ends_with(r#"{"error":"upload_timeout"}"#));
        assert_eq!(fs::read_dir(data.path().join("attachments"))?.count(), 0);
        Ok(())
    }
}
