//! `hitori-mcp`: Stdio MCP server entrypoint for subscription AI clients.
//!
//! Usage:
//!   `hitori-mcp.exe`
//!   `hitori-mcp.exe "C:\path\to\project.hitori.json"`

use std::io::{self, BufRead, Write};

use hint_mcp::McpServer;

fn main() {
    let mut server = McpServer::new();

    if let Some(arg_path) = std::env::args().nth(1)
        && let Err(err) = server.load_file(&arg_path)
    {
        eprintln!("[hitori-mcp] Предупреждение при открытии «{arg_path}»: {err}");
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = server.handle_message(trimmed)
            && let Ok(serialized) = serde_json::to_string(&resp)
        {
            if writeln!(out, "{serialized}").is_err() {
                break;
            }
            let _ = out.flush();
        }
    }
}
