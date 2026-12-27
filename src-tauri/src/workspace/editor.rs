use super::{
    boundary::{read_limited, Root, TEXT_LIMIT},
    documents::{digest, extract},
    *,
};
use std::{
    fs::File,
    io::{Seek, SeekFrom, Write},
};

struct Target {
    file: File,
    text: String,
    path: String,
    version: String,
}
fn target(db: &Connection, project: i64, id: i64, write: bool) -> Result<Target> {
    let (folder,identity,path,version):(String,String,String,String)=db.query_row(
        "SELECT r.path,r.identity,s.path,s.version FROM sources s JOIN roots r ON r.id=s.root
         WHERE s.project=? AND r.project=s.project AND s.id=? AND s.kind='text'
         AND (r.single_file IS NULL OR s.path=r.single_file) AND (?=0 OR (r.archived=0 AND s.archived=0))",
         params![project,id,write],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|"Source is unavailable or read-only.")?;
    let root = Root::reopen(&folder, &identity)?;
    let file = root.open(&path, write)?;
    let raw = read_limited(&file, TEXT_LIMIT)?;
    if digest(&raw) != version {
        return Err("File changed outside Studio. Refresh the folder and reopen the file.".into());
    }
    let text = String::from_utf8(raw).map_err(|e| e.to_string())?;
    Ok(Target {
        file,
        text,
        path,
        version,
    })
}
pub fn view(db: &Connection, project: i64, id: i64) -> Result<Value> {
    let kind: String = db
        .query_row(
            "SELECT kind FROM sources WHERE project=? AND id=?",
            params![project, id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if kind == "text" {
        let t = target(db, project, id, false)?;
        let previous: Option<String> = db
            .query_row(
                "SELECT previous FROM checkpoints WHERE source=? AND applied=?",
                params![id, t.version],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        Ok(json!({"text":t.text,"version":t.version,"previous":previous}))
    } else {
        let mut stmt = db
            .prepare("SELECT loc,content FROM chunks WHERE source=? ORDER BY rowid")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([id], |r| {
                Ok(format!(
                    "{}  {}",
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?
                ))
            })
            .map_err(db_error)?;
        let parts = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_error)?;
        Ok(json!({"text":parts.join("\n"),"version":"","previous":null}))
    }
}
pub fn save(
    db: &mut Connection,
    project: i64,
    id: i64,
    expected: &str,
    body: &str,
    approve: impl FnOnce(&str) -> bool,
) -> Result<()> {
    if body.len() > TEXT_LIMIT {
        return Err("File exceeds 1 MiB.".into());
    }
    let chunks = extract("text", body.as_bytes())?;
    let display:String=db.query_row("SELECT r.path||'/'||s.path FROM sources s JOIN roots r ON r.id=s.root WHERE s.project=? AND s.id=? AND s.kind='text'",params![project,id],|r|r.get(0)).map_err(db_error)?;
    if !approve(&display) {
        return Err("Save cancelled. Your edits are still open.".into());
    }
    let mut t = target(db, project, id, true)?;
    if t.version != expected {
        return Err("Stale editor version. Reopen the file.".into());
    }
    if t.text == body {
        return Ok(());
    }
    let version = digest(body.as_bytes());
    // Commit the checkpoint before the first disk write. The handle denies other writers and renames.
    db.execute(
        "INSERT OR REPLACE INTO checkpoints VALUES(?,?,?)",
        params![id, t.text, version],
    )
    .map_err(db_error)?;
    fn write(file: &mut File, text: &str) -> std::io::Result<()> {
        file.seek(SeekFrom::Start(0))?;
        file.write_all(text.as_bytes())?;
        file.set_len(text.len() as u64)?;
        file.sync_all()
    }
    if let Err(err) = write(&mut t.file, body) {
        write(&mut t.file, &t.text)
            .map_err(|_| "Save and recovery failed. Original is in the SQLite checkpoint.")?;
        return Err(format!("Save failed, original restored. {err}"));
    }
    let tx = db.transaction().map_err(db_error)?;
    tx.execute("UPDATE sources SET version=?,git=CASE WHEN git='Untracked' THEN git ELSE 'Edited' END WHERE id=?",params![version,id]).map_err(db_error)?;
    index::replace_chunks(&tx, id, &t.path, &chunks)?;
    bump(&tx, project)?;
    tx.commit().map_err(db_error)?;
    Ok(())
}
