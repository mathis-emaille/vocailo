//! Access from Claude Desktop: Vocailo's MCP server declared in Claude Desktop's own config
//! (`claude_desktop_config.json`, `mcpServers.vocailo`). No install screen, but Claude Desktop
//! reads the file only when it starts.
//!
//! Off by default (`Settings::claude_desktop_access`). Applied at launch (follows the exe if it
//! moved) and when the setting changes; removed by the uninstaller (`--mcp-unregister`).
//! Only Vocailo's entry is touched, the rest of the file is kept as is.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const NAME: &str = "vocailo";

/// `%APPDATA%\Claude\...` on Windows (also for the Microsoft Store version),
/// `~/Library/Application Support/Claude/...` on macOS.
pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Claude").join("claude_desktop_config.json"))
}

/// Adds (`exe --mcp`) or removes Vocailo's entry. `Ok(true)` when the file changed, so Claude
/// Desktop must be restarted.
pub fn set(enabled: bool, exe: &Path) -> Result<bool, String> {
    let Some(path) = config_path() else { return Ok(false) };
    set_in(&path, enabled, exe)
}

fn set_in(path: &Path, enabled: bool, exe: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    // Claude Desktop never started on this account: nothing to do.
    if text.is_empty() && (!enabled || !path.parent().is_some_and(Path::exists)) {
        return Ok(false);
    }
    // Never overwrite a file we cannot read: it belongs to Claude Desktop.
    let mut cfg: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).map_err(|e| format!("claude_desktop_config.json: {e}"))? };
    let Some(root) = cfg.as_object_mut() else { return Err("claude_desktop_config.json: not an object".into()) };
    let servers = root.entry("mcpServers").or_insert_with(|| json!({}));
    let Some(servers) = servers.as_object_mut() else { return Err("claude_desktop_config.json: mcpServers is not an object".into()) };
    let entry = json!({ "command": exe.to_string_lossy(), "args": ["--mcp"] });
    if enabled {
        if servers.get(NAME) == Some(&entry) {
            return Ok(false);
        }
        servers.insert(NAME.into(), entry);
    } else if servers.shift_remove(NAME).is_none() {
        return Ok(false);
    }
    let out = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.vocailo-tmp");
    std::fs::write(&tmp, out).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Current state, for the interface: is Vocailo declared in Claude Desktop?
pub fn is_set() -> bool {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v.get("mcpServers").and_then(|m| m.get(NAME)).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_and_removes_only_its_entry() {
        let dir = std::env::temp_dir().join(format!("vocailo-cd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("claude_desktop_config.json");
        std::fs::write(&path, r#"{"mcpServers":{"other":{"command":"x"}},"preferences":{"a":1}}"#).unwrap();
        let exe = Path::new("C:\\Vocailo\\vocailo.exe");

        assert!(set_in(&path, true, exe).unwrap());
        assert!(!set_in(&path, true, exe).unwrap(), "same entry: file untouched");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["vocailo"]["args"][0], "--mcp");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["preferences"]["a"], 1);

        assert!(set_in(&path, false, exe).unwrap());
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(v["mcpServers"].get("vocailo").is_none() && v["mcpServers"].get("other").is_some());

        std::fs::write(&path, "{ broken").unwrap();
        assert!(set_in(&path, true, exe).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
