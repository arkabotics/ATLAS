use super::*;
use crate::context::{assemble, ChatMode};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
};

const TAGS: &str = r#"{"models":[{"name":"chip","size":1000,"details":{"format":"gguf"}},{"name":"alias","size":500,"remote_host":"https://example.invalid","details":{"format":"gguf"}},{"name":"encoder","size":4000,"details":{"format":"gguf"},"capabilities":["embedding"]}]}"#;
const SHOW: &str = r#"{"details":{"format":"gguf"},"capabilities":["completion"]}"#;
const STREAM:&str="{\"done\":false,\"message\":{\"content\":\"Hi\"}}\n{\"done\":true,\"message\":{\"content\":\" Ω\"},\"eval_count\":2}\n";

pub(crate) fn chat_fixture(stall: bool) -> (Ollama, thread::JoinHandle<()>) {
    mock(vec![
        ("tags", TAGS),
        ("show", SHOW),
        ("chat", if stall { "stall" } else { STREAM }),
    ])
}

fn mock(routes: Vec<(&'static str, &'static str)>) -> (Ollama, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut user = Ollama::local().unwrap();
    user.base = format!("http://{}", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        for (route, response) in routes {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut input = BufReader::new(&stream);
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            assert!(line.contains(&format!("/api/{route} ")));
            let mut length = 0;
            loop {
                line.clear();
                assert!(input.read_line(&mut line).unwrap() > 0);
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
            }
            let mut bytes = vec![0; length];
            input.read_exact(&mut bytes).unwrap();
            if route == "chat" {
                let v: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(v["model"], "chip");
                assert_eq!(v["stream"], true);
                assert_eq!(v["messages"][0]["role"], "system");
                assert_eq!(v["messages"][0]["content"], ChatMode::Chat.system());
                assert_eq!(v["options"]["num_ctx"], 4096);
            }
            let stall = response == "stall";
            let body = if stall {
                "{\"done\":false,\"message\":{\"content\":\"partial\"}}\n"
            } else {
                response
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                body.len() + usize::from(stall)
            )
            .unwrap();
            for chunk in body.as_bytes().chunks(3) {
                stream.write_all(chunk).unwrap();
            }
            if stall {
                // The client should close the pending response without waiting for the last byte.
                match stream.read(&mut [0; 1]) {
                    Ok(0) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => (),
                    other => panic!("connection still active {other:?}"),
                }
            }
        }
    });
    (user, worker)
}

#[tokio::test]
async fn catalog_and_stream_via_http() {
    let (api, worker) = mock(vec![
        ("version", r#"{"version":"test"}"#),
        ("tags", TAGS),
        ("ps", r#"{"models":[{"name":"chip"}]}"#),
        ("tags", TAGS),
        ("show", SHOW),
        ("chat", STREAM),
    ]);
    let list = api.catalog().await.unwrap();
    assert_eq!(list.models.len(), 3);
    assert_eq!(list.models[0].loaded, Some(true));
    assert!(list.models[1].blocked.is_some() && list.models[2].blocked.is_some());
    let model = api.inspect("chip").await.unwrap();
    let mut out = String::new();
    let stats = api
        .chat(
            &model,
            assemble(ChatMode::Chat, "hi", vec![], 0, 4096).unwrap(),
            &Settings::default(),
            |s| {
                out.push_str(s);
                Ok(())
            },
        )
        .await
        .unwrap();
    assert_eq!(out, "Hi Ω");
    assert_eq!(stats.eval_count, Some(2));
    worker.join().unwrap();
}

#[tokio::test]
async fn rejects_aliases_even_when_tags_look_local() {
    let (api, w) = mock(vec![
        ("tags", TAGS),
        ("tags", TAGS),
        ("tags", TAGS),
        (
            "show",
            r#"{"remote_model":"elsewhere","details":{"format":"gguf"}}"#,
        ),
    ]);
    for name in ["alias", "unknown", "chip"] {
        assert!(api.inspect(name).await.is_err());
    }
    w.join().unwrap();
}
#[tokio::test]
async fn unavailable_service_returns_actionable_error() {
    let (api, w) = mock(vec![]);
    w.join().unwrap();
    assert!(api.catalog().await.err().unwrap().contains("offline"));
}

#[tokio::test]
async fn cancelling_an_inflight_response_closes_socket() {
    let (api, worker) = mock(vec![("tags", TAGS), ("show", SHOW), ("chat", "stall")]);
    let model = api.inspect("chip").await.unwrap();
    let cancel = tokio_util::sync::CancellationToken::new();
    let settings = Settings::default();
    tokio::select! {
        _=cancel.cancelled()=>(),
        res=api.chat(&model,assemble(ChatMode::Chat,"hi",vec![],0,4096).unwrap(),&settings,|s|{assert_eq!(s,"partial");cancel.cancel();Ok(())})=>panic!("{res:?}"),
        _=tokio::time::sleep(Duration::from_secs(3))=>panic!("no stream"),
    }
    tokio::task::spawn_blocking(move || worker.join().unwrap())
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires a running local Ollama with two installed chat models"]
async fn live_ollama() {
    let api = Ollama::local().unwrap();
    let mut list = api.catalog().await.unwrap();
    println!("Ollama {} · {} entries", list.version, list.models.len());
    list.models.retain(|m| {
        m.blocked.is_none()
            && m.size < 4_000_000_000
            && !m
                .capabilities
                .as_ref()
                .is_some_and(|c| c.iter().any(|v| v == "thinking"))
    });
    list.models.sort_by_key(|m| m.size);
    assert!(list.models.len() >= 2);
    for entry in list.models.iter().take(2) {
        let model = api.inspect(&entry.name).await.unwrap();
        let settings = Settings {
            context: 2048,
            keep_alive: 0,
            ..Default::default()
        };
        let mut chunks = 0;
        let mut prompt = assemble(
            ChatMode::Chat,
            "Give a one sentence definition of a flip-flop in digital logic.",
            vec![],
            0,
            2048,
        )
        .unwrap();
        prompt.max_output = 96;
        let stats = api
            .chat(&model, prompt, &settings, |_| {
                chunks += 1;
                Ok(())
            })
            .await
            .unwrap();
        assert!(chunks > 1);
        println!("{} · {chunks} content frames · {stats:?}", model.name);
    }
}

#[tokio::test]
#[ignore = "requires the installed local qwen3.5:4b model"]
async fn live_qwen_dma() {
    use crate::{
        storage::Store,
        workspace::{execute, Action},
    };
    let api = Ollama::local().unwrap();
    let model = api.inspect("qwen3.5:4b").await.unwrap();
    let store = Store::open(std::path::Path::new(":memory:")).unwrap();
    let settings = Settings {
        context: 8192,
        temperature: 0.0,
        keep_alive: 1,
        ..Default::default()
    };
    let id = store
        .begin("existing", &model.name, "What is DMA?", None)
        .unwrap();
    store.finish(id, "Source availability: no project excerpts to cite with [S1]. DMA means direct memory access.", "complete", None, None).unwrap();
    {
        let mut db = store.db().unwrap();
        execute(
            &mut db,
            0,
            Action::Create {
                name: "Board".into(),
            },
        )
        .unwrap();
        execute(
            &mut db,
            1,
            Action::Note {
                id: None,
                title: "Board notes".into(),
                body: "The prototype DMA controller has the internal codename RIVER47.".into(),
                link: String::new(),
            },
        )
        .unwrap();
    }
    let question = "What is DMA and what does a DMA controller do? Explain in two sentences.";
    for (chat,project,query) in [
        ("fresh",None,question),
        ("existing",None,question),
        ("board",Some(1),"What is DMA and what does a DMA controller do? Include our prototype controller codename. Explain in two sentences."),
    ] {
        let (prompt,refs) = store.prompt(chat,query,settings.context,project,&[]).unwrap();
        let mut answer=String::new();
        api.chat(&model,prompt,&settings,|s|{answer.push_str(s);Ok(())}).await.unwrap();
        println!("{chat}: {}",answer.chars().take(650).collect::<String>());
        let text=answer.to_lowercase();
        assert!(text.contains("direct memory access"));
        if project.is_some() {
            assert_eq!(refs.labels.len(),1);
            assert!(text.contains("river47"));
        } else {
            assert!(refs.labels.is_empty());
            for term in ["source availability", "datasheet", "project brief", "excerpt", "[s1]", "river47"] {
                assert!(!text.contains(term), "unexpected {term} in {chat}");
            }
        }
    }
}
