use serde::{Deserialize, Serialize};

const LINE_LIMIT: usize = 1024 * 1024;

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Metrics {
    pub total_duration: Option<u64>,
    pub load_duration: Option<u64>,
    pub prompt_eval_count: Option<u64>,
    pub prompt_eval_duration: Option<u64>,
    pub eval_count: Option<u64>,
    pub eval_duration: Option<u64>,
    pub done_reason: Option<String>,
    pub first_token_ms: Option<u64>,
    pub omitted_turns: usize,
    pub context: u32,
}

#[derive(Deserialize)]
struct Frame {
    message: Option<Delta>,
    done: Option<bool>,
    error: Option<String>,
    #[serde(flatten)]
    stats: Report,
}
#[derive(Deserialize)]
struct Report {
    total_duration: Option<u64>,
    load_duration: Option<u64>,
    prompt_eval_count: Option<u64>,
    prompt_eval_duration: Option<u64>,
    eval_count: Option<u64>,
    eval_duration: Option<u64>,
    done_reason: Option<String>,
}
#[derive(Deserialize)]
struct Delta {
    content: String,
    tool_calls: Option<Vec<serde_json::Value>>,
}

#[derive(Default)]
pub struct Decoder {
    pending: Vec<u8>,
    complete: Option<Metrics>,
}

impl Decoder {
    // Delimit bytes first. A network chunk may split a UTF-8 scalar or hold many frames.
    pub fn push(
        &mut self,
        bytes: &[u8],
        sink: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<bool, String> {
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            if self.pending.len() + part.len() > LINE_LIMIT {
                return Err("Ollama frame exceeded 1 MiB.".into());
            }
            self.pending.extend_from_slice(part);
            if part.ends_with(b"\n") {
                self.decode(sink)?;
                self.pending.clear();
                if self.complete.is_some() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    fn decode(&mut self, sink: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        if self.pending.iter().all(u8::is_ascii_whitespace) {
            return Ok(());
        }
        let frame: Frame = serde_json::from_slice(&self.pending)
            .map_err(|_| "Invalid JSON or message format from Ollama.")?;
        if let Some(e) = frame.error {
            return Err(super::provider_error(&e));
        }
        let done = frame.done.ok_or("Missing Ollama completion flag.")?;
        if let Some(delta) = frame.message {
            if delta.tool_calls.is_some_and(|v| !v.is_empty()) {
                return Err("Tool calls are disabled in chat.".into());
            }
            if !delta.content.is_empty() {
                sink(&delta.content)?;
            }
        } else if !done {
            return Err("Missing message in Ollama response.".into());
        }
        if done {
            let r = frame.stats;
            self.complete = Some(Metrics {
                total_duration: r.total_duration,
                load_duration: r.load_duration,
                prompt_eval_count: r.prompt_eval_count,
                prompt_eval_duration: r.prompt_eval_duration,
                eval_count: r.eval_count,
                eval_duration: r.eval_duration,
                done_reason: r.done_reason,
                ..Metrics::default()
            });
        }
        Ok(())
    }
    pub fn finish(
        mut self,
        sink: &mut impl FnMut(&str) -> Result<(), String>,
    ) -> Result<Metrics, String> {
        if self.complete.is_none() {
            self.decode(sink)?;
        }
        self.complete
            .ok_or_else(|| "Ollama closed the stream before completion. Try again.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_split_preserves_utf8_and_final_content() {
        let body = "{\"message\":{\"content\":\"Ω🙂\"},\"done\":false}\r\n\n{\"done\":true,\"message\":{\"content\":\"!\"},\"eval_count\":3}";
        for i in 0..=body.len() {
            let mut d = Decoder::default();
            let mut text = String::new();
            let mut save = |s: &str| {
                text.push_str(s);
                Ok(())
            };
            for part in [&body.as_bytes()[..i], &body.as_bytes()[i..]] {
                d.push(part, &mut save).unwrap();
            }
            assert_eq!(d.finish(&mut save).unwrap().eval_count, Some(3));
            assert_eq!(text, "Ω🙂!");
        }
    }
    #[test]
    fn rejects_invalid_truncated_and_tool_frames() {
        for s in [
            "{",
            "{}",
            r#"{"done":false,"message":{"content":"incomplete"}}"#,
            r#"{"done":true,"message":{"content":"","tool_calls":[{}]}}"#,
            r#"{"error":"out of memory"}"#,
        ] {
            let mut d = Decoder::default();
            let mut save = |_: &str| Ok(());
            d.push(s.as_bytes(), &mut save).unwrap();
            assert!(d.finish(&mut save).is_err());
        }
    }
}
