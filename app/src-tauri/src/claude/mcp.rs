//! Vocailo's MCP server, for Claude Desktop chats: `vocailo --mcp` speaks JSON-RPC over stdio
//! (one message per line) and gives access to the meetings, read from the recordings folder.
//! It never starts the app: no window, no audio, only files.
//!
//! Declared in Claude Desktop's config by `desktop.rs`, only when the user turns access on.

use super::{load_summary, save_summary, workspace, SUMMARY_FORMAT};
use crate::session;
use crate::transcribe::TRANSCRIPT_MD;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const PROTOCOL: &str = "2025-06-18";

/// The settings the server needs, read without the app (no side effect on `settings.json`).
struct Ctx {
    root: PathBuf,
    user: String,
}

impl Ctx {
    fn load() -> Self {
        let cfg = dirs::config_dir().unwrap_or_default().join("com.vocailo.app").join("settings.json");
        let s: Value = std::fs::read_to_string(cfg).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let field = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        crate::l10n::set(crate::l10n::Lang::parse(&field("language")));
        let dir = field("recordings_dir");
        let root = if dir.is_empty() { dirs::document_dir().or_else(dirs::home_dir).unwrap_or_default().join("Vocailo") } else { PathBuf::from(dir) };
        Ctx { root, user: crate::l10n::user_name(&field("user_name")) }
    }
}

/// Runs the server until stdin closes.
pub fn serve() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(reply) = handle(&msg) {
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
        }
    }
}

/// Answer to one message, `None` for a notification.
fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match msg.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "vocailo", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Meetings recorded and transcribed by Vocailo on this computer. Find one with list_meetings, read it with get_meeting.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => Ok(call(&params)),
        m => Err(json!({ "code": -32601, "message": format!("Unknown method: {m}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

fn tools() -> Value {
    json!([
        {
            "name": "list_meetings",
            "description": "List the transcribed meetings, most recent first: date, title, id, length, whether a summary exists. With `query`, keep only meetings whose title or transcript contains it, with an excerpt.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "Words to look for (case-insensitive)" },
                "limit": { "type": "integer", "description": "Maximum number of meetings (default 20)" }
            } },
            "annotations": { "title": "List meetings", "readOnlyHint": true }
        },
        {
            "name": "get_meeting",
            "description": "Read a meeting: its summary when there is one, then the full transcript (timestamped speaker turns).",
            "inputSchema": { "type": "object", "required": ["id"], "properties": {
                "id": { "type": "string", "description": "Meeting id, from list_meetings" },
                "part": { "type": "string", "enum": ["all", "summary", "transcript"], "description": "Default: all" }
            } },
            "annotations": { "title": "Read a meeting", "readOnlyHint": true }
        },
        {
            "name": "save_summary",
            "description": format!("Save the summary of a meeting, shown by Vocailo next to the transcript. Replaces the previous one. Expected format: {SUMMARY_FORMAT}"),
            "inputSchema": { "type": "object", "required": ["id", "summary"], "properties": {
                "id": { "type": "string", "description": "Meeting id, from list_meetings" },
                "summary": { "type": "string", "description": "The summary, in Markdown" }
            } },
            "annotations": { "title": "Save a meeting summary", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true }
        }
    ])
}

fn call(params: &Value) -> Value {
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let arg = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let ctx = Ctx::load();
    let res = match params.get("name").and_then(Value::as_str).unwrap_or("") {
        "list_meetings" => Ok(list(&ctx.root, &arg("query"), args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize)),
        "get_meeting" => get(&ctx.root, &arg("id"), &arg("part")),
        "save_summary" => session::dir_of(&ctx.root, &arg("id")).and_then(|dir| {
            if arg("summary").trim().is_empty() {
                return Err("Empty summary".into());
            }
            save_summary(&dir, &arg("summary"))?;
            let _ = workspace::sync(&ctx.root, &ctx.user);
            Ok("Saved. Vocailo shows it next to the transcript.".to_string())
        }),
        n => Err(format!("Unknown tool: {n}")),
    };
    match res {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

fn list(root: &Path, query: &str, limit: usize) -> String {
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    for m in workspace::meetings(root) {
        if out.len() >= limit.max(1) {
            break;
        }
        let dir = Path::new(&m.dir);
        let id = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let summary = if load_summary(dir).is_some() { "summary" } else { "no summary" };
        let mut line = format!("- {} · {} · id `{id}` · {} min · {summary}", workspace::date(&m), m.title, (m.duration_s / 60.0).ceil());
        if !q.is_empty() {
            let text = std::fs::read_to_string(dir.join(TRANSCRIPT_MD)).unwrap_or_default();
            match excerpt(&text, &q) {
                Some(ex) => line.push_str(&format!("\n  > {ex}")),
                None if m.title.to_lowercase().contains(&q) => {}
                None => continue,
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        return if q.is_empty() { "No transcribed meeting yet.".into() } else { format!("No meeting mentions \"{query}\".") };
    }
    out.join("\n")
}

/// Text around the first match of `q` (already lowercase), on one line.
fn excerpt(text: &str, q: &str) -> Option<String> {
    // Lowercasing can change lengths (`İ`): each byte of `lower` remembers its source character.
    let all: Vec<char> = text.chars().collect();
    let (mut lower, mut owner) = (String::new(), Vec::new());
    for (i, c) in all.iter().enumerate() {
        for l in c.to_lowercase() {
            lower.push(l);
            owner.resize(lower.len(), i);
        }
    }
    let at = lower.find(q)?;
    let (start, end) = (owner[at], owner[at + q.len() - 1] + 1);
    let s: String = all[start.saturating_sub(100)..(end + 100).min(all.len())].iter().collect();
    Some(format!("...{}...", s.split_whitespace().collect::<Vec<_>>().join(" ")))
}

fn get(root: &Path, id: &str, part: &str) -> Result<String, String> {
    let dir = session::dir_of(root, id)?;
    let mut s = String::new();
    if part != "transcript" {
        match load_summary(&dir) {
            Some(sum) => s.push_str(&format!("# Summary\n\n{}\n\n", sum.trim())),
            None if part == "summary" => s.push_str("No summary yet: read the transcript and write one with save_summary if asked.\n"),
            None => {}
        }
    }
    if part != "summary" {
        let t = std::fs::read_to_string(dir.join(TRANSCRIPT_MD)).map_err(|_| "This meeting has no transcript.".to_string())?;
        s.push_str(&t);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_the_handshake_and_lists_tools() {
        let init = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 3);
        let bad = handle(&json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
    }

    #[test]
    fn excerpt_survives_case_changes() {
        let t = "İ Bonjour, on parle du BUDGET demain.";
        assert_eq!(excerpt(t, "budget").unwrap(), "...İ Bonjour, on parle du BUDGET demain....");
        assert!(excerpt(t, "absent").is_none());
    }
}
