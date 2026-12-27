mod boundary;
mod documents;
mod editor;
mod index;
pub mod retrieval;
#[cfg(test)]
mod tests;
use crate::storage::db_error;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

type Result<T> = std::result::Result<T, String>;
fn bump(db: &Connection, id: i64) -> Result<()> {
    db.execute("UPDATE projects SET epoch=epoch+1 WHERE id=?", [id])
        .map_err(db_error)?;
    Ok(())
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    List,
    Create {
        name: String,
    },
    Open,
    Brief {
        name: String,
        body: String,
    },
    Add {
        folder: bool,
    },
    Refresh {
        id: i64,
    },
    Revision {
        id: i64,
        label: String,
        archived: bool,
    },
    RemoveRoot {
        id: i64,
    },
    Note {
        id: Option<i64>,
        title: String,
        body: String,
        link: String,
    },
    RemoveNote {
        id: i64,
    },
    Flags {
        id: i64,
        pinned: bool,
        archived: bool,
    },
    Search {
        query: String,
        literal: bool,
        archived: bool,
    },
    View {
        id: i64,
    },
    Save {
        id: i64,
        version: String,
        body: String,
    },
    Delete,
}
fn confirm(title: &str, text: &str) -> bool {
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_level(MessageLevel::Warning)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}
fn title(s: &str) -> Result<&str> {
    let name = s.trim();
    if name.is_empty() || name.chars().any(char::is_control) || name.chars().count() > 120 {
        return Err("Use a title of 1–120 characters.".into());
    }
    Ok(name)
}
fn check_sensitive(body: &str) -> Result<()> {
    if body.len() > 32768 {
        return Err("Note exceeds 32 KiB.".into());
    }
    if (crate::studio::sensitive(body) || documents::secret(body))
        && !confirm(
            "Possible credential",
            "Store this potentially sensitive text in unencrypted project memory?",
        )
    {
        return Err("Memory was not saved.".into());
    }
    Ok(())
}
fn note(
    db: &mut Connection,
    p: i64,
    id: Option<i64>,
    name: &str,
    body: &str,
    link: &str,
) -> Result<()> {
    let name = title(name)?;
    if body.trim().is_empty() && link.is_empty() {
        return Err("Enter a note or link.".into());
    }
    if !link.is_empty() {
        let url = url::Url::parse(link).map_err(|_| "Enter an HTTP or HTTPS link.")?;
        if !matches!(url.scheme(), "http" | "https")
            || link.len() > 2048
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Use HTTP or HTTPS without credentials.".into());
        }
    }
    check_sensitive(&format!("{name}\n{link}\n{body}"))?;
    let kind = if link.is_empty() { "note" } else { "link" };
    let tx = db.transaction().map_err(db_error)?;
    let key = if let Some(key) = id {
        if tx.execute("UPDATE sources SET path=?,body=?,link=?,kind=? WHERE id=? AND project=? AND root IS NULL",params![name,body,link,kind,key,p]).map_err(db_error)?!=1{return Err("Note not found.".into());}
        key
    } else {
        tx.execute(
            "INSERT INTO sources(project,path,kind,body,link,version) VALUES(?,?,?,?,?,'')",
            params![p, name, kind, body, link],
        )
        .map_err(db_error)?;
        tx.last_insert_rowid()
    };
    let content = format!("{link}\n{body}");
    let chunks = content
        .chars()
        .collect::<Vec<_>>()
        .chunks(900)
        .enumerate()
        .map(|(i, v)| documents::Chunk {
            loc: format!("{kind} {}", i + 1),
            text: v.iter().collect(),
        })
        .collect::<Vec<_>>();
    index::replace_chunks(&tx, key, name, &chunks)?;
    bump(&tx, p)?;
    tx.commit().map_err(db_error)?;
    Ok(())
}
fn list(db: &Connection) -> Result<Value> {
    let mut stmt = db
        .prepare("SELECT id,name FROM projects ORDER BY name COLLATE NOCASE")
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?}))
        })
        .map_err(db_error)?;
    Ok(Value::Array(
        rows.collect::<rusqlite::Result<_>>().map_err(db_error)?,
    ))
}
fn snapshot(db: &Connection, p: i64, notice: String) -> Result<Value> {
    let (name, brief): (String, String) = db
        .query_row("SELECT name,brief FROM projects WHERE id=?", [p], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(db_error)?;
    let mut stmt = db
        .prepare(
            "SELECT id,label,archived,single_file,path FROM roots WHERE project=? ORDER BY id DESC",
        )
        .map_err(db_error)?;
    let roots=stmt.query_map([p],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"label":r.get::<_,String>(1)?,"archived":r.get::<_,bool>(2)?,"single":r.get::<_,Option<String>>(3)?,"path":r.get::<_,String>(4)?}))).map_err(db_error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)?;
    let mut stmt=db.prepare("SELECT id,root,path,kind,pinned,archived,body,link,git FROM sources WHERE project=? ORDER BY path COLLATE NOCASE").map_err(db_error)?;
    let sources=stmt.query_map([p],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"root":r.get::<_,Option<i64>>(1)?,"path":r.get::<_,String>(2)?,"kind":r.get::<_,String>(3)?,"pinned":r.get::<_,bool>(4)?,"archived":r.get::<_,bool>(5)?,"body":r.get::<_,String>(6)?,"link":r.get::<_,String>(7)?,"git":r.get::<_,Option<String>>(8)?}))).map_err(db_error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)?;
    Ok(json!({"id":p,"name":name,"brief":brief,"roots":roots,"sources":sources,"notice":notice}))
}
pub fn execute(db: &mut Connection, mut p: i64, action: Action) -> Result<Value> {
    let mut notice = String::new();
    if !matches!(action, Action::Create { .. } | Action::List) {
        db.query_row("SELECT id FROM projects WHERE id=?", [p], |_| Ok(()))
            .map_err(|_| "Select an existing project.")?;
    }
    match action {
        Action::List => return list(db),
        Action::Create { name } => {
            check_sensitive(title(&name)?)?;
            db.execute("INSERT INTO projects(name) VALUES(?)", [title(&name)?])
                .map_err(db_error)?;
            p = db.last_insert_rowid();
        }
        Action::Open => (),
        Action::Brief { name, body } => {
            check_sensitive(&format!("{}\n{body}", title(&name)?))?;
            db.execute(
                "UPDATE projects SET name=?,brief=?,epoch=epoch+1 WHERE id=?",
                params![title(&name)?, body, p],
            )
            .map_err(db_error)?;
        }
        Action::Add { folder } => {
            let picker =
                rfd::FileDialog::new().set_title("Choose local sources to index in this project");
            let paths = if folder {
                picker.pick_folder().map(|path| vec![path])
            } else {
                picker.pick_files()
            };
            if let Some(paths) = paths {
                if paths.len() > 64 {
                    return Err("Choose at most 64 files at a time.".into());
                }
                let mut changed = 0;
                let mut skipped = 0;
                let mut errors = vec![];
                for path in paths {
                    match index::add(db, p, &path, !folder) {
                        Ok(s) => {
                            changed += s.changed;
                            skipped += s.skipped;
                        }
                        Err(e) => errors.push(e),
                    }
                }
                notice = format!(
                    "{changed} indexed or updated · {skipped} skipped. {}",
                    errors.join(" ")
                );
            }
        }
        Action::Refresh { id } => {
            let scan = index::refresh(db, p, id)?;
            notice = format!(
                "{} changed or removed · {} skipped",
                scan.changed, scan.skipped
            );
        }
        Action::Note {
            id,
            title,
            body,
            link,
        } => note(db, p, id, &title, &body, &link)?,
        Action::View { id } => return editor::view(db, p, id),
        Action::Save { id, version, body } => {
            editor::save(db, p, id, &version, &body, |path| {
                confirm("Apply reviewed changes?", &format!("Save the reviewed edits to {path}?\nA recovery checkpoint will be stored locally."))
            })?;
            notice = "Saved and indexed. Reopen to restore the previous version.".into();
        }
        Action::Search {
            query,
            literal,
            archived,
        } => {
            if query.trim().is_empty() || query.len() > 512 {
                return Err("Enter a search term up to 512 bytes.".into());
            }
            return Ok(json!(retrieval::search(db, p, &query, literal, archived)?));
        }
        Action::Delete => {
            let name: String = db
                .query_row("SELECT name FROM projects WHERE id=?", [p], |r| r.get(0))
                .map_err(db_error)?;
            if !confirm("Delete project?", &format!("Delete {name}, its chats, notes, index and checkpoints from Studio? Original files will stay in place.")){return Err("Deletion cancelled.".into());}
            let tx = db.transaction().map_err(db_error)?;
            tx.execute("DELETE FROM conversations WHERE id IN (SELECT conversation FROM project_chats WHERE project=?)",[p]).map_err(db_error)?;
            tx.execute("DELETE FROM projects WHERE id=?", [p])
                .map_err(db_error)?;
            tx.commit().map_err(db_error)?;
            return Ok(Value::Null);
        }
        mutation => {
            if let Action::Revision { label, .. } = &mutation {
                check_sensitive(title(label)?)?;
            }
            if let Action::Flags {
                id, pinned: true, ..
            } = &mutation
            {
                let has_text: bool = db
                    .query_row(
                        "SELECT first_chunk IS NOT NULL FROM sources WHERE project=? AND id=?",
                        params![p, id],
                        |r| r.get(0),
                    )
                    .map_err(db_error)?;
                if !has_text {
                    return Err("This file has no text to pin.".into());
                }
            }
            let tx = db.transaction().map_err(db_error)?;
            let updated=match mutation{
                Action::Revision{id,label,archived}=>tx.execute("UPDATE roots SET label=?,archived=? WHERE id=? AND project=?",params![title(&label)?,archived,id,p]),
                Action::Flags{id,pinned,archived}=>tx.execute("UPDATE sources SET pinned=?,archived=? WHERE id=? AND project=?",params![pinned&&!archived,archived,id,p]),
                Action::RemoveRoot{id}=>{
                    if !confirm("Remove indexed source?","Remove this import, its indexed content and editor checkpoints from Studio? Original files stay in place."){return Err("Removal cancelled.".into());}
                    tx.execute("DELETE FROM roots WHERE id=? AND project=?",params![id,p])
                }
                Action::RemoveNote{id}=>{
                    if !confirm("Delete memory?","Delete this project memory or bookmark from Studio?"){return Err("Deletion cancelled.".into());}
                    tx.execute("DELETE FROM sources WHERE id=? AND project=? AND root IS NULL",params![id,p])
                }
                _=>unreachable!()
            }.map_err(db_error)?;
            if updated != 1 {
                return Err("Source not found in this project.".into());
            }
            bump(&tx, p)?;
            tx.commit().map_err(db_error)?;
        }
    }
    snapshot(db, p, notice)
}
