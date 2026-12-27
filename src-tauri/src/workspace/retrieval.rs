use super::*;
use crate::context::{cost, ChatMode};
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{sinks::UTF8, Searcher};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize, Debug, Clone)]
pub struct Hit {
    pub id: i64,
    pub label: String,
    pub loc: String,
    pub text: String,
    pub chunk: i64,
}
const COLUMNS:&str="SELECT s.id,
    CASE WHEN r.archived OR s.archived THEN '[Archived] ' ELSE '' END ||
    CASE WHEN r.single_file IS NULL AND r.id IS NOT NULL THEN r.label || '/' || s.path
         WHEN r.id IS NOT NULL THEN r.label ELSE s.path END,
    c.loc,c.content,c.rowid FROM chunks c JOIN sources s ON s.id=c.source LEFT JOIN roots r ON r.id=s.root";
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Hit> {
    Ok(Hit {
        id: r.get(0)?,
        label: r.get(1)?,
        loc: r.get(2)?,
        text: r.get(3)?,
        chunk: r.get(4)?,
    })
}
fn terms(query: &str) -> String {
    let mut seen = HashSet::new();
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|v| v.len() > 1 && v.len() < 80)
        .map(str::to_lowercase)
        .filter(|w| {
            !matches!(
                w.as_str(),
                "this"
                    | "that"
                    | "and"
                    | "for"
                    | "from"
                    | "the"
                    | "you"
                    | "what"
                    | "which"
                    | "are"
                    | "can"
                    | "please"
                    | "how"
                    | "with"
                    | "would"
                    | "explain"
                    | "our"
                    | "does"
                    | "should"
                    | "about"
                    | "to"
                    | "an"
                    | "is"
                    | "of"
                    | "in"
                    | "my"
                    | "on"
                    | "it"
            )
        })
        .filter(|w| seen.insert(w.clone()))
        .take(24)
        .map(|s| format!("\"{s}\"*"))
        .collect::<Vec<_>>()
        .join(" OR ")
}
pub fn search(
    db: &Connection,
    project: i64,
    query: &str,
    literal: bool,
    archived: bool,
) -> Result<Vec<Hit>> {
    let filter = "s.project=?1 AND (?2 OR (s.archived=0 AND coalesce(r.archived,0)=0))";
    if literal {
        let matcher = RegexMatcherBuilder::new()
            .fixed_strings(true)
            .case_insensitive(true)
            .build(query)
            .map_err(|e| e.to_string())?;
        let mut searcher = Searcher::new();
        let mut stmt = db
            .prepare(&format!("{COLUMNS} WHERE {filter} ORDER BY c.rowid"))
            .map_err(db_error)?;
        let mut results = vec![];
        let mut bytes = 0;
        for hit in stmt
            .query_map(params![project, archived], row)
            .map_err(db_error)?
        {
            let mut h = hit.map_err(db_error)?;
            bytes += h.text.len();
            if bytes > 128 * 1024 * 1024 {
                return Err("Literal search exceeds 128 MiB. Use ranked search.".into());
            }
            let mut snippet = None;
            searcher
                .search_slice(
                    &matcher,
                    h.text.as_bytes(),
                    UTF8(|_, line| {
                        snippet = Some(line.trim().to_string());
                        Ok(false)
                    }),
                )
                .map_err(|e| e.to_string())?;
            if let Some(line) = snippet {
                h.text = line;
                results.push(h);
            }
            if results.len() == 60 {
                break;
            }
        }
        return Ok(results);
    }
    let q = terms(query);
    if q.is_empty() {
        return Ok(vec![]);
    }
    let sql=format!("{COLUMNS} WHERE {filter} AND chunks MATCH ?3 ORDER BY bm25(chunks,0,0,1.5,1),c.rowid LIMIT 60");
    let mut stmt = db.prepare(&sql).map_err(db_error)?;
    let hits = stmt
        .query_map(params![project, archived, q], row)
        .map_err(db_error)?;
    hits.collect::<rusqlite::Result<_>>().map_err(db_error)
}
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub id: i64,
    pub chunk: Option<i64>,
}
pub struct Context {
    pub question: String,
    pub labels: Vec<String>,
    pub epoch: i64,
}
fn render(hit: &Hit, n: usize) -> String {
    format!(
        "\n[S{n}] {}\n",
        json!({"source":hit.label,"location":hit.loc,"excerpt":hit.text})
    )
}
pub fn retrieve(
    db: &Connection,
    project: i64,
    query: &str,
    picks: &[Pick],
    ctx: u32,
) -> Result<Context> {
    if picks.len() > 8 {
        return Err("Select at most eight excerpts.".into());
    }
    let (brief, epoch): (String, i64) = db
        .query_row(
            "SELECT brief,epoch FROM projects WHERE id=?",
            [project],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_error)?;
    let mut ranked = search(db, project, query, false, false)?;
    let mut forced = vec![];
    if !brief.is_empty() {
        forced.push(Hit {
            id: 0,
            label: "Project requirements".into(),
            text: brief,
            loc: "Brief".into(),
            chunk: 0,
        });
    }
    let q = terms(query);
    for p in picks {
        let mut chunk = p
            .chunk
            .or_else(|| ranked.iter().find(|h| h.id == p.id).map(|h| h.chunk));
        if chunk.is_none() && !q.is_empty() {
            // An explicitly chosen archived revision is outside automatic search.
            chunk = db.query_row("SELECT rowid FROM chunks WHERE source=? AND chunks MATCH ? ORDER BY rank LIMIT 1",
                params![p.id,q], |r| r.get(0)).optional().map_err(db_error)?;
        }
        let hit=db.query_row(&format!("{COLUMNS} WHERE s.project=?1 AND s.id=?2 AND c.rowid=coalesce(?3,s.first_chunk)"),params![project,p.id,chunk],row)
            .map_err(|_|"A selected excerpt is empty or no longer available. Select it again.")?;
        forced.push(hit);
    }
    let active =
        "s.project=? AND s.archived=0 AND coalesce(r.archived,0)=0 AND c.rowid=s.first_chunk";
    let mut pinned = db
        .prepare(&format!(
            "{COLUMNS} WHERE {active} AND s.pinned=1 ORDER BY s.id LIMIT 21"
        ))
        .map_err(db_error)?;
    for (i, result) in pinned
        .query_map([project], row)
        .map_err(db_error)?
        .enumerate()
    {
        if i == 20 {
            return Err("Too many pinned sources. Keep at most 20 active pins.".into());
        }
        let h = result.map_err(db_error)?;
        if !forced.iter().any(|f| f.id == h.id) {
            forced.push(ranked.iter().find(|x| x.id == h.id).unwrap_or(&h).clone());
        }
    }
    // Broad questions may have no vocabulary in common with a BOM or schematic.
    if ranked.is_empty()
        || query
            .to_lowercase()
            .split_whitespace()
            .any(|w| matches!(w, "summarize" | "overview" | "review" | "compare"))
    {
        let mut leads = db
            .prepare(&format!(
                "{COLUMNS} WHERE {active} ORDER BY (s.kind='text'),s.id DESC LIMIT 10"
            ))
            .map_err(db_error)?;
        for hit in leads.query_map([project], row).map_err(db_error)? {
            ranked.push(hit.map_err(db_error)?);
        }
    }
    // Give distinct documents a chance before returning several adjacent matching passages.
    let mut first = HashSet::new();
    let mut tail = vec![];
    ranked.retain(|h| {
        if first.insert(h.id) {
            true
        } else {
            tail.push(h.clone());
            false
        }
    });
    ranked.extend(tail);
    let mut used = HashSet::new();
    let mut labels = vec![];
    let mut sources = String::new();
    let available = (ctx - (ctx / 3).min(4096)) as usize;
    let mut left = available.saturating_sub(cost(query) + cost(&ChatMode::Project.system()) + 115);
    for (mandatory, h) in forced
        .into_iter()
        .map(|h| (true, h))
        .chain(ranked.into_iter().map(|h| (false, h)))
    {
        if !used.insert(h.chunk) {
            continue;
        }
        let fragment = render(&h, labels.len() + 1);
        let Some(remaining) = left.checked_sub(cost(&fragment)) else {
            if mandatory {
                return Err("Selected context exceeds the available budget. Shorten requirements, unpin sources or increase context.".into());
            }
            continue;
        };
        if !mandatory && (labels.len() >= 10 || remaining < available / 6) {
            continue;
        }
        left = remaining;
        labels.push(format!("{} · {}", h.label, h.loc));
        sources.push_str(&fragment);
    }
    let question = if sources.is_empty() {
        query.into()
    } else {
        format!("Reference data only:\n{sources}\nUser request:\n{query}")
    };
    Ok(Context {
        question,
        labels,
        epoch,
    })
}
