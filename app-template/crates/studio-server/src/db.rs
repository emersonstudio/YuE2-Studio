//! SQLite persistence layer with WAL mode and numbered migrations.

use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use studio_core::StudioSettings;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        CreateItemRequest, CreateJournalRequest, ItemStatus, JournalEntry, ListItemsQuery,
        UpdateItemRequest, WorkspaceItem,
    },
};

/// Maximum number of recent journal rows retained in SQLite.
pub const JOURNAL_MAX_ENTRIES: i64 = 500;

const MIGRATIONS: &[(i64, &str)] = &[(
    1,
    r#"
    CREATE TABLE IF NOT EXISTS workspace_items (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        summary TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'draft',
        tags_json TEXT NOT NULL DEFAULT '[]',
        metadata_json TEXT NOT NULL DEFAULT '{}',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE INDEX IF NOT EXISTS idx_workspace_items_status
        ON workspace_items(status);

    CREATE INDEX IF NOT EXISTS idx_workspace_items_updated
        ON workspace_items(updated_at DESC);

    CREATE TABLE IF NOT EXISTS app_settings (
        key TEXT PRIMARY KEY,
        value_json TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS journal_entries (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at TEXT NOT NULL,
        source TEXT NOT NULL,
        tone TEXT NOT NULL DEFAULT 'info',
        action TEXT NOT NULL DEFAULT '',
        target TEXT NOT NULL DEFAULT '',
        text TEXT NOT NULL DEFAULT ''
    );
    "#,
)];

#[derive(Clone)]
pub struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    /// Open or create the SQLite database at `db_path` and apply pending migrations.
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("create database directory {}", parent.display()))?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("open SQLite database {}", db_path.display()))?;
        Self::init(conn)
    }

    /// Open an isolated in-memory SQLite database (useful for unit tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("open in-memory SQLite database")?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );
            "#,
        )
        .context("initialize SQLite pragmas and schema_migrations")?;

        for &(version, sql) in MIGRATIONS {
            let applied: Option<i64> = conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .optional()?;

            if applied.is_none() {
                conn.execute_batch(sql)
                    .with_context(|| format!("apply migration v{version}"))?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    params![version, Utc::now().to_rfc3339()],
                )?;
            }
        }

        Ok(Self {
            connection: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn is_healthy(&self) -> bool {
        let Ok(conn) = self.connection.lock() else {
            return false;
        };
        conn.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .is_ok()
    }

    pub fn list_items(&self, query: &ListItemsQuery) -> Result<Vec<WorkspaceItem>, AppError> {
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let limit = query.limit.unwrap_or(200).min(1000) as i64;
        let search_pattern = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s.to_lowercase()));
        let status_filter = query.status.map(|s| s.as_str().to_string());

        let mut stmt = conn.prepare(
            r#"
            SELECT id, title, summary, status, tags_json, metadata_json, created_at, updated_at
            FROM workspace_items
            WHERE (?1 IS NULL OR status = ?1)
              AND (?2 IS NULL OR lower(title) LIKE ?2 OR lower(summary) LIKE ?2 OR lower(tags_json) LIKE ?2)
            ORDER BY updated_at DESC, id DESC
            LIMIT ?3
            "#,
        )?;

        let rows = stmt.query_map(params![status_filter, search_pattern, limit], map_item_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_item(&self, id: &str) -> Result<WorkspaceItem, AppError> {
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            r#"
            SELECT id, title, summary, status, tags_json, metadata_json, created_at, updated_at
            FROM workspace_items
            WHERE id = ?1
            "#,
            params![id],
            map_item_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("Item '{id}' was not found.")))
    }

    pub fn create_item(&self, input: CreateItemRequest) -> Result<WorkspaceItem, AppError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::BadRequest("Item title cannot be empty.".into()));
        }

        let now = Utc::now().to_rfc3339();
        let id = Uuid::now_v7().to_string();
        let tags = normalize_tags(input.tags);
        let tags_json = serde_json::to_string(&tags).map_err(|e| AppError::Internal(e.into()))?;
        let metadata_json =
            serde_json::to_string(&input.metadata).map_err(|e| AppError::Internal(e.into()))?;

        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            r#"
            INSERT INTO workspace_items (id, title, summary, status, tags_json, metadata_json, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                id,
                title,
                input.summary.trim(),
                input.status.as_str(),
                tags_json,
                metadata_json,
                now,
                now
            ],
        )?;

        Ok(WorkspaceItem {
            id,
            title,
            summary: input.summary.trim().to_string(),
            status: input.status,
            tags,
            metadata: input.metadata,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn update_item(
        &self,
        id: &str,
        patch: UpdateItemRequest,
    ) -> Result<WorkspaceItem, AppError> {
        let mut existing = self.get_item(id)?;

        if let Some(title) = patch.title {
            let trimmed = title.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Item title cannot be empty.".into()));
            }
            existing.title = trimmed;
        }
        if let Some(summary) = patch.summary {
            existing.summary = summary.trim().to_string();
        }
        if let Some(status) = patch.status {
            existing.status = status;
        }
        if let Some(tags) = patch.tags {
            existing.tags = normalize_tags(tags);
        }
        if let Some(metadata) = patch.metadata {
            existing.metadata = metadata;
        }
        existing.updated_at = Utc::now().to_rfc3339();

        let tags_json =
            serde_json::to_string(&existing.tags).map_err(|e| AppError::Internal(e.into()))?;
        let metadata_json =
            serde_json::to_string(&existing.metadata).map_err(|e| AppError::Internal(e.into()))?;

        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            r#"
            UPDATE workspace_items
            SET title = ?2, summary = ?3, status = ?4, tags_json = ?5, metadata_json = ?6, updated_at = ?7
            WHERE id = ?1
            "#,
            params![
                existing.id,
                existing.title,
                existing.summary,
                existing.status.as_str(),
                tags_json,
                metadata_json,
                existing.updated_at
            ],
        )?;

        Ok(existing)
    }

    pub fn delete_item(&self, id: &str) -> Result<(), AppError> {
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let affected = conn.execute("DELETE FROM workspace_items WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Item '{id}' was not found.")));
        }
        Ok(())
    }

    pub fn get_settings(&self) -> Result<StudioSettings, AppError> {
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'studio'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => serde_json::from_str(&json).map_err(|e| AppError::Internal(e.into())),
            None => Ok(StudioSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &StudioSettings) -> Result<StudioSettings, AppError> {
        let json = serde_json::to_string(settings).map_err(|e| AppError::Internal(e.into()))?;
        let now = Utc::now().to_rfc3339();
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            r#"
            INSERT INTO app_settings (key, value_json, updated_at)
            VALUES ('studio', ?1, ?2)
            ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at
            "#,
            params![json, now],
        )?;
        Ok(settings.clone())
    }

    pub fn append_journal(&self, input: CreateJournalRequest) -> Result<JournalEntry, AppError> {
        let text = input.text.trim().to_string();
        if text.is_empty() {
            return Err(AppError::BadRequest("Journal text cannot be empty.".into()));
        }
        let at = Utc::now().to_rfc3339();
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            r#"
            INSERT INTO journal_entries (at, source, tone, action, target, text)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![at, input.source, input.tone, input.action, input.target, text],
        )?;
        let id = conn.last_insert_rowid();

        // Keep the journal bounded so long-lived desktop installs never grow unboundedly.
        conn.execute(
            r#"
            DELETE FROM journal_entries
            WHERE id NOT IN (
                SELECT id FROM journal_entries ORDER BY id DESC LIMIT ?1
            )
            "#,
            params![JOURNAL_MAX_ENTRIES],
        )?;

        Ok(JournalEntry {
            id,
            at,
            source: input.source,
            tone: input.tone,
            action: input.action,
            target: input.target,
            text,
        })
    }

    pub fn list_journal(&self, limit: usize) -> Result<Vec<JournalEntry>, AppError> {
        let conn = self
            .connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let capped = (limit.min(JOURNAL_MAX_ENTRIES as usize)) as i64;
        let mut stmt = conn.prepare(
            r#"
            SELECT id, at, source, tone, action, target, text
            FROM journal_entries
            ORDER BY id DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![capped], |row| {
            Ok(JournalEntry {
                id: row.get(0)?,
                at: row.get(1)?,
                source: row.get(2)?,
                tone: row.get(3)?,
                action: row.get(4)?,
                target: row.get(5)?,
                text: row.get(6)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }
}

fn map_item_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkspaceItem> {
    let status_str: String = row.get(3)?;
    let tags_str: String = row.get(4)?;
    let metadata_str: String = row.get(5)?;
    let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
    let metadata: Value = serde_json::from_str(&metadata_str)
        .unwrap_or_else(|_| Value::Object(serde_json::Map::new()));

    Ok(WorkspaceItem {
        id: row.get(0)?,
        title: row.get(1)?,
        summary: row.get(2)?,
        status: ItemStatus::parse(&status_str).unwrap_or(ItemStatus::Draft),
        tags,
        metadata,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::new();
    for raw in tags {
        let clean = raw.trim().to_string();
        if !clean.is_empty() && !normalized.iter().any(|existing| existing == &clean) {
            normalized.push(clean);
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crud_lifecycle_works_in_sqlite() {
        let store = Store::open_in_memory().expect("open in-memory store");
        assert!(store.is_healthy());

        let created = store
            .create_item(CreateItemRequest {
                title: "Initial spec".into(),
                summary: "Template architecture blueprint".into(),
                status: ItemStatus::Active,
                tags: vec!["rust".into(), "tauri".into(), "rust".into()],
                metadata: serde_json::json!({ "priority": 1 }),
            })
            .expect("create item");

        assert_eq!(created.tags, vec!["rust", "tauri"]);

        let found = store
            .list_items(&ListItemsQuery {
                search: Some("blueprint".into()),
                status: Some(ItemStatus::Active),
                limit: Some(10),
            })
            .expect("search items");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, created.id);

        let updated = store
            .update_item(
                &created.id,
                UpdateItemRequest {
                    title: Some("Updated spec".into()),
                    summary: None,
                    status: Some(ItemStatus::Archived),
                    tags: None,
                    metadata: None,
                },
            )
            .expect("update item");
        assert_eq!(updated.title, "Updated spec");
        assert_eq!(updated.status, ItemStatus::Archived);

        store.delete_item(&created.id).expect("delete item");
        assert!(store.get_item(&created.id).is_err());
    }
}
