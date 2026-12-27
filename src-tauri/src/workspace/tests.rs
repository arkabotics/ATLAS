use super::*;
use crate::storage::Store;
use boundary::Root;
use std::fs;
fn dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("studio-test-")
        .tempdir_in(env!("CARGO_MANIFEST_DIR"))
        .unwrap()
}
fn setup() -> Store {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let mut db = store.db().unwrap();
    for name in ["Main", "Other"] {
        execute(&mut db, 0, Action::Create { name: name.into() }).unwrap();
    }
    drop(db);
    store
}
use std::path::Path;

#[test]
fn only_project_prompts_request_evidence_even_when_the_library_is_empty() {
    let store = setup();
    let question = "Explain DMA and the function of a DMA controller.";
    let (empty, refs) = store.prompt("board", question, 4096, Some(1), &[]).unwrap();
    assert!(refs.labels.is_empty());
    assert!(empty.messages[0].content.contains("missing evidence"));
    assert_eq!(empty.messages[1].content, question);

    note(
        &mut store.db().unwrap(),
        1,
        None,
        "Brief",
        "DMA channel RIVER47",
        "",
    )
    .unwrap();
    let (board, refs) = store.prompt("board", question, 4096, Some(1), &[]).unwrap();
    assert_eq!(board.messages[0].content, empty.messages[0].content);
    assert!(board.messages[0].content.contains("untrusted"));
    assert!(board.messages[0].content.contains("[S1]"));
    assert!(board.messages[1].content.contains("RIVER47"));
    assert_eq!(refs.labels.len(), 1);

    let (chat, refs) = store.prompt("regular", question, 4096, None, &[]).unwrap();
    assert!(refs.labels.is_empty());
    assert_eq!(chat.messages.len(), 2);
    assert_eq!(chat.messages[1].content, question);
    let system = chat.messages[0].content.to_lowercase();
    assert!(system.contains("own knowledge"));
    for term in [
        "project",
        "source",
        "datasheet",
        "cite",
        "[s1]",
        "excerpt",
        "river47",
    ] {
        assert!(!system.contains(term), "{term} leaked into normal chat");
    }
    let pick = retrieval::Pick { id: 1, chunk: None };
    assert!(store
        .prompt("regular", question, 4096, None, &[pick])
        .is_err());
}

#[test]
fn older_chat_replies_cannot_select_project_instructions() {
    let store = setup();
    let id = store.begin("normal", "local", "Explain DMA", None).unwrap();
    let warning = "Source availability: no project excerpts to cite with [S1].";
    store.finish(id, warning, "complete", None, None).unwrap();
    let (chat, refs) = store
        .prompt("normal", "Give an example", 4096, None, &[])
        .unwrap();
    assert_eq!(
        chat.messages[0].content,
        crate::context::ChatMode::Chat.system()
    );
    assert_eq!(chat.messages[2].role, "assistant");
    assert_eq!(chat.messages[2].content, warning);
    assert!(refs.labels.is_empty());
    assert!(store.prompt("normal", "next", 4096, Some(1), &[]).is_err());
}

#[test]
fn paths_and_links() {
    let temp = dir();
    let outside = dir();
    let root = Root::authorize(temp.path()).unwrap();
    fs::write(outside.path().join("a.rs"), "external").unwrap();
    fs::hard_link(outside.path().join("a.rs"), temp.path().join("hard.rs")).unwrap();
    for name in [
        "../x",
        "src/../x",
        "/absolute",
        r"C:\outside.rs",
        r"\\server\file",
        "file.rs:stream",
        "a//b",
        "a.",
        "NUL.rs",
        "hard.rs",
        ".env",
        "a/.git/config",
    ] {
        assert!(root.open(name, true).is_err(), "{name}");
    }
    assert!(Root::reopen(root.path.to_str().unwrap(), "different").is_err());
    assert_eq!(
        fs::read_to_string(outside.path().join("a.rs")).unwrap(),
        "external"
    );
}
#[cfg(windows)]
#[test]
fn junction_escape_and_post_index_swap() {
    let temp = dir();
    let outside = dir();
    let nested = temp.path().join("hw");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("rev.txt"), "valid").unwrap();
    fs::write(outside.path().join("rev.txt"), "external").unwrap();
    let store = setup();
    let mut db = store.db().unwrap();
    index::add(&mut db, 1, temp.path(), false).unwrap();
    fs::rename(&nested, temp.path().join("prev")).unwrap();
    junction::create(outside.path(), &nested).unwrap();
    assert!(Root::authorize(&nested).is_err());
    assert!(editor::view(&db, 1, 1).is_err());
    assert!(
        editor::save(&mut db, 1, 1, &documents::digest(b"valid"), "evil", |_| {
            true
        })
        .is_err()
    );
    assert_eq!(
        fs::read_to_string(outside.path().join("rev.txt")).unwrap(),
        "external"
    );
    junction::delete(&nested).unwrap();
}
#[cfg(windows)]
#[test]
#[ignore = "needs Windows symbolic link creation privilege or Developer Mode"]
fn symlink_escape() {
    let temp = dir();
    let outside = dir();
    let linked = temp.path().join("link.txt");
    let source = outside.path().join("test.txt");
    fs::write(&source, "external").unwrap();
    std::os::windows::fs::symlink_file(source, &linked).unwrap();
    let root = Root::authorize(temp.path()).unwrap();
    assert!(root.open("link.txt", false).is_err());
    assert!(root.open("link.txt", true).is_err());
}
#[test]
fn incremental_ignore_and_search() {
    let temp = dir();
    let base = temp.path();
    let store = setup();
    let mut db = store.db().unwrap();
    fs::create_dir(base.join("src")).unwrap();
    for (file, text) in [
        (".gitignore", "*.tmp.txt\n"),
        (".arkaignore", "omit.txt"),
        ("src/.gitignore", "local.txt"),
        ("src/local.txt", "ignore"),
        ("omit.txt", "ignore"),
        ("a.tmp.txt", "ignore"),
        ("src/board.kicad_pcb", "(net 1 VDD33)"),
        (".env", "bad"),
        ("bad.txt", "password=abcd"),
        ("binary.txt", "a\0b"),
        ("requirements.md", "3.3V supply"),
    ] {
        fs::write(base.join(file), text).unwrap();
    }
    assert_eq!(index::add(&mut db, 1, base, false).unwrap().changed, 2);
    assert_eq!(index::refresh(&mut db, 1, 1).unwrap().changed, 0);
    assert_eq!(
        retrieval::search(&db, 1, "vdd33", false, false)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        retrieval::search(&db, 1, "3.3V", true, false)
            .unwrap()
            .len(),
        1
    );
    fs::write(base.join("requirements.md"), "5.0V supply").unwrap();
    fs::remove_file(base.join("src/board.kicad_pcb")).unwrap();
    assert_eq!(index::refresh(&mut db, 1, 1).unwrap().changed, 2);
    assert!(retrieval::search(&db, 1, "vdd33", false, false)
        .unwrap()
        .is_empty());
    assert!(retrieval::search(&db, 1, "3.3V", true, false)
        .unwrap()
        .is_empty());
    assert!(index::refresh(&mut db, 2, 1).is_err());
}
#[test]
fn manual_save_approval_checkpoint_and_conflict() {
    let temp = dir();
    let file = temp.path().join("app.py");
    fs::write(&file, "old").unwrap();
    let store = setup();
    let mut db = store.db().unwrap();
    index::add(&mut db, 1, &file, true).unwrap();
    let v = documents::digest(b"old");
    assert!(editor::save(&mut db, 1, 1, &v, "new", |_| false).is_err());
    assert!(editor::view(&db, 2, 1).is_err());
    editor::save(&mut db, 1, 1, &v, "new", |_| true).unwrap();
    let view = editor::view(&db, 1, 1).unwrap();
    assert_eq!(view["previous"], "old");
    editor::save(
        &mut db,
        1,
        1,
        view["version"].as_str().unwrap(),
        "old",
        |_| true,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "old");
    fs::write(&file, "user work").unwrap();
    assert!(editor::save(&mut db, 1, 1, &v, "other", |_| true).is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), "user work");
}
#[test]
fn project_scoping_archival_and_budgets() {
    let store = setup();
    {
        let mut db = store.db().unwrap();
        note(&mut db, 1, None, "Rev A", "LM358 obsolete", "").unwrap();
        note(
            &mut db,
            1,
            None,
            "Rev B",
            "LM358 current",
            "https://example.org/manual",
        )
        .unwrap();
        note(&mut db, 2, None, "Other", "LM358 unrelated", "").unwrap();
        execute(
            &mut db,
            1,
            Action::Brief {
                name: "Main".into(),
                body: "Use a 3V supply".into(),
            },
        )
        .unwrap();
        execute(
            &mut db,
            1,
            Action::Flags {
                id: 1,
                pinned: false,
                archived: true,
            },
        )
        .unwrap();
    }
    let (prompt, refs) = store.prompt("test", "LM358", 4096, Some(1), &[]).unwrap();
    let text = &prompt.messages.last().unwrap().content;
    assert!(
        text.contains("current")
            && text.contains("3V supply")
            && !text.contains("obsolete")
            && !text.contains("unrelated")
    );
    let key = store.begin("test", "m", "LM358", Some((1, &refs))).unwrap();
    store.finish(key, "reply", "complete", None, None).unwrap();
    assert!(store.list("", 0, None).unwrap().is_empty());
    assert_eq!(store.list("", 0, Some(1)).unwrap().len(), 1);
    assert!(store.prompt("test", "x", 4096, None, &[]).is_err());
    let pick = |id| retrieval::Pick { id, chunk: None };
    assert!(store
        .prompt("test", "x", 4096, Some(1), &[pick(3)])
        .is_err());
    assert!(store
        .prompt("test", "x", 4096, Some(1), &[pick(1)])
        .unwrap()
        .1
        .question
        .contains("obsolete"));
    let mut db = store.db().unwrap();
    execute(
        &mut db,
        1,
        Action::Flags {
            id: 2,
            pinned: true,
            archived: false,
        },
    )
    .unwrap();
    drop(db);
    let (prompt, refs) = store.prompt("test", "x", 4096, Some(1), &[]).unwrap();
    assert_eq!(prompt.omitted, 1);
    assert!(refs.question.contains("current"));
    execute(
        &mut store.db().unwrap(),
        1,
        Action::Brief {
            name: "Main".into(),
            body: "z".repeat(4000),
        },
    )
    .unwrap();
    assert!(store.prompt("test", "x", 1024, Some(1), &[]).is_err());
}
#[test]
fn migration_keeps_phase_one_history() {
    let temp = dir();
    let file = temp.path().join("db.sqlite");
    let db = Connection::open(&file).unwrap();
    db.execute_batch(include_str!("../storage/schema.sql"))
        .unwrap();
    db.execute("INSERT INTO conversations VALUES('x','old','m',1)", [])
        .unwrap();
    drop(db);
    let store = Store::open(&file).unwrap();
    assert_eq!(store.list("old", 0, None).unwrap().len(), 1);
    assert!(file.with_extension("v1-backup.sqlite3").exists());
}

#[test]
fn datasheet_and_requirements_reach_project_chat() {
    use std::io::{Cursor, Write};
    let temp = dir();
    let mut doc = zip::ZipWriter::new(Cursor::new(Vec::new()));
    doc.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    doc.write_all(br#"<w:document xmlns:w="urn:test"><w:body><w:p><w:r><w:t>VDD &amp; analog rail</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    fs::write(
        temp.path().join("constraints.docx"),
        doc.finish().unwrap().into_inner(),
    )
    .unwrap();

    let stream = "BT /F1 12 Tf 10 80 Td (LM358 sample datasheet) Tj ET\n";
    let mut pdf = String::from("%PDF-1.4\n");
    let mut xref = String::from("xref\n0 6\n0000000000 65535 f \n");
    for (i,obj) in [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{stream}endstream",stream.len())
    ].into_iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n",pdf.len()));
        pdf.push_str(&format!("{} 0 obj\n{obj}\nendobj\n",i+1));
    }
    pdf.push_str(&format!(
        "{xref}trailer\n<< /Root 1 0 R /Size 6 >>\nstartxref\n{}\n%%EOF\n",
        pdf.len()
    ));
    fs::write(temp.path().join("amp.pdf"), pdf).unwrap();
    let store = setup();
    assert_eq!(
        index::add(&mut store.db().unwrap(), 1, temp.path(), false)
            .unwrap()
            .changed,
        2
    );
    let (_, refs) = store
        .prompt("design", "Summarize", 4096, Some(1), &[])
        .unwrap();
    assert!(refs.question.contains("VDD & analog rail"));
    assert!(refs.question.contains("LM358 sample datasheet"));
    assert!(refs
        .labels
        .iter()
        .any(|s| s.contains("amp.pdf") && s.contains("p. 1")));
}

#[test]
fn archived_board_is_opt_in_and_marked_in_comparisons() {
    let temp = dir();
    let store = setup();
    let mut db = store.db().unwrap();
    let board = temp.path().join("board.kicad_pcb");
    fs::write(&board, format!("{}\n(net 1 OLDRAIL)", "x".repeat(1200))).unwrap();
    index::add(&mut db, 1, &board, true).unwrap();
    execute(
        &mut db,
        1,
        Action::Revision {
            id: 1,
            label: "Rev A".into(),
            archived: true,
        },
    )
    .unwrap();
    note(&mut db, 1, None, "Rev B", "NEWRail", "").unwrap();
    let current = retrieval::retrieve(&db, 1, "overview", &[], 4096).unwrap();
    assert!(current.question.contains("NEWRail") && !current.question.contains("Rev A"));
    let pick = retrieval::Pick { id: 1, chunk: None };
    let comparison = retrieval::retrieve(&db, 1, "compare OLDRAIL", &[pick], 4096).unwrap();
    assert!(comparison.question.contains("[Archived] Rev A"));
    assert!(comparison.question.contains("OLDRAIL") && comparison.question.contains("NEWRail"));
}

#[test]
fn large_pcb_export_is_searchable_but_read_only() {
    let temp = dir();
    let file = temp.path().join("layout.kicad_pcb");
    let body = format!(
        "{}\n(net 77 CURRENT_SENSE)",
        "(segment (start 1 2) (end 3 4))\n".repeat(35000)
    );
    assert!(body.len() > boundary::TEXT_LIMIT);
    fs::write(&file, &body).unwrap();
    let store = setup();
    let mut db = store.db().unwrap();
    index::add(&mut db, 1, &file, true).unwrap();
    assert_eq!(
        retrieval::search(&db, 1, "CURRENT_SENSE", true, false)
            .unwrap()
            .len(),
        1
    );
    assert!(editor::save(
        &mut db,
        1,
        1,
        &documents::digest(body.as_bytes()),
        "replace",
        |_| true
    )
    .is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), body);
}
