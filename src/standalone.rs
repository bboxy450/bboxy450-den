// Copyright 2026 Boxy (bboxy450) and contributors.
// SPDX-License-Identifier: LicenseRef-bboxy450-Software-License-1.0-Draft
// Project: bboxy450-term — https://github.com/bboxy450/bboxy450-term
// License: https://github.com/bboxy450/bboxy450-term/blob/main/LICENSE
// Credit copied/adapted/translated reuse accurately; independent inspiration credit requested.
// Policy: https://github.com/bboxy450/bboxy450-term/blob/main/ATTRIBUTION.md
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::Path;

pub(super) fn create(path: &Path, content: &str) -> io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    match std::fs::File::create_new(path) {
        Ok(mut f) => f.write_all(content.as_bytes()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn init(global: bool) -> io::Result<()> {
    let root = Path::new(".bboxy");
    if root.is_symlink() {
        return Err(io::Error::other(
            "run init directly in a trusted project without a linked .bboxy",
        ));
    }
    create(&root.join("Moon.den"), include_str!("../Moon.den"))?;
    let exe = std::env::current_exe()?;
    let config = json!({"mcpServers":{"den":{"command":exe,"args":["mcp"]}}});
    create(&root.join("den.mcp.json"), &format!("{config:#}\n"))?;
    println!("Try bboxy450-den check .bboxy/Moon.den. Import .bboxy/den.mcp.json in your harness.");
    if global {
        let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?;
        let skill = home.join(".agents/skills/den/SKILL.md");
        create(&skill, include_str!("../SKILL.md"))?;
        println!("Den skill at {}", skill.display());
    }
    Ok(())
}

const INBOX: &str = "den://project/inbox";

fn answer(req: &Value) -> Result<Value, (i32, &'static str)> {
    let params = &req["params"];
    match req["method"].as_str() {
        Some("initialize") => Ok(json!({
            "protocolVersion":"2025-06-18", "capabilities":{"tools":{},"resources":{"subscribe":true}},
            "instructions":"Call orient to discover the project. Use knowledge_orient for Den and distillation, python_execute for bounded Python, and subscribe to den://project/inbox for messages.",
            "serverInfo":{"name":"bboxy450-den","version":env!("CARGO_PKG_VERSION")}
        })),
        Some("resources/list") => Ok(
            json!({"resources":[{"uri":INBOX,"name":"Den project inbox","mimeType":"application/json"}]}),
        ),
        Some("resources/templates/list") => Ok(json!({"resourceTemplates":[]})),
        Some("resources/read") if params["uri"] == INBOX => Ok(
            json!({"contents":[{"uri":INBOX,"mimeType":"application/json","text":super::local::inbox().map_err(|_|(-32603,"inbox unavailable"))?.to_string()}]}),
        ),
        Some("resources/subscribe" | "resources/unsubscribe") if params["uri"] == INBOX => {
            Ok(json!({}))
        }
        Some("ping") => Ok(json!({})),
        Some("tools/list") => Ok(json!({"tools":super::local::catalogue()})),
        Some("tools/call")
            if !matches!(params["name"].as_str(), Some("den_check" | "den_render")) =>
        {
            match super::local::call(params["name"].as_str().unwrap_or(""), &params["arguments"]) {
                Ok(value) => Ok(
                    json!({"content":[{"type":"text","text":value.to_string()}],"isError":false}),
                ),
                Err(e) => Ok(json!({"content":[{"type":"text","text":e}],"isError":true})),
            }
        }
        Some("tools/call") => {
            let source = params["arguments"]["source"]
                .as_str()
                .ok_or((-32602, "expected source"))?;
            let (text, failed) = match params["name"].as_str() {
                Some("den_check") => {
                    let result = bboxy450_den::check(source);
                    (result.to_json(), !result.is_sound())
                }
                Some("den_render") => match bboxy450_den::render::render(source) {
                    Ok(doc) => (doc.markdown, false),
                    Err(report) => (report.to_json(), true),
                },
                _ => return Err((-32602, "unknown tool")),
            };
            Ok(json!({"content":[{"type":"text","text":text}],"isError":failed}))
        }
        _ => Err((-32601, "unknown method")),
    }
}

pub fn serve() -> io::Result<()> {
    // Single writer owns stdout. Only sample the local mailbox while subscribed.
    use std::sync::mpsc;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut last = None;
    loop {
        let line = if let Some(prev) = &mut last {
            let now = super::local::list("messages").unwrap_or_default();
            if *prev != now {
                *prev = now;
                writeln!(
                    io::stdout(),
                    "{}",
                    json!({"jsonrpc":"2.0","method":"notifications/resources/updated","params":{"uri":INBOX}})
                )?;
            }
            match rx.recv_timeout(std::time::Duration::from_millis(400)) {
                Ok(line) => line,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        } else {
            let Ok(line) = rx.recv() else { break };
            line
        };
        let req = serde_json::from_str::<Value>(&line?);
        let (id, result) = match req {
            Ok(req) if req.get("id").is_none() && req["method"].is_string() => continue,
            Ok(req) if req["jsonrpc"] == "2.0" && req["method"].is_string() => {
                let result = answer(&req);
                if result.is_ok() {
                    match req["method"].as_str() {
                        Some("resources/subscribe") => {
                            last = Some(super::local::list("messages").unwrap_or_default())
                        }
                        Some("resources/unsubscribe") => last = None,
                        _ => (),
                    }
                }
                (req["id"].clone(), result)
            }
            Ok(_) => (Value::Null, Err((-32600, "invalid request"))),
            Err(_) => (Value::Null, Err((-32700, "parse error"))),
        };
        let reply = match result {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        writeln!(io::stdout(), "{reply}")?;
    }
    Ok(())
}
