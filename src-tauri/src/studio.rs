use crate::{
    context::Settings,
    ollama::{Catalog, Model, Ollama},
    storage::{Conversation, Store, Turn},
};
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, time::Instant};
use tauri::{ipc::Channel, Manager, State};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct Slot(Mutex<Option<(String, CancellationToken)>>);
struct Session<'a> {
    slot: &'a Slot,
    cancel: CancellationToken,
}
impl Drop for Session<'_> {
    fn drop(&mut self) {
        if let Ok(mut lock) = self.slot.0.lock() {
            *lock = None;
        }
    }
}
impl Slot {
    fn claim(&self, key: String) -> Result<Session<'_>, String> {
        let mut slot = self.0.lock().map_err(|_| "Session lock failed.")?;
        if slot.is_some() {
            return Err("Another generation is active.".into());
        }
        let cancel = CancellationToken::new();
        *slot = Some((key, cancel.clone()));
        Ok(Session { slot: self, cancel })
    }
    fn stop(&self, key: &str) -> bool {
        if let Ok(slot) = self.0.lock() {
            if let Some((active, token)) = slot.as_ref() {
                if active == key {
                    token.cancel();
                    return true;
                }
            }
        }
        false
    }
}

struct Studio {
    db: Store,
    provider: Ollama,
    slot: Slot,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    project: Option<i64>,
    #[serde(default)]
    picks: Vec<crate::workspace::retrieval::Pick>,
    request_id: String,
    conversation: String,
    model: String,
    question: String,
    confirmed_sensitive: bool,
}
#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
enum Update {
    Started(usize),
    Text(String),
}
pub(crate) fn sensitive(input: &str) -> bool {
    let lower = input.to_lowercase();
    [
        "private key-----",
        "api_key",
        "api-key",
        "password=",
        "password:",
        "bearer ",
        "sk-proj-",
        "ghp_",
        "access_token",
        "secret_key",
    ]
    .iter()
    .any(|s| lower.contains(s))
}

impl Studio {
    async fn respond(
        &self,
        req: Request,
        mut emit: impl FnMut(Update) -> Result<(), String>,
    ) -> Result<(), String> {
        if req.conversation.len() != 36
            || !req
                .conversation
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == '-')
            || req.request_id.len() != 36
            || req.model.len() > 256
            || req.question.len() > 131072
        {
            return Err("Invalid chat request.".into());
        }
        if !req.confirmed_sensitive && sensitive(&req.question) {
            return Err("CONFIRM_SENSITIVE".into());
        }
        let session = self.slot.claim(req.request_id)?;
        let mut settings = self.db.preferences()?;
        let model = tokio::select! {
            biased;
            _=session.cancel.cancelled()=>return Err("Stopped before generation.".into()),
            m=self.provider.inspect(&req.model)=>m?,
        };
        if let Some(limit) = model.details.context_length {
            settings.context = settings.context.min(limit);
            if settings.context < 1024 {
                return Err("This model has too little context for chat.".into());
            }
        }
        let (prompt, mut refs) = self.db.prompt(
            &req.conversation,
            &req.question,
            settings.context,
            req.project,
            &req.picks,
        )?;
        // One-off attachments may explicitly include a superseded revision.
        if !req.picks.is_empty() {
            refs.epoch = -refs.epoch;
        }
        let turn = self.db.begin(
            &req.conversation,
            &req.model,
            &req.question,
            req.project.map(|p| (p, &refs)),
        )?;
        emit(Update::Started(prompt.omitted))?;
        let mut answer = String::new();
        let mut pending = String::new();
        let mut flush = Instant::now();
        let result = tokio::select! {
            biased;
            _=session.cancel.cancelled()=>None,
            result=self.provider.chat(&model,prompt,&settings,|text|{
                if answer.len()+text.len()>512*1024 {return Err("Reply exceeded 512 KiB.".into());}
                let first=answer.is_empty();
                answer.push_str(text);
                pending.push_str(text);
                if first || flush.elapsed().as_millis()>=32 {
                    emit(Update::Text(std::mem::take(&mut pending)))?;
                    flush=Instant::now();
                }
                Ok(())
            })=>Some(result),
        };
        if !pending.is_empty() {
            let _ = emit(Update::Text(pending));
        }
        match result {
            None => self.db.finish(turn, &answer, "cancelled", None, None),
            Some(Err(e)) => self.db.finish(turn, &answer, "failed", Some(&e), None),
            Some(Ok(stats)) => self
                .db
                .finish(turn, &answer, "complete", None, Some(&stats)),
        }
    }
}

#[tauri::command]
async fn catalog(app: State<'_, Studio>) -> Result<Catalog, String> {
    app.provider.catalog().await
}
#[tauri::command]
async fn inspect(app: State<'_, Studio>, name: String) -> Result<Model, String> {
    app.provider.inspect(&name).await
}
#[tauri::command]
async fn generate(
    app: State<'_, Studio>,
    request: Request,
    updates: Channel<Update>,
) -> Result<(), String> {
    app.respond(request, |u| {
        updates
            .send(u)
            .map_err(|_| "Chat window disconnected.".into())
    })
    .await
}
#[tauri::command]
fn cancel(app: State<'_, Studio>, key: String) -> bool {
    app.slot.stop(&key)
}
#[tauri::command]
fn preferences(app: State<'_, Studio>) -> Result<Settings, String> {
    app.db.preferences()
}
#[tauri::command]
fn save_preferences(app: State<'_, Studio>, settings: Settings) -> Result<(), String> {
    app.db.save(settings)
}
#[tauri::command]
async fn conversations(
    app: State<'_, Studio>,
    query: String,
    offset: u32,
    project: Option<i64>,
) -> Result<Vec<Conversation>, String> {
    app.db.list(&query, offset, project)
}
#[tauri::command]
async fn workspace(
    app: tauri::AppHandle,
    project: i64,
    action: crate::workspace::Action,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let studio = app.state::<Studio>();
        let _guard = studio.slot.claim(String::new())?;
        let path = app
            .path()
            .app_local_data_dir()
            .map_err(|e| e.to_string())?
            .join("studio.sqlite3");
        let store = Store::open(&path).map_err(crate::storage::db_error)?;
        let mut db = store.db()?;
        crate::workspace::execute(&mut db, project, action)
    })
    .await
    .map_err(|_| "Workspace operation interrupted.".to_string())?
}
#[tauri::command]
async fn turns(
    app: State<'_, Studio>,
    id: String,
    before: Option<i64>,
) -> Result<Vec<Turn>, String> {
    app.db.turns(&id, before)
}
#[tauri::command]
fn remove(app: State<'_, Studio>, id: String) -> Result<(), String> {
    let _guard = app.slot.claim(String::new())?;
    app.db.remove(&id)
}
#[tauri::command]
fn rename(app: State<'_, Studio>, id: String, title: String) -> Result<(), String> {
    app.db.rename(&id, &title)
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&folder)?;
            app.manage(Studio {
                db: Store::open(&folder.join("studio.sqlite3"))?,
                provider: Ollama::local()?,
                slot: Slot::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            catalog,
            workspace,
            inspect,
            generate,
            cancel,
            preferences,
            save_preferences,
            conversations,
            turns,
            remove,
            rename
        ])
        .run(tauri::generate_context!())
        .expect("Arkabotics could not start. Check local app data permissions and WebView2.");
}

#[cfg(test)]
mod tests {
    use super::*;
    mod restart;
    #[test]
    fn single_flight_and_scoped_stop() {
        let s = Slot::default();
        let first = s.claim("active".into()).unwrap();
        assert!(s.claim("overlap".into()).is_err());
        assert!(!s.stop("stale"));
        assert!(!first.cancel.is_cancelled());
        assert!(s.stop("active"));
        assert!(first.cancel.is_cancelled());
        drop(first);
        assert!(s.claim("next".into()).is_ok());
    }
    #[test]
    fn credential_like_text_needs_confirmation() {
        assert!(sensitive("Api_key = ..."));
        assert!(!sensitive("Explain a Moore state machine"));
    }

    #[tokio::test]
    #[ignore = "uses one installed chat model with synthetic project memory"]
    async fn live_ollama_project() {
        use crate::workspace::{execute, Action};
        let app = Studio {
            db: Store::open(std::path::Path::new(":memory:")).unwrap(),
            provider: Ollama::local().unwrap(),
            slot: Slot::default(),
        };
        let model = app
            .provider
            .catalog()
            .await
            .unwrap()
            .models
            .into_iter()
            .filter(|m| {
                m.blocked.is_none()
                    && m.size < 4_000_000_000
                    && !m
                        .capabilities
                        .as_ref()
                        .is_some_and(|c| c.iter().any(|v| v == "thinking"))
            })
            .min_by_key(|m| m.size)
            .unwrap();
        app.db
            .save(Settings {
                temperature: 0.0,
                keep_alive: 0,
                context: 2048,
                ..Default::default()
            })
            .unwrap();
        {
            let mut db = app.db.db().unwrap();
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
                    title: "Prototype".into(),
                    body: "The prototype board codename is QUARTZ47.".into(),
                    link: String::new(),
                },
            )
            .unwrap();
        }
        let id = "b36cff10-bc8e-4df2-8276-7ec60bfa3561";
        let req = Request {
            project: Some(1),
            picks: vec![],
            conversation: id.into(),
            request_id: id.into(),
            question: "What is the prototype board codename? Answer with the codename only.".into(),
            model: model.name,
            confirmed_sensitive: false,
        };
        let mut answer = String::new();
        app.respond(req, |update| {
            if let Update::Text(s) = update {
                answer.push_str(&s)
            }
            Ok(())
        })
        .await
        .unwrap();
        let turns = serde_json::to_value(app.db.turns(id, None).unwrap()).unwrap();
        assert_eq!(turns[0]["status"], "complete");
        assert!(turns[0]["sources"][0]
            .as_str()
            .unwrap()
            .contains("Prototype"));
        assert!(answer.to_uppercase().contains("QUARTZ47"));
        println!(
            "{} retrieved the project codename and recorded its source.",
            turns[0]["model"]
        );
    }
}
