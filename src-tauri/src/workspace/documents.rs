use super::{
    boundary::{DOC_LIMIT, TEXT_LIMIT},
    Result,
};
use sha1::Digest;
use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

pub fn digest(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            use std::fmt::Write;
            let _ = write!(out, "{b:02x}");
            out
        })
}

pub fn format(name: &str) -> Option<(&'static str, usize)> {
    let lower = name.to_lowercase();
    let ext = lower.rsplit(['.', '/']).next()?;
    match ext {
        "pdf" => Some(("pdf", DOC_LIMIT)),
        "docx" => Some(("docx", DOC_LIMIT)),
        "kicad_pcb" | "kicad_sch" | "kicad_sym" | "brd" | "sch" | "gbr" | "net" => {
            Some(("design", 8 * TEXT_LIMIT))
        }
        "txt" | "md" | "mdx" | "rst" | "tex" | "csv" | "tsv" | "json" | "jsonc" | "yaml"
        | "yml" | "toml" | "xml" | "ini" | "cfg" | "conf" | "sql" | "rs" | "py" | "pyi" | "js"
        | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "html" | "css" | "scss" | "java" | "kt" | "go"
        | "c" | "cc" | "h" | "hpp" | "cpp" | "cs" | "swift" | "sh" | "ps1" | "rb" | "lua" | "s"
        | "asm" | "ino" | "v" | "vh" | "sv" | "svh" | "vhd" | "vhdl" | "xdc" | "sdc" | "tcl"
        | "mk" | "cmake" | "makefile" | "dockerfile" | "readme" | "license" | "kicad_pro"
        | "kicad_mod" | "bom" | "drl" | "cir" | "spice" | "lib" | "asc" | "log" => {
            Some(("text", TEXT_LIMIT))
        }
        _ => None,
    }
}
pub struct Chunk {
    pub loc: String,
    pub text: String,
}
fn word(bytes: &[u8]) -> Result<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid Word file.")?;
    let file = zip
        .by_name("word/document.xml")
        .map_err(|_| "Missing Word document.")?;
    let mut data = String::new();
    file.take(8_388_609)
        .read_to_string(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 8_388_608 {
        return Err("Word XML exceeds 8 MiB.".into());
    }
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(&data);
    let mut output = String::new();
    let mut inside = false;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Eof => break,
            Event::Start(e) if e.local_name().as_ref() == "t" => inside = true,
            Event::End(e) if e.local_name().as_ref() == "t" => inside = false,
            Event::End(e) if e.local_name().as_ref() == "p" => output.push('\n'),
            Event::Text(e) if inside => output.push_str(e.as_ref()),
            Event::GeneralRef(e) if inside => {
                let escaped = format!("&{};", e.as_ref());
                output.push_str(&quick_xml::escape::unescape(&escaped).map_err(|e| e.to_string())?);
            }
            _ => (),
        }
    }
    Ok(output)
}
pub fn extract(kind: &str, bytes: &[u8]) -> Result<Vec<Chunk>> {
    let pages = match kind {
        "pdf" => pdf_extract::extract_text_from_mem_by_pages(bytes)
            .map_err(|_| "Cannot read this PDF.")?,
        "docx" => vec![word(bytes)?],
        _ => vec![std::str::from_utf8(bytes)
            .map_err(|_| "Only UTF-8 text is supported.")?
            .to_owned()],
    };
    if kind != "design"
        && (pages.len() > 1500 || pages.iter().map(String::len).sum::<usize>() > 4 * TEXT_LIMIT)
    {
        return Err("Extracted document exceeds 1,500 pages or 4 MiB.".into());
    }
    let mut result = vec![];
    for (i, page) in pages.iter().enumerate() {
        if page.contains('\0') || secret(page) {
            return Err("Binary data or credentials detected.".into());
        }
        let mut first = 1;
        let mut last = 1;
        let mut buf = String::new();
        for (j, line) in page.lines().enumerate() {
            for ch in line.chars().chain(['\n']) {
                if buf.len() >= 1000 || j + 1 >= first + 48 {
                    result.push(Chunk {
                        loc: location(kind, i, first, last),
                        text: std::mem::take(&mut buf),
                    });
                    first = j + 1;
                }
                last = j + 1;
                buf.push(ch);
            }
        }
        if !buf.trim().is_empty() {
            result.push(Chunk {
                loc: location(kind, i, first, last),
                text: buf,
            });
        }
    }
    if result.len() > (if kind == "design" { 16000 } else { 8000 }) {
        return Err("Too many source fragments.".into());
    }
    if result.is_empty() && kind != "text" {
        return Err("No extractable text. Scanned PDFs require OCR.".into());
    }
    Ok(result)
}
fn location(kind: &str, page: usize, first: usize, last: usize) -> String {
    if kind == "pdf" {
        format!("p. {}", page + 1)
    } else {
        format!("L{first}–{last}")
    }
}
pub fn secret(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [
        "private key-----",
        "sk-proj-",
        "ghp_",
        "aws_secret_access_key=",
        "authorization: bearer ",
        "password=",
        "api_key=",
        "secret_key=",
    ]
    .iter()
    .any(|p| lower.contains(p))
}

// Compare regular files to the local, uncompressed v2/v3 SHA-1 Git index.
// Avoid Git configuration, hooks, external filters and child processes.
pub type Git = HashMap<String, [u8; 20]>;
pub fn read_index(data: &[u8]) -> Option<Git> {
    if !data.starts_with(b"DIRC")
        || !matches!(u32::from_be_bytes(data.get(4..8)?.try_into().ok()?), 2 | 3)
    {
        return None;
    }
    let count = u32::from_be_bytes(data.get(8..12)?.try_into().ok()?);
    if count > 100_000 {
        return None;
    }
    let mut cursor = 12;
    let mut entries = Git::new();
    for _ in 0..count {
        let entry = data.get(cursor..)?;
        let offset = if entry.get(60)? & 0x40 != 0 { 64 } else { 62 };
        let end = entry.get(offset..)?.iter().position(|c| *c == 0)? + offset;
        let path = std::str::from_utf8(entry.get(offset..end)?).ok()?;
        entries.insert(path.into(), entry.get(40..60)?.try_into().ok()?);
        cursor += (end + 1).next_multiple_of(8);
    }
    Some(entries)
}
pub fn status(git: &Git, path: &str, bytes: &[u8]) -> Option<&'static str> {
    let Some(oid) = git.get(path) else {
        return Some("Untracked");
    };
    let mut hash = sha1::Sha1::new();
    hash.update(format!("blob {}\0", bytes.len()));
    hash.update(bytes);
    (hash.finalize().as_slice() != oid).then_some("Differs from index")
}
