use crate::models::{EmailAnalysis, EmailCategory, ProcessedEmail};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS processed_emails (
                id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL,
                subject TEXT NOT NULL,
                sender TEXT NOT NULL,
                snippet TEXT NOT NULL,
                received_at TEXT NOT NULL,
                internal_date INTEGER NOT NULL DEFAULT 0,
                importance TEXT NOT NULL,
                summary TEXT NOT NULL,
                needs_reply INTEGER NOT NULL,
                reminder TEXT,
                raw_body TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())?;

        let _ = conn.execute(
            "ALTER TABLE processed_emails ADD COLUMN internal_date INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute("ALTER TABLE processed_emails ADD COLUMN body_html TEXT", []);
        let _ = conn.execute(
            "UPDATE processed_emails SET importance = 'useless' WHERE importance = 'not_important'",
            [],
        );

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn upsert_email(
        &self,
        email: &ProcessedEmail,
        plain_body: &str,
        html_body: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "
            INSERT INTO processed_emails (
                id, thread_id, subject, sender, snippet, received_at, internal_date,
                importance, summary, needs_reply, reminder, raw_body, body_html, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, datetime('now'))
            ON CONFLICT(id) DO UPDATE SET
                thread_id = excluded.thread_id,
                subject = excluded.subject,
                sender = excluded.sender,
                snippet = excluded.snippet,
                received_at = excluded.received_at,
                internal_date = excluded.internal_date,
                importance = excluded.importance,
                summary = excluded.summary,
                needs_reply = excluded.needs_reply,
                reminder = excluded.reminder,
                raw_body = excluded.raw_body,
                body_html = excluded.body_html,
                updated_at = datetime('now')
            ",
            params![
                email.id,
                email.thread_id,
                email.subject,
                email.from,
                email.snippet,
                email.received_at,
                email.internal_date,
                category_to_str(&email.analysis.category),
                email.analysis.summary,
                email.analysis.needs_reply as i32,
                email.analysis.reminder,
                plain_body,
                html_body,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_emails(&self) -> Result<Vec<ProcessedEmail>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, thread_id, subject, sender, snippet, received_at, internal_date,
                       importance, summary, needs_reply, reminder
                FROM processed_emails
                ORDER BY internal_date DESC, updated_at DESC
                ",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                Ok(ProcessedEmail {
                    id: row.get(0)?,
                    thread_id: row.get(1)?,
                    subject: row.get(2)?,
                    from: row.get(3)?,
                    snippet: row.get(4)?,
                    received_at: row.get(5)?,
                    internal_date: row.get(6)?,
                    analysis: EmailAnalysis {
                        category: str_to_category(&row.get::<_, String>(7)?),
                        summary: row.get(8)?,
                        needs_reply: row.get::<_, i32>(9)? != 0,
                        reminder: row.get(10)?,
                    },
                })
            })
            .map_err(|e| e.to_string())?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn email_exists(&self, id: &str) -> Result<bool, String> {
        Ok(self.get_processed_email(id)?.is_some())
    }

    pub fn delete_email(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM processed_emails WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_email_bodies(&self, id: &str) -> Result<Option<(String, Option<String>)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT raw_body, body_html FROM processed_emails WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt.query(params![id]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            Ok(Some((
                row.get(0).map_err(|e| e.to_string())?,
                row.get(1).map_err(|e| e.to_string())?,
            )))
        } else {
            Ok(None)
        }
    }

    pub fn get_processed_email(&self, id: &str) -> Result<Option<ProcessedEmail>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, thread_id, subject, sender, snippet, received_at, internal_date,
                       importance, summary, needs_reply, reminder
                FROM processed_emails
                WHERE id = ?1
                ",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt.query(params![id]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            Ok(Some(ProcessedEmail {
                id: row.get(0).map_err(|e| e.to_string())?,
                thread_id: row.get(1).map_err(|e| e.to_string())?,
                subject: row.get(2).map_err(|e| e.to_string())?,
                from: row.get(3).map_err(|e| e.to_string())?,
                snippet: row.get(4).map_err(|e| e.to_string())?,
                received_at: row.get(5).map_err(|e| e.to_string())?,
                internal_date: row.get(6).map_err(|e| e.to_string())?,
                analysis: EmailAnalysis {
                    category: str_to_category(
                        &row.get::<_, String>(7).map_err(|e| e.to_string())?,
                    ),
                    summary: row.get(8).map_err(|e| e.to_string())?,
                    needs_reply: row.get::<_, i32>(9).map_err(|e| e.to_string())? != 0,
                    reminder: row.get(10).map_err(|e| e.to_string())?,
                },
            }))
        } else {
            Ok(None)
        }
    }
}

fn category_to_str(category: &EmailCategory) -> &'static str {
    match category {
        EmailCategory::Important => "important",
        EmailCategory::Marketing => "marketing",
        EmailCategory::Promotion => "promotion",
        EmailCategory::Updates => "updates",
        EmailCategory::Useless => "useless",
    }
}

fn str_to_category(value: &str) -> EmailCategory {
    match value {
        "important" => EmailCategory::Important,
        "marketing" => EmailCategory::Marketing,
        "promotion" => EmailCategory::Promotion,
        "updates" => EmailCategory::Updates,
        "useless" | "not_important" => EmailCategory::Useless,
        _ => EmailCategory::Useless,
    }
}
