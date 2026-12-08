// Masque la console en release sur Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // MCP server for Claude Desktop: no window, answers on stdio (`claude/mcp.rs`).
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return vocailo_lib::claude::mcp::serve();
    }
    // Uninstaller: removes Vocailo from Claude Desktop's config.
    if std::env::args().nth(1).as_deref() == Some("--mcp-unregister") {
        let _ = vocailo_lib::claude::desktop::set(false, std::path::Path::new(""));
        return;
    }
    vocailo_lib::run()
}
