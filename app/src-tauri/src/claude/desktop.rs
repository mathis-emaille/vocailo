//! Declares the MCP server in `claude_desktop_config.json` (`mcpServers.vocailo`). Claude
//! Desktop reads that file only when it starts. Applied at launch (follows the exe if it moved)
//! and when the setting changes; the uninstaller removes it (`--mcp-unregister`). Only our entry
//! is touched.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const NAME: &str = "vocailo";

/// Recent Windows versions keep their data in `%LOCALAPPDATA%\Claude-Data\<package>\`; older
/// ones, and macOS, in the config dir. Every existing file gets the entry: we cannot tell which
/// one the installed version reads.
fn config_paths() -> Vec<PathBuf> {
    const FILE: &str = "claude_desktop_config.json";
    let mut out = Vec::new();
    if let Some(data) = dirs::data_local_dir().map(|d| d.join("Claude-Data")) {
        if let Ok(entries) = std::fs::read_dir(data) {
            out.extend(entries.flatten().map(|e| e.path().join(FILE)));
        }
    }
    out.extend(dirs::config_dir().map(|d| d.join("Claude").join(FILE)));
    out
}

/// `Ok(true)` when a file changed, so Claude Desktop must be restarted.
pub fn set(enabled: bool, exe: &Path) -> Result<bool, String> {
    let paths = config_paths();
    let mut existing: Vec<&PathBuf> = paths.iter().filter(|p| p.exists()).collect();
    if existing.is_empty() && enabled {
        existing.extend(paths.iter().find(|p| p.parent().is_some_and(Path::exists)));
    }
    let mut changed = false;
    for p in existing {
        changed |= set_in(p, enabled, exe)?;
    }
    Ok(changed)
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
