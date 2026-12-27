//! Runs the same application service in consecutive processes, with a private database
//! and a deterministic provider. No access to the user's Ollama or Studio data.
use super::*;
use crate::ollama::tests::chat_fixture;
use std::{env, path::Path, process::Command};

const ID: &str = "b36cff10-bc8e-4df2-8276-7ec60bfa3561";
const CHILD: &str = "ARKABOTICS_TEST_SESSION";
const TEST: &str = "studio::tests::restart::across_processes";

#[test]
fn across_processes() {
    if let Ok(mode) = env::var(CHILD) {
        let root = env::current_dir().unwrap();
        assert!(
            root.starts_with(env::temp_dir())
                && root
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("arkabotics-session-")
        );
        let path = root.join("test.sqlite");
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(run_stage(&path, &mode));
        return;
    }
    let root = env::temp_dir().join(format!(
        "arkabotics-session-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    for mode in ["generate", "cancel", "verify"] {
        let result = Command::new(env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture"])
            .current_dir(&root)
            .env(CHILD, mode)
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{mode} failed. {} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
    std::fs::remove_file(root.join("test.sqlite")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

async fn run_stage(path: &Path, mode: &str) {
    let db = Store::open(path).unwrap();
    let turns = serde_json::to_value(db.turns(ID, None).unwrap()).unwrap();
    if mode != "generate" {
        assert_eq!(turns[0]["question"], "Explain a gate");
        assert_eq!(turns[0]["answer"], "Hi Ω");
        assert_eq!(turns[0]["status"], "complete");
        assert_eq!(turns[0]["metrics"]["eval_count"], 2);
        assert_eq!(db.list("gate", 0, None).unwrap().len(), 1);
    }
    if mode == "verify" {
        assert_eq!(turns[1]["status"], "cancelled");
        assert_eq!(turns[1]["answer"], "partial");
        assert_eq!(
            db.prompt(ID, "next", 4096, None, &[])
                .unwrap()
                .0
                .messages
                .len(),
            4
        );
        return;
    }
    let cancel = mode == "cancel";
    let (provider, thread) = chat_fixture(cancel);
    let studio = Studio {
        db,
        provider,
        slot: Slot::default(),
    };
    let request = Request {
        project: None,
        picks: vec![],
        request_id: ID.into(),
        conversation: ID.into(),
        model: "chip".into(),
        question: "Explain a gate".into(),
        confirmed_sensitive: false,
    };
    let mut updates = vec![];
    studio
        .respond(request, |update| {
            if cancel && matches!(update, Update::Text(_)) {
                assert!(studio.slot.stop(ID));
            }
            updates.push(serde_json::to_value(update).unwrap());
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(updates[0]["kind"], "started");
    assert_eq!(updates[1]["kind"], "text");
    assert_eq!(updates[1]["value"], if cancel { "partial" } else { "Hi" });
    tokio::task::spawn_blocking(move || thread.join().unwrap())
        .await
        .unwrap();
}
