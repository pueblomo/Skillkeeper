use sqlx::{Result, SqlitePool};

pub struct User {
    pub id: String,
    pub username: String,
    pub password_hash: String,
}

pub struct NewSession<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub token_hash: &'a [u8],
    pub csrf_token: &'a str,
    pub created_at: i64,
    pub expires_at: i64,
}

pub struct LiveSession {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub csrf_token: String,
}

pub async fn has_users(pool: &SqlitePool) -> Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(pool)
        .await
}

/// Insert only while the table is empty, in one statement so concurrent setups cannot both win.
pub async fn create_first_user(pool: &SqlitePool, user: &User, now: i64) -> Result<bool> {
    let done = sqlx::query(
        "INSERT INTO users (id, username, password_hash, created_at) \
         SELECT ?, ?, ?, ? WHERE NOT EXISTS (SELECT 1 FROM users)",
    )
    .bind(&user.id)
    .bind(&user.username)
    .bind(&user.password_hash)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn find_user(pool: &SqlitePool, username: &str) -> Result<Option<User>> {
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT id, username, password_hash FROM users WHERE username = ?")
            .bind(username)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(id, username, password_hash)| User {
        id,
        username,
        password_hash,
    }))
}

/// Also drops every expired session, so the table does not grow without bound.
pub async fn create_session(pool: &SqlitePool, session: &NewSession<'_>) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(session.created_at)
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, csrf_token, created_at, expires_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(session.id)
    .bind(session.user_id)
    .bind(session.token_hash)
    .bind(session.csrf_token)
    .bind(session.created_at)
    .bind(session.expires_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_session(
    pool: &SqlitePool,
    token_hash: &[u8],
    now: i64,
) -> Result<Option<LiveSession>> {
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT s.id, s.user_id, u.username, s.csrf_token \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = ? AND s.expires_at > ?",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, user_id, username, csrf_token)| LiveSession {
        id,
        user_id,
        username,
        csrf_token,
    }))
}

/// `(id, created_at, expires_at)` of the owner's unexpired sessions.
pub async fn list_sessions(
    pool: &SqlitePool,
    user_id: &str,
    now: i64,
) -> Result<Vec<(String, i64, i64)>> {
    sqlx::query_as(
        "SELECT id, created_at, expires_at FROM sessions \
         WHERE user_id = ? AND expires_at > ? ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(now)
    .fetch_all(pool)
    .await
}

/// False when the owner has no such session, including when it belongs to someone else.
pub async fn delete_session(pool: &SqlitePool, id: &str, user_id: &str) -> Result<bool> {
    let done = sqlx::query("DELETE FROM sessions WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}
