use super::{
    boundary::{read_limited, Root},
    documents::{self, digest, Chunk, Git},
    *,
};
use std::{collections::HashMap, fs::File, path::Path};
type Previous = HashMap<String, (i64, String)>;
struct Entry {
    name: String,
    kind: &'static str,
    version: String,
    git: Option<&'static str>,
    changes: Option<Vec<Chunk>>,
}
#[derive(Default)]
pub struct Scan {
    entries: Vec<Entry>,
    bytes: usize,
    extracted: usize,
    pub skipped: usize,
    pub changed: usize,
}
impl Scan {
    fn inspect(
        &mut self,
        name: &str,
        file: &File,
        git: Option<&Git>,
        old: &Previous,
    ) -> Result<()> {
        let Some((kind, limit)) = documents::format(name) else {
            self.skipped += 1;
            return Ok(());
        };
        let Ok(bytes) = read_limited(file, limit) else {
            self.skipped += 1;
            return Ok(());
        };
        self.bytes += bytes.len();
        if self.entries.len() >= 5000 || self.bytes > 128 * 1024 * 1024 {
            return Err("Folder exceeds 5,000 sources or 128 MiB. Select a smaller folder.".into());
        }
        let version = digest(&bytes);
        // Large EDA exports can be searched and cited without granting write access.
        let kind = if kind == "design" && bytes.len() <= boundary::TEXT_LIMIT {
            "text"
        } else {
            kind
        };
        let changes = if old.get(name).is_some_and(|(_, hash)| hash == &version) {
            None
        } else {
            let Ok(Ok(chunks)) = std::panic::catch_unwind(|| documents::extract(kind, &bytes))
            else {
                self.skipped += 1;
                return Ok(());
            };
            self.extracted += chunks.iter().map(|c| c.text.len()).sum::<usize>();
            if self.extracted > 128 * 1024 * 1024 {
                return Err("Extracted text exceeds 128 MiB. Select a smaller folder.".into());
            }
            self.changed += 1;
            Some(chunks)
        };
        self.entries.push(Entry {
            name: name.into(),
            kind,
            version,
            changes,
            git: git.and_then(|g| documents::status(g, name, &bytes)),
        });
        Ok(())
    }
}
pub fn replace_chunks(db: &Connection, id: i64, title: &str, chunks: &[Chunk]) -> Result<()> {
    db.execute("DELETE FROM chunks WHERE source=?1", [id])
        .map_err(db_error)?;
    let mut insert = db
        .prepare_cached("INSERT INTO chunks(source,loc,title,content) VALUES(?1,?2,?3,?4)")
        .map_err(db_error)?;
    let mut first = None;
    for c in chunks {
        insert
            .execute(params![id, c.loc, title, c.text])
            .map_err(db_error)?;
        first.get_or_insert(db.last_insert_rowid());
    }
    db.execute(
        "UPDATE sources SET first_chunk=? WHERE id=?",
        params![first, id],
    )
    .map_err(db_error)?;
    Ok(())
}
pub fn add(db: &mut Connection, project: i64, path: &Path, single: bool) -> Result<Scan> {
    let folder = if single {
        path.parent().ok_or("Invalid file.")?
    } else {
        path
    };
    let root = Root::authorize(folder)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Choose a named folder or file.")?;
    let leaf = single.then_some(name);
    let canonical = root.path.to_str().ok_or("Invalid folder.")?;
    let previous: Option<i64> = db
        .query_row(
            "SELECT id FROM roots WHERE project=? AND path=? AND single_file IS ?",
            params![project, canonical, leaf],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    if let Some(id) = previous {
        return refresh(db, project, id);
    }
    let tx = db.transaction().map_err(db_error)?;
    tx.execute(
        "INSERT INTO roots(project,path,identity,single_file,label) VALUES(?,?,?,?,?)",
        params![project, canonical, root.identity, leaf, name],
    )
    .map_err(db_error)?;
    let id = tx.last_insert_rowid();
    let scan = sync(&tx, project, id, &root, leaf)?;
    if single && scan.entries.is_empty() {
        return Err(format!(
            "Cannot index {name}. Check format, text layer, secrets and size limits."
        ));
    }
    tx.commit().map_err(db_error)?;
    Ok(scan)
}
pub fn refresh(db: &mut Connection, project: i64, id: i64) -> Result<Scan> {
    let (path, identity, single): (String, String, Option<String>) = db
        .query_row(
            "SELECT path,identity,single_file FROM roots WHERE id=? AND project=?",
            params![id, project],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_error)?;
    let root = Root::reopen(&path, &identity)?;
    let tx = db.transaction().map_err(db_error)?;
    let scan = sync(&tx, project, id, &root, single.as_deref())?;
    tx.commit().map_err(db_error)?;
    Ok(scan)
}
fn sync(tx: &Connection, project: i64, id: i64, root: &Root, single: Option<&str>) -> Result<Scan> {
    let mut old: Previous = tx
        .prepare("SELECT path,id,version FROM sources WHERE root=?")
        .map_err(db_error)?
        .query_map([id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))
        .map_err(db_error)?
        .collect::<rusqlite::Result<_>>()
        .map_err(db_error)?;
    let mut scan = Scan::default();
    if let Some(file) = single {
        scan.inspect(file, &root.open(file, false)?, None, &old)?;
        if scan.entries.is_empty() {
            return Err(format!("No readable text in {file}. Check extension, encoding, secrets, size or PDF text layer."));
        }
    } else {
        let git = root
            .git_index()
            .and_then(|data| documents::read_index(&data));
        let skipped = root.walk(|name, file| scan.inspect(name, file, git.as_ref(), &old))?;
        scan.skipped += skipped;
    }
    for e in &scan.entries {
        let existing = old.remove(&e.name);
        if let Some(chunks) = &e.changes {
            let key=tx.query_row("INSERT INTO sources(project,root,path,kind,version,git) VALUES(?,?,?,?,?,?)
                 ON CONFLICT(root,path) DO UPDATE SET version=excluded.version,git=excluded.git,kind=excluded.kind RETURNING id",
                 params![project,id,e.name,e.kind,e.version,e.git],|r|r.get(0)).map_err(db_error)?;
            replace_chunks(tx, key, &e.name, chunks)?;
        } else if let Some((key, _)) = existing {
            tx.execute(
                "UPDATE sources SET git=? WHERE id=? AND git IS NOT ?",
                params![e.git, key, e.git],
            )
            .map_err(db_error)?;
        }
    }
    for (key, _) in old.values() {
        tx.execute("DELETE FROM sources WHERE id=?", [key])
            .map_err(db_error)?;
        scan.changed += 1;
    }
    if scan.changed > 0 {
        bump(tx, project)?;
    }
    Ok(scan)
}
