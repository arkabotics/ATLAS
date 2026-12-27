use crate::{
    context::{assemble, ChatMode, Prompt, Settings},
    ollama::Metrics,
    workspace::retrieval::{retrieve, Context, Pick},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{path::Path, sync::Mutex};

#[derive(Serialize, Debug)]
pub struct Conversation {
    id: String,
    title: String,
    model: String,
    updated: i64,
}
#[derive(Serialize, Debug)]
pub struct Turn {
    sources: Vec<String>,
    id: i64,
    model: String,
    question: String,
    answer: String,
    created: i64,
    status: String,
    error: Option<String>,
    metrics: Option<Metrics>,
}
pub struct Store(Mutex<Connection>);

pub(crate) fn db_error(err: rusqlite::Error) -> String {
    format!("Could not access local history. {err}")
}
impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=3000;",
        )?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 2 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if version < 2 {
            if version == 1 {
                let backup = path.with_extension("v1-backup.sqlite3");
                if !backup.exists() {
                    db.execute("VACUUM INTO ?", [backup.to_string_lossy().as_ref()])?;
                }
            }
            let tx = db.unchecked_transaction()?;
            if version == 0 {
                tx.execute_batch(include_str!("schema.sql"))?;
            }
            tx.execute_batch(include_str!("../workspace/schema.sql"))?;
            tx.execute_batch("PRAGMA user_version=2;")?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(db)))
    }

    pub(crate) fn db(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.0
            .lock()
            .map_err(|_| "Local storage is unavailable. Restart the app.".into())
    }
    pub fn preferences(&self) -> Result<Settings, String> {
        let raw: Option<String> = self
            .db()?
            .query_row("SELECT preferences FROM settings WHERE id=1", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db_error)?;
        let prefs = match raw {
            None => Settings::default(),
            Some(v) => serde_json::from_str(&v).map_err(|_| "Invalid saved settings.")?,
        };
        prefs.validate()?;
        Ok(prefs)
    }
    pub fn save(&self, prefs: Settings) -> Result<(), String> {
        prefs.validate()?;
        let data = serde_json::to_string(&prefs).map_err(|e| e.to_string())?;
        self.db()?
            .execute("INSERT OR REPLACE INTO settings VALUES(1,?1)", [data])
            .map_err(db_error)?;
        Ok(())
    }
    pub fn list(
        &self,
        query: &str,
        offset: u32,
        project: Option<i64>,
    ) -> Result<Vec<Conversation>, String> {
        if query.len() > 512 {
            return Err("Search is too long.".into());
        }
        let db = self.db()?;
        let mut stmt=db.prepare("SELECT id,title,model,updated FROM conversations c
            WHERE (SELECT project FROM project_chats WHERE conversation=c.id) IS ?3 AND
              (?1='' OR instr(lower(title),lower(?1)) OR EXISTS
              (SELECT 1 FROM turns WHERE conversation=c.id AND (instr(lower(question),lower(?1)) OR instr(lower(answer),lower(?1)))))
            ORDER BY updated DESC, rowid DESC LIMIT 50 OFFSET ?2").map_err(db_error)?;
        let rows = stmt
            .query_map(params![query, offset, project], |r| {
                Ok(Conversation {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    model: r.get(2)?,
                    updated: r.get(3)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db_error)
    }
    pub fn turns(&self, id: &str, before: Option<i64>) -> Result<Vec<Turn>, String> {
        let db = self.db()?;
        let mut stmt = db
            .prepare(
                "SELECT id,model,question,answer,created,status,error,metrics,(SELECT labels FROM citations WHERE turn=turns.id) FROM turns
            WHERE conversation=?1 AND id<?2 ORDER BY id DESC LIMIT 30",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![id, before.unwrap_or(i64::MAX)], |r| {
                Ok(Turn {
                    sources: r
                        .get::<_, Option<String>>(8)?
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                    id: r.get(0)?,
                    model: r.get(1)?,
                    question: r.get(2)?,
                    answer: r.get(3)?,
                    created: r.get(4)?,
                    status: r.get(5)?,
                    error: r.get(6)?,
                    metrics: r
                        .get::<_, Option<String>>(7)?
                        .and_then(|v| serde_json::from_str(&v).ok()),
                })
            })
            .map_err(db_error)?;
        let mut turns: Vec<_> = rows.collect::<rusqlite::Result<_>>().map_err(db_error)?;
        turns.reverse();
        Ok(turns)
    }
    pub fn remove(&self, id: &str) -> Result<(), String> {
        self.db()?
            .execute("DELETE FROM conversations WHERE id=?1", [id])
            .map_err(db_error)?;
        Ok(())
    }
    pub fn rename(&self, id: &str, title: &str) -> Result<(), String> {
        if title.trim().is_empty() || title.chars().count() > 100 {
            return Err("Choose a title of 1–100 characters.".into());
        }
        self.db()?
            .execute(
                "UPDATE conversations SET title=?1 WHERE id=?2",
                params![title.trim(), id],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn prompt(
        &self,
        id: &str,
        query: &str,
        context: u32,
        project: Option<i64>,
        picks: &[Pick],
    ) -> Result<(Prompt, Context), String> {
        let db = self.db()?;
        let existing:Option<Option<i64>>=db.query_row("SELECT (SELECT project FROM project_chats WHERE conversation=?1) FROM conversations WHERE id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
        if existing.is_some_and(|scope| scope != project) {
            return Err("Conversation belongs to a different project.".into());
        }
        // The validated conversation scope determines the instructions even in an empty project.
        let (mode, refs) = match project {
            Some(p) => (ChatMode::Project, retrieve(&db, p, query, picks, context)?),
            None if picks.is_empty() => (
                ChatMode::Chat,
                Context {
                    question: query.to_string(),
                    labels: vec![],
                    epoch: 0,
                },
            ),
            None => return Err("Select a project before adding sources.".into()),
        };
        let total = db
            .query_row(
                "SELECT count(*) FROM turns WHERE conversation=?1 AND status='complete'",
                [id],
                |r| r.get::<_, u32>(0),
            )
            .map_err(db_error)?;
        let mut stmt=db.prepare("SELECT question,answer FROM turns LEFT JOIN citations ON turn=id WHERE conversation=?1 AND status='complete' AND coalesce(epoch,0)=?2 ORDER BY id DESC LIMIT 32").map_err(db_error)?;
        let rows = stmt
            .query_map(params![id, refs.epoch], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db_error)?;
        let recent = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_error)?;
        Ok((
            assemble(mode, &refs.question, recent, total as usize, context)?,
            refs,
        ))
    }
    pub fn begin(
        &self,
        id: &str,
        model: &str,
        question: &str,
        scope: Option<(i64, &Context)>,
    ) -> Result<i64, String> {
        let title = question
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(64)
            .collect::<String>();
        let mut db = self.db()?;
        let tx = db.transaction().map_err(db_error)?;
        tx.execute("INSERT INTO conversations(id,title,model,updated) VALUES(?1,?2,?3,CAST(unixepoch('subsec')*1000 AS INTEGER))
            ON CONFLICT(id) DO UPDATE SET model=excluded.model, updated=excluded.updated",params![id,title,model]).map_err(db_error)?;
        // Interrupted is the durable default if Windows closes mid-generation.
        tx.execute("INSERT INTO turns(conversation,model,question,status,created) VALUES(?1,?2,?3,'interrupted',CAST(unixepoch('subsec')*1000 AS INTEGER))",params![id,model,question]).map_err(db_error)?;
        let key = tx.last_insert_rowid();
        if let Some((p, refs)) = scope {
            tx.execute(
                "INSERT OR IGNORE INTO project_chats VALUES(?,?)",
                params![id, p],
            )
            .map_err(db_error)?;
            tx.execute(
                "INSERT INTO citations VALUES(?,?,?)",
                params![key, refs.epoch, serde_json::json!(refs.labels).to_string()],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        Ok(key)
    }
    pub fn finish(
        &self,
        key: i64,
        answer: &str,
        status: &str,
        error: Option<&str>,
        metrics: Option<&Metrics>,
    ) -> Result<(), String> {
        let stats = metrics
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| e.to_string())?;
        let count = self
            .db()?
            .execute(
                "UPDATE turns SET answer=?1,status=?2,error=?3,metrics=?4 WHERE id=?5",
                params![answer, status, error, stats, key],
            )
            .map_err(db_error)?;
        if count != 1 {
            return Err("The conversation was removed during generation.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reopen_search_switch_and_cascade() {
        let dir = std::env::temp_dir().join(format!(
            "arkabotics-test-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let prefs = Settings {
            theme: "light".into(),
            ..Settings::default()
        };
        {
            let db = Store::open(&dir).unwrap();
            db.save(prefs.clone()).unwrap();
            let k = db.begin("a", "first", "hello", None).unwrap();
            db.finish(
                k,
                "source example",
                "complete",
                None,
                Some(&Metrics::default()),
            )
            .unwrap();
            let k = db.begin("a", "second", "unfinished", None).unwrap();
            db.finish(k, "partial", "cancelled", None, None).unwrap();
            db.rename("a", "new title").unwrap();
        }
        let db = Store::open(&dir).unwrap();
        assert_eq!(db.preferences().unwrap(), prefs);
        assert_eq!(db.list("SOURCE", 0, None).unwrap()[0].model, "second");
        let turns = db.turns("a", None).unwrap();
        assert_eq!(turns[0].model, "first");
        assert_eq!(turns[1].answer, "partial");
        assert_eq!(
            db.prompt("a", "next", 4096, None, &[])
                .unwrap()
                .0
                .messages
                .len(),
            4
        );
        db.remove("a").unwrap();
        assert!(db.turns("a", None).unwrap().is_empty());
        drop(db);
        std::fs::remove_file(dir).unwrap();
    }
}
