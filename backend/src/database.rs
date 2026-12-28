use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{error::Error, fs, path::Path, time::Duration};

/// Begins a transaction that takes the write lock before its first read, so no other edit can pass
/// the same checks.
pub(crate) const LOCK: &str = "BEGIN IMMEDIATE";

/// Open `skillkeeper.db` in the data directory, creating both if needed, and migrate it.
pub async fn open_database(data_dir: &Path) -> Result<SqlitePool, Box<dyn Error + Send + Sync>> {
    fs::create_dir_all(data_dir)?;
    let options = SqliteConnectOptions::new()
        .filename(data_dir.join("skillkeeper.db"))
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
