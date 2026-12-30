// Copyright 2026 Boxy (bboxy450) and contributors.
// SPDX-License-Identifier: LicenseRef-bboxy450-Software-License-1.0-Draft
// Project: bboxy450-term — https://github.com/bboxy450/bboxy450-term
// License: https://github.com/bboxy450/bboxy450-term/blob/main/LICENSE
// Credit copied/adapted/translated reuse accurately; independent inspiration credit requested.
// Policy: https://github.com/bboxy450/bboxy450-term/blob/main/ATTRIBUTION.md

// User-level registration happens only on the explicit install command.
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

pub fn install() -> Result<(), String> {
    let home = std::env::home_dir().ok_or("home unavailable")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let command = exe.to_str().ok_or("non-UTF8 executable path")?;
    let mut errors = vec![];
    for (client, file) in [
        (".codex", ".codex/config.toml"),
        (".claude", ".claude.json"),
        (".cursor", ".cursor/mcp.json"),
        (".gemini", ".gemini/settings.json"),
    ] {
        let folder = home.join(client);
        let path = home.join(file);
        if !folder.is_dir() && !path.is_file() {
            continue;
        }
        let result = (|| -> Result<(), String> {
            if folder.is_symlink() || path.is_symlink() {
                return Err("linked configuration, leaving unchanged".into());
            }
            let old = match fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(e.to_string()),
            };
            let content = if client == ".codex" {
                let mut doc = old
                    .parse::<toml_edit::DocumentMut>()
                    .map_err(|_| "invalid TOML")?;
                if !doc.contains_key("mcp_servers") {
                    doc["mcp_servers"] = toml_edit::table();
                }
                let servers = doc["mcp_servers"]
                    .as_table_mut()
                    .ok_or("unsupported mcp_servers")?;
                if let Some(den) = servers.get("den") {
                    if den.get("command").and_then(|s| s.as_str()) != Some(command)
                        || !den.get("args").and_then(|a| a.as_array()).is_some_and(|a| {
                            a.len() == 1 && a.get(0).and_then(|v| v.as_str()) == Some("mcp")
                        })
                    {
                        return Err("existing den configuration differs".into());
                    }
                    None
                } else {
                    servers["den"] = toml_edit::table();
                    servers["den"]["command"] = toml_edit::value(command);
                    let mut args = toml_edit::Array::new();
                    args.push("mcp");
                    servers["den"]["args"] = toml_edit::value(args);
                    Some(doc.to_string())
                }
            } else {
                let mut doc: Value = if old.is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(&old).map_err(|_| "invalid JSON")?
                };
                let servers = doc
                    .as_object_mut()
                    .ok_or("expected object")?
                    .entry("mcpServers")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or("unsupported mcpServers")?;
                let entry = json!({"command":command,"args":["mcp"]});
                match servers.get("den") {
                    Some(e) if e != &entry => {
                        return Err("existing den configuration differs".into());
                    }
                    Some(_) => None,
                    None => {
                        servers.insert("den".into(), entry);
                        Some(format!("{doc:#}\n"))
                    }
                }
            };
            if let Some(text) = content {
                save(&path, &old, &text).map_err(|e| e.to_string())?;
            }
            let skills = if client == ".codex" {
                home.join(".agents")
            } else {
                folder
            };
            super::standalone::create(
                &skills.join("skills/den/SKILL.md"),
                include_str!("../SKILL.md"),
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })();
        match result {
            Ok(()) => println!("Registered Den in {file}"),
            Err(e) => errors.push(format!("{file}: {e}")),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    println!(
        "Restart detected harnesses. For other clients configure {command} mcp. Run bboxy450-den init in a project."
    );
    Ok(())
}

fn save(path: &Path, old: &str, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("den.tmp");
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if path.try_exists()? {
            if fs::read_to_string(path)? != old {
                return Err(std::io::Error::other("configuration changed"));
            }
        } else if !old.is_empty() {
            return Err(std::io::Error::other("configuration removed"));
        }
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
