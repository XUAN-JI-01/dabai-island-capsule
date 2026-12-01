//! User-visible replies only. The plain-text preview renderer is from Fly Island v3.0.8.
//! Source and license are recorded in THIRD_PARTY_NOTICES.txt. Details keep the original layout.
use crate::agent_bridge::Agent;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[path = "fly_reply_text.rs"]
mod fly;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ReplyText {
    pub text: String,
    #[serde(default)]
    pub turn: String,
}

impl ReplyText {
    pub fn new(text: &str, turn: Option<&str>) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut clean = String::with_capacity(text.len().min(24 * 1024));
        for c in text.chars() {
            if clean.len() + c.len_utf8() > 24 * 1024 {
                clean.push_str("\n\n…（回复过长，余下内容可在原会话中查看）");
                break;
            }
            if (c == '\n' || c == '\t' || !c.is_control())
                && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                clean.push(c);
            }
        }
        if clean.trim().is_empty() {
            return None;
        }
        Some(Self {
            text: clean,
            turn: turn.unwrap_or_default().chars().take(180).collect(),
        })
    }

    pub fn preview(&self) -> String {
        let plain = fly::plain_reply(&self.text);
        let one = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        if one.is_empty() {
            self.text.chars().take(220).collect()
        } else {
            one.chars().take(220).collect()
        }
    }
    pub fn asks_user(&self) -> bool {
        fly::asks_user(&fly::plain_reply(&self.text))
    }
}

/// Adapted from text_blocks and parse_codex_tail in Fly Island v3.0.8.
/// Only assistant text blocks go to the island, never thinking, tool inputs or tool results.
fn text_blocks(content: &Value, kind: &str) -> Option<String> {
    let blocks = content.as_array()?;
    let text = blocks
        .iter()
        .filter(|block| block["type"] == kind)
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    (!text.trim().is_empty()).then_some(text)
}

pub(crate) fn timestamp(record: &Value) -> Option<i64> {
    let v = &record["timestamp"];
    if let Some(n) = v.as_i64() {
        return Some(if n < 10_000_000_000 {
            n.checked_mul(1000)?
        } else {
            n
        });
    }
    Some(
        chrono::DateTime::parse_from_rfc3339(v.as_str()?)
            .ok()?
            .timestamp_millis(),
    )
}

pub(crate) fn from_record(agent: Agent, r: &Value) -> Option<ReplyText> {
    let p = &r["payload"];
    match agent {
        Agent::Codex => {
            if p["phase"] == "commentary" || p["channel"] == "analysis" {
                return None;
            }
            let turn = p["turn_id"].as_str().or_else(|| r["turn_id"].as_str());
            match (r["type"].as_str()?, p["type"].as_str()?) {
                ("event_msg", "agent_message") => ReplyText::new(p["message"].as_str()?, turn),
                ("event_msg", "task_complete" | "turn_complete" | "turn_completed") => {
                    ReplyText::new(p["last_agent_message"].as_str()?, turn)
                }
                ("response_item", "message") if p["role"] == "assistant" => {
                    ReplyText::new(&text_blocks(&p["content"], "output_text")?, turn)
                }
                _ => None,
            }
        }
        Agent::Claude
            if r["type"] == "assistant" && r["isMeta"] != true && r["isSidechain"] != true =>
        {
            let msg = &r["message"];
            if msg["model"] == "<synthetic>"
                || msg["stop_reason"] == "tool_use"
                || msg["content"]
                    .as_array()
                    .is_some_and(|b| b.iter().any(|v| v["type"] == "tool_use"))
            {
                return None;
            }
            ReplyText::new(&text_blocks(&msg["content"], "text")?, msg["id"].as_str())
        }
        Agent::WorkBuddy
            if r["type"] == "message"
                && r["role"] == "assistant"
                && (r["status"].is_null() || r["status"] == "completed") =>
        {
            ReplyText::new(
                &text_blocks(&r["content"], "output_text")?,
                r["id"].as_str(),
            )
        }
        _ => None,
    }
}

pub(crate) fn from_hook(v: &Value) -> Option<ReplyText> {
    if !matches!(v["hook_event_name"].as_str(), Some("Stop" | "AfterAgent")) {
        return None;
    }
    let text = v["last_assistant_message"]
        .as_str()
        .or_else(|| v["last_agent_message"].as_str())
        .or_else(|| v["response"].as_str())?;
    ReplyText::new(text, v["turn_id"].as_str())
}

pub(crate) fn from_ark(v: &Value) -> Option<ReplyText> {
    let output = v["output"].as_array()?;
    let body = output
        .iter()
        .filter(|m| m["type"] == "message" && m["role"] == "assistant")
        .filter_map(|m| text_blocks(&m["content"], "output_text"))
        .collect::<Vec<_>>()
        .join("\n\n");
    ReplyText::new(&body, v["id"].as_str())
}
