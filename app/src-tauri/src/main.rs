#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude Desktop's MCP server: no window, answers on stdio.
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return vocailo_lib::claude::mcp::serve();
    }
    // Called by the uninstaller.
    if std::env::args().nth(1).as_deref() == Some("--mcp-unregister") {
        let _ = vocailo_lib::claude::desktop::set(false, std::path::Path::new(""));
        return;
    }
    vocailo_lib::run()
}
