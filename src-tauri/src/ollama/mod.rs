mod stream;
use crate::context::{Prompt, Settings};
use reqwest::{Client, RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
pub use stream::Metrics;

const LOCAL: &str = "http://127.0.0.1:11434";
pub struct Ollama {
    base: String,
    client: Client,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Model {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub details: Details,
    pub capabilities: Option<Vec<String>>,
    #[serde(skip_serializing)]
    remote_host: Option<String>,
    #[serde(skip_serializing)]
    remote_model: Option<String>,
    #[serde(skip_serializing)]
    model: Option<String>,
    #[serde(skip_deserializing)]
    pub blocked: Option<String>,
    #[serde(skip_deserializing)]
    pub loaded: Option<bool>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Details {
    parameter_size: Option<String>,
    quantization_level: Option<String>,
    pub context_length: Option<u32>,
    family: Option<String>,
    format: Option<String>,
}
#[derive(Deserialize)]
struct Tags {
    models: Vec<Model>,
}
#[derive(Serialize)]
pub struct Catalog {
    version: String,
    pub models: Vec<Model>,
}

fn remote_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains(":cloud")
        || lower.contains("-cloud")
        || lower.contains("ollama.com/")
        || lower.contains("://")
}
fn incompatible(caps: &[String]) -> bool {
    !caps.is_empty() && !caps.iter().any(|s| s == "completion")
}
impl Model {
    fn restriction(&self) -> Option<String> {
        if self.remote_host.is_some()
            || self.remote_model.is_some()
            || remote_name(&self.name)
            || self.model.as_deref().is_some_and(remote_name)
        {
            Some("Cloud model".into())
        } else if self.details.format.as_deref().unwrap_or("").is_empty() || self.size == 0 {
            Some("Local weights unverified".into())
        } else if self.capabilities.as_deref().is_some_and(incompatible) {
            Some("No chat support".into())
        } else {
            None
        }
    }
}

fn network(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "Ollama timed out. Try a smaller model or shorter context.".into()
    } else if e.is_connect() {
        "Ollama is offline. Start Ollama on 127.0.0.1:11434, then refresh.".into()
    } else {
        "The Ollama connection was interrupted. Refresh and retry.".into()
    }
}
fn provider_error(e: &str) -> String {
    let lower = e.to_lowercase();
    if [
        "out of memory",
        "more system memory",
        "allocate memory",
        "insufficient memory",
        "cuda malloc",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        "Insufficient memory. Select a smaller model or use the Low memory preset.".into()
    } else {
        format!(
            "Ollama reported an error. {}",
            e.chars().take(360).collect::<String>()
        )
    }
}

async fn body(mut reply: Response) -> Result<Value, String> {
    let mut bytes = Vec::new();
    while let Some(part) = reply.chunk().await.map_err(network)? {
        if bytes.len() + part.len() > 8 * 1024 * 1024 {
            return Err("Ollama metadata exceeds 8 MiB.".into());
        }
        bytes.extend_from_slice(&part);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Invalid JSON from Ollama.".into())
}
async fn send(request: RequestBuilder) -> Result<Response, String> {
    let response = request.send().await.map_err(network)?;
    let status = response.status();
    if !status.is_success() {
        let v = body(response).await.unwrap_or_default();
        return Err(provider_error(
            v["error"].as_str().unwrap_or(&status.to_string()),
        ));
    }
    Ok(response)
}

impl Ollama {
    pub fn local() -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(3))
            .read_timeout(Duration::from_secs(120))
            .build()?;
        Ok(Self {
            client,
            base: LOCAL.to_string(),
        })
    }
    async fn get(&self, route: &str) -> Result<Value, String> {
        body(
            send(
                self.client
                    .get(format!("{}/api/{route}", self.base))
                    .timeout(Duration::from_secs(6)),
            )
            .await?,
        )
        .await
    }
    async fn tags(&self) -> Result<Vec<Model>, String> {
        let mut list = serde_json::from_value::<Tags>(self.get("tags").await?)
            .map_err(|_| "Invalid Ollama catalog.")?
            .models;
        for m in &mut list {
            m.blocked = m.restriction();
        }
        Ok(list)
    }
    pub async fn catalog(&self) -> Result<Catalog, String> {
        let v = self.get("version").await?;
        let version = v["version"]
            .as_str()
            .ok_or("Invalid Ollama version response.")?
            .to_string();
        let mut models = self.tags().await?;
        if let Ok(ps) = self.get("ps").await {
            if let Some(running) = ps["models"].as_array() {
                for m in &mut models {
                    m.loaded = Some(running.iter().any(|r| r["name"] == m.name));
                }
            }
        }
        Ok(Catalog { version, models })
    }

    // Fetch fresh metadata before *every* prompt. Never trust a webview-supplied model name.
    pub async fn inspect(&self, name: &str) -> Result<Model, String> {
        let mut model = self
            .tags()
            .await?
            .into_iter()
            .find(|m| m.name == name)
            .ok_or("Model no longer installed. Refresh the model list.")?;
        if let Some(reason) = &model.blocked {
            return Err(format!("{reason}. Choose a local chat model."));
        }
        let data = body(
            send(
                self.client
                    .post(format!("{}/api/show", self.base))
                    .timeout(Duration::from_secs(15))
                    .json(&json!({"model":name})),
            )
            .await?,
        )
        .await?;
        if !data["remote_host"].is_null()
            || !data["remote_model"].is_null()
            || data["details"]["format"].as_str().is_none_or(str::is_empty)
        {
            return Err(
                "Ollama could not verify local weights. Chat is disabled for this model.".into(),
            );
        }
        if !data["capabilities"].is_null() {
            model.capabilities = Some(
                serde_json::from_value(data["capabilities"].clone())
                    .map_err(|_| "Invalid model capabilities.")?,
            );
        }
        if let Some(reason) = model.restriction() {
            return Err(reason);
        }
        if model.details.context_length.is_none() {
            model.details.context_length = data["model_info"]
                .as_object()
                .and_then(|o| o.iter().find(|(k, _)| k.ends_with(".context_length")))
                .and_then(|(_, v)| v.as_u64())
                .and_then(|n| n.try_into().ok());
        }
        Ok(model)
    }

    pub async fn chat(
        &self,
        model: &Model,
        prompt: Prompt,
        settings: &Settings,
        mut sink: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<Metrics, String> {
        let started = Instant::now();
        let request = json!({
            "model":model.name,"messages":prompt.messages,"stream":true,
            "keep_alive":format!("{}m",settings.keep_alive),
            "options":{"num_ctx":settings.context,"num_predict":prompt.max_output,"temperature":settings.temperature}
        });
        let mut reply = send(
            self.client
                .post(format!("{}/api/chat", self.base))
                .timeout(Duration::from_secs(900))
                .json(&request),
        )
        .await?;
        let mut decoder = stream::Decoder::default();
        let mut first = None;
        let mut consume = |delta: &str| {
            first.get_or_insert_with(|| started.elapsed().as_millis() as u64);
            sink(delta)
        };
        while let Some(chunk) = reply.chunk().await.map_err(network)? {
            if decoder.push(&chunk, &mut consume)? {
                break;
            }
        }
        let mut stats = decoder.finish(&mut consume)?;
        if first.is_none() {
            return Err(
                "No visible answer returned. Try increasing context or switching models.".into(),
            );
        }
        stats.first_token_ms = first;
        stats.omitted_turns = prompt.omitted;
        stats.context = settings.context;
        Ok(stats)
    }
}

#[cfg(test)]
pub(crate) mod tests;
