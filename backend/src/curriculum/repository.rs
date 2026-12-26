//! Every query is scoped by `owner_id`.

use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub target_description: String,
    pub priority: String,
    pub status: String,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[sqlx(skip)]
    pub competency_ids: Vec<String>,
}

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Competency {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub kind: String,
    pub status: String,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct SkillFields<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub target_description: &'a str,
    pub priority: &'static str,
}

pub struct CompetencyFields<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub kind: &'static str,
}

pub enum Update {
    Done,
    /// The owner has the item, at another revision.
    Stale,
    Missing,
}

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub competency_id: String,
    pub prerequisite_id: String,
    pub required_dimension: Option<String>,
    pub recommended_level: Option<i64>,
}

#[derive(Serialize)]
pub struct Graph {
    pub revision: i64,
    pub edges: Vec<Edge>,
}

pub struct NewEdge<'a> {
    pub competency_id: &'a str,
    pub prerequisite_id: &'a str,
    pub required_dimension: Option<&'static str>,
    pub recommended_level: Option<i64>,
}

pub enum GraphEdit {
    Done,
    /// The owner lacks one of the competencies, or the edge to remove.
    Missing,
    Duplicate,
    /// The graph is at another revision.
    Stale,
    Cycle,
}

/// `filter` is a status or `ALL`.
pub async fn skills(pool: &SqlitePool, owner_id: &str, filter: &str) -> Result<Vec<Skill>> {
    let mut skills: Vec<Skill> = sqlx::query_as(
        "SELECT id, name, description, target_description, priority, status, revision, \
         created_at, updated_at FROM skills WHERE owner_id = ?1 AND (?2 = 'ALL' OR status = ?2) \
         ORDER BY CASE priority WHEN 'HIGH' THEN 0 WHEN 'NORMAL' THEN 1 ELSE 2 END, name, id",
    )
    .bind(owner_id)
    .bind(filter)
    .fetch_all(pool)
    .await?;
    let memberships: Vec<(String, String)> = sqlx::query_as(
        "SELECT skill_id, competency_id FROM skill_memberships WHERE owner_id = ? \
         ORDER BY created_at, competency_id",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    for skill in &mut skills {
        skill.competency_ids = memberships
            .iter()
            .filter(|(skill_id, _)| *skill_id == skill.id)
            .map(|(_, competency_id)| competency_id.clone())
            .collect();
    }
    Ok(skills)
}

pub async fn competencies(
    pool: &SqlitePool,
    owner_id: &str,
    filter: &str,
) -> Result<Vec<Competency>> {
    sqlx::query_as(
        "SELECT id, name, description, type, status, revision, created_at, updated_at \
         FROM competencies WHERE owner_id = ?1 AND (?2 = 'ALL' OR status = ?2) ORDER BY name, id",
    )
    .bind(owner_id)
    .bind(filter)
    .fetch_all(pool)
    .await
}

pub async fn create_skill(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &SkillFields<'_>,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO skills (id, owner_id, name, description, target_description, priority, \
         status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'ACTIVE', ?7, ?7)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(fields.name)
    .bind(fields.description)
    .bind(fields.target_description)
    .bind(fields.priority)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn create_competency(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &CompetencyFields<'_>,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO competencies (id, owner_id, name, description, type, status, created_at, \
         updated_at) VALUES (?1, ?2, ?3, ?4, ?5, 'ACTIVE', ?6, ?6)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(fields.name)
    .bind(fields.description)
    .bind(fields.kind)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_skill(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &SkillFields<'_>,
    status: &str,
    revision: i64,
    now: i64,
) -> Result<Update> {
    let done = sqlx::query(
        "UPDATE skills SET name = ?, description = ?, target_description = ?, priority = ?, \
         status = ?, updated_at = ?, revision = revision + 1 \
         WHERE id = ? AND owner_id = ? AND revision = ?",
    )
    .bind(fields.name)
    .bind(fields.description)
    .bind(fields.target_description)
    .bind(fields.priority)
    .bind(status)
    .bind(now)
    .bind(id)
    .bind(owner_id)
    .bind(revision)
    .execute(pool)
    .await?;
    if done.rows_affected() == 1 {
        return Ok(Update::Done);
    }
    let exists =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM skills WHERE id = ? AND owner_id = ?)")
            .bind(id)
            .bind(owner_id)
            .fetch_one(pool)
            .await?;
    Ok(if exists {
        Update::Stale
    } else {
        Update::Missing
    })
}

pub async fn update_competency(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &CompetencyFields<'_>,
    status: &str,
    revision: i64,
    now: i64,
) -> Result<Update> {
    let done = sqlx::query(
        "UPDATE competencies SET name = ?, description = ?, type = ?, status = ?, updated_at = ?, \
         revision = revision + 1 WHERE id = ? AND owner_id = ? AND revision = ?",
    )
    .bind(fields.name)
    .bind(fields.description)
    .bind(fields.kind)
    .bind(status)
    .bind(now)
    .bind(id)
    .bind(owner_id)
    .bind(revision)
    .execute(pool)
    .await?;
    if done.rows_affected() == 1 {
        return Ok(Update::Done);
    }
    let exists = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM competencies WHERE id = ? AND owner_id = ?)",
    )
    .bind(id)
    .bind(owner_id)
    .fetch_one(pool)
    .await?;
    Ok(if exists {
        Update::Stale
    } else {
        Update::Missing
    })
}

/// False when the owner lacks either item. Selecting both by owner keeps another user's existing
/// pair from answering with a unique violation.
pub async fn link(
    pool: &SqlitePool,
    owner_id: &str,
    skill_id: &str,
    competency_id: &str,
    now: i64,
) -> Result<bool> {
    let done = sqlx::query(
        "INSERT INTO skill_memberships (owner_id, skill_id, competency_id, created_at) \
         SELECT s.owner_id, s.id, c.id, ? FROM skills s \
         JOIN competencies c ON c.owner_id = s.owner_id \
         WHERE s.owner_id = ? AND s.id = ? AND c.id = ?",
    )
    .bind(now)
    .bind(owner_id)
    .bind(skill_id)
    .bind(competency_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn unlink(
    pool: &SqlitePool,
    owner_id: &str,
    skill_id: &str,
    competency_id: &str,
) -> Result<bool> {
    let done = sqlx::query(
        "DELETE FROM skill_memberships WHERE owner_id = ? AND skill_id = ? AND competency_id = ?",
    )
    .bind(owner_id)
    .bind(skill_id)
    .bind(competency_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Takes the write lock before the first read, so no other edit can pass the same checks.
const LOCK: &str = "BEGIN IMMEDIATE";

async fn graph_revision(connection: &mut SqliteConnection, owner_id: &str) -> Result<i64> {
    let revision = sqlx::query_scalar("SELECT revision FROM curriculum_graphs WHERE owner_id = ?")
        .bind(owner_id)
        .fetch_optional(connection)
        .await?;
    Ok(revision.unwrap_or(0))
}

async fn raise_graph_revision(connection: &mut SqliteConnection, owner_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO curriculum_graphs (owner_id, revision) VALUES (?, 1) \
         ON CONFLICT (owner_id) DO UPDATE SET revision = revision + 1",
    )
    .bind(owner_id)
    .execute(connection)
    .await?;
    Ok(())
}

async fn edge_exists(
    connection: &mut SqliteConnection,
    owner_id: &str,
    competency_id: &str,
    prerequisite_id: &str,
) -> Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM competency_prerequisites \
         WHERE owner_id = ? AND competency_id = ? AND prerequisite_id = ?)",
    )
    .bind(owner_id)
    .bind(competency_id)
    .bind(prerequisite_id)
    .fetch_one(connection)
    .await
}

/// One transaction, so the revision belongs to the edges.
pub async fn graph(pool: &SqlitePool, owner_id: &str) -> Result<Graph> {
    let mut transaction = pool.begin().await?;
    let revision = graph_revision(&mut transaction, owner_id).await?;
    let edges = sqlx::query_as(
        "SELECT competency_id, prerequisite_id, required_dimension, recommended_level \
         FROM competency_prerequisites WHERE owner_id = ? \
         ORDER BY created_at, competency_id, prerequisite_id",
    )
    .bind(owner_id)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Graph { revision, edges })
}

pub async fn add_prerequisite(
    pool: &SqlitePool,
    owner_id: &str,
    edge: &NewEdge<'_>,
    revision: i64,
    now: i64,
) -> Result<GraphEdit> {
    let mut transaction = pool.begin_with(LOCK).await?;
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM competencies WHERE owner_id = ?1 AND id = ?2) \
         AND EXISTS (SELECT 1 FROM competencies WHERE owner_id = ?1 AND id = ?3)",
    )
    .bind(owner_id)
    .bind(edge.competency_id)
    .bind(edge.prerequisite_id)
    .fetch_one(&mut *transaction)
    .await?;
    if !owned {
        return Ok(GraphEdit::Missing);
    }
    if edge_exists(
        &mut transaction,
        owner_id,
        edge.competency_id,
        edge.prerequisite_id,
    )
    .await?
    {
        return Ok(GraphEdit::Duplicate);
    }
    if graph_revision(&mut transaction, owner_id).await? != revision {
        return Ok(GraphEdit::Stale);
    }
    // Everything the prerequisite needs, itself included. UNION drops repeats, so it always ends.
    let cycle: bool = sqlx::query_scalar(
        "WITH RECURSIVE needed(id) AS (SELECT ?2 UNION \
         SELECT p.prerequisite_id FROM competency_prerequisites p \
         JOIN needed ON p.competency_id = needed.id WHERE p.owner_id = ?1) \
         SELECT EXISTS (SELECT 1 FROM needed WHERE id = ?3)",
    )
    .bind(owner_id)
    .bind(edge.prerequisite_id)
    .bind(edge.competency_id)
    .fetch_one(&mut *transaction)
    .await?;
    if cycle {
        return Ok(GraphEdit::Cycle);
    }
    sqlx::query(
        "INSERT INTO competency_prerequisites (owner_id, competency_id, prerequisite_id, \
         required_dimension, recommended_level, created_at) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(owner_id)
    .bind(edge.competency_id)
    .bind(edge.prerequisite_id)
    .bind(edge.required_dimension)
    .bind(edge.recommended_level)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    raise_graph_revision(&mut transaction, owner_id).await?;
    transaction.commit().await?;
    Ok(GraphEdit::Done)
}

pub async fn remove_prerequisite(
    pool: &SqlitePool,
    owner_id: &str,
    competency_id: &str,
    prerequisite_id: &str,
    revision: i64,
) -> Result<GraphEdit> {
    let mut transaction = pool.begin_with(LOCK).await?;
    if !edge_exists(&mut transaction, owner_id, competency_id, prerequisite_id).await? {
        return Ok(GraphEdit::Missing);
    }
    if graph_revision(&mut transaction, owner_id).await? != revision {
        return Ok(GraphEdit::Stale);
    }
    sqlx::query(
        "DELETE FROM competency_prerequisites \
         WHERE owner_id = ? AND competency_id = ? AND prerequisite_id = ?",
    )
    .bind(owner_id)
    .bind(competency_id)
    .bind(prerequisite_id)
    .execute(&mut *transaction)
    .await?;
    raise_graph_revision(&mut transaction, owner_id).await?;
    transaction.commit().await?;
    Ok(GraphEdit::Done)
}
