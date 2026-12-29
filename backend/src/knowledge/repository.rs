//! Every query is scoped by `owner_id`. Each transaction writes first, so it waits for the lock
//! instead of failing after a read.

use crate::attachments::Links;
use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub source: String,
    pub body: String,
    pub status: String,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[sqlx(skip)]
    pub tags: Vec<String>,
    #[sqlx(skip)]
    pub competency_ids: Vec<String>,
    pub file_count: i64,
}

pub struct Fields<'a> {
    pub title: &'a str,
    pub source: &'a str,
    pub body: &'a str,
    pub status: &'static str,
    pub tags: &'a [&'a str],
    pub competency_ids: &'a [String],
}

/// The files' link table. An item or an attachment the owner does not have fails with a foreign key
/// violation.
pub const FILES: Links = Links {
    // Oldest first.
    list: "SELECT a.id, a.name, a.media_type, a.byte_size, a.created_at \
        FROM knowledge_item_files f JOIN attachments a \
        ON a.owner_id = f.owner_id AND a.id = f.attachment_id \
        WHERE f.owner_id = ? AND f.item_id = ? ORDER BY a.created_at, a.id",
    insert: "INSERT INTO knowledge_item_files (owner_id, item_id, attachment_id) \
        VALUES (?, ?, ?)",
    delete: "DELETE FROM knowledge_item_files \
        WHERE owner_id = ? AND item_id = ? AND attachment_id = ?",
};

/// Newest first.
// shortcut: every item with its body in one answer; paginate with search and filters (issue #13).
pub async fn items(pool: &SqlitePool, owner_id: &str) -> Result<Vec<Item>> {
    // Items first: after an edit in between, the old revision makes the next save a conflict.
    let mut items: Vec<Item> = sqlx::query_as(
        "SELECT id, kind, title, source, body, status, revision, created_at, updated_at, \
         (SELECT COUNT(*) FROM knowledge_item_files f \
         WHERE f.owner_id = i.owner_id AND f.item_id = i.id) AS file_count \
         FROM knowledge_items i WHERE owner_id = ? ORDER BY created_at DESC, rowid DESC",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    let tags: Vec<(String, String)> = sqlx::query_as(
        "SELECT item_id, tag FROM knowledge_item_tags WHERE owner_id = ? ORDER BY tag",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT item_id, competency_id FROM knowledge_item_competencies WHERE owner_id = ? \
         ORDER BY competency_id",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    let of = |pairs: &[(String, String)], id: &str| {
        pairs
            .iter()
            .filter(|(item_id, _)| item_id == id)
            .map(|(_, value)| value.clone())
            .collect()
    };
    for item in &mut items {
        item.tags = of(&tags, &item.id);
        item.competency_ids = of(&links, &item.id);
    }
    Ok(items)
}

/// The kind of the owner's item, or `None` if the owner has no such item.
pub async fn kind(pool: &SqlitePool, owner_id: &str, id: &str) -> Result<Option<String>> {
    sqlx::query_scalar("SELECT kind FROM knowledge_items WHERE id = ? AND owner_id = ?")
        .bind(id)
        .bind(owner_id)
        .fetch_optional(pool)
        .await
}

/// A competency the owner does not have fails with a foreign key violation and writes nothing.
pub async fn create(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    kind: &str,
    fields: &Fields<'_>,
    now: i64,
) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO knowledge_items (id, owner_id, kind, title, source, body, status, \
         created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(kind)
    .bind(fields.title)
    .bind(fields.source)
    .bind(fields.body)
    .bind(fields.status)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    links(&mut transaction, owner_id, id, fields).await?;
    transaction.commit().await
}

/// Replaces all fields, tags and links. `false` if the revision is no longer current.
pub async fn update(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &Fields<'_>,
    revision: i64,
    now: i64,
) -> Result<bool> {
    let mut transaction = pool.begin().await?;
    let done = sqlx::query(
        "UPDATE knowledge_items SET title = ?, source = ?, body = ?, status = ?, updated_at = ?, \
         revision = revision + 1 WHERE id = ? AND owner_id = ? AND revision = ?",
    )
    .bind(fields.title)
    .bind(fields.source)
    .bind(fields.body)
    .bind(fields.status)
    .bind(now)
    .bind(id)
    .bind(owner_id)
    .bind(revision)
    .execute(&mut *transaction)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(false);
    }
    for delete in [
        "DELETE FROM knowledge_item_tags WHERE owner_id = ? AND item_id = ?",
        "DELETE FROM knowledge_item_competencies WHERE owner_id = ? AND item_id = ?",
    ] {
        sqlx::query(delete)
            .bind(owner_id)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
    }
    links(&mut transaction, owner_id, id, fields).await?;
    transaction.commit().await?;
    Ok(true)
}

async fn links(
    transaction: &mut SqliteConnection,
    owner_id: &str,
    id: &str,
    fields: &Fields<'_>,
) -> Result<()> {
    for tag in fields.tags {
        sqlx::query("INSERT INTO knowledge_item_tags (owner_id, item_id, tag) VALUES (?, ?, ?)")
            .bind(owner_id)
            .bind(id)
            .bind(tag)
            .execute(&mut *transaction)
            .await?;
    }
    for competency_id in fields.competency_ids {
        sqlx::query(
            "INSERT INTO knowledge_item_competencies (owner_id, item_id, competency_id) \
             VALUES (?, ?, ?)",
        )
        .bind(owner_id)
        .bind(id)
        .bind(competency_id)
        .execute(&mut *transaction)
        .await?;
    }
    Ok(())
}
