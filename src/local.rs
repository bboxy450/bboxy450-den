// Copyright 2026 Boxy (bboxy450) and contributors.
// SPDX-License-Identifier: LicenseRef-bboxy450-Software-License-1.0-Draft
// Project: bboxy450-term — https://github.com/bboxy450/bboxy450-term
// License: https://github.com/bboxy450/bboxy450-term/blob/main/LICENSE
// Credit copied/adapted/translated reuse accurately; independent inspiration credit requested.
// Policy: https://github.com/bboxy450/bboxy450-term/blob/main/ATTRIBUTION.md

// Standalone counterpart of Singularity's orient and python_execute MCP surface.
// Python is interpreted by Pydantic Monty (https://github.com/pydantic/monty).
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const ROOT: &str = ".bboxy";
const LIMIT: usize = 1024 * 1024;
const PY: &str = "Embedded Monty Python subset. Inside Eden inspect eden.subscriptions and use eden.emit(event, id, payload) for an observed event with stable id and string fields. Use eden.dispatch(source) with a complete new Den task to queue a role. Pass source and optionally paths to load Den records into the records dictionary. Returns stdout and the final expression. No host imports, filesystem or network. 3 seconds, 64 MiB.";
const TOOLS: &[(&str, &str, &[&str])] = &[
    (
        "orient",
        "Discover this project, Den tools, tasks and inbox",
        &[],
    ),
    (
        "knowledge_orient",
        "Learn to author, inspect and distill Den records",
        &[],
    ),
    (
        "python_execute_orient",
        "Discover embedded Python and its inputs",
        &[],
    ),
    ("python_execute", PY, &["source"]),
    ("knowledge_list", "List project .den records", &[]),
    ("knowledge_fetch", "Read a project .den path", &["path"]),
    (
        "knowledge_write",
        "Create a new .den record without overwriting existing work",
        &["path", "source"],
    ),
    ("task_list", "List project tasks", &[]),
    (
        "task_status",
        "Read a task including status and verification",
        &["path"],
    ),
    (
        "task_create",
        "Create tasks/Name.den with title, brief and verify command",
        &["name", "title", "brief", "verify"],
    ),
    (
        "message_send",
        "Post a note to the shared project inbox",
        &["text"],
    ),
    ("message_list", "Read the latest shared inbox records", &[]),
    ("den_check", "Check inline Den source", &["source"]),
    ("den_render", "Render inline Den as Markdown", &["source"]),
];

pub fn catalogue() -> Value {
    Value::Array(TOOLS.iter().map(|(name,description,required)|{
        let mut props=json!({});
        for key in *required{props[*key]=json!({"type":"string","minLength":1});}
        if *name=="python_execute"{props["paths"]=json!({"type":"array","items":{"type":"string"},"maxItems":32});}
        json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}})
    }).collect())
}

fn record_path(name: &str) -> Result<PathBuf, String> {
    let mut path = PathBuf::from(ROOT);
    if path.is_symlink() || !name.ends_with(".den") || name.len() > 512 {
        return Err("expected a local project .den path".into());
    }
    for part in name.split('/') {
        if part.is_empty() || part.starts_with('.') || part.contains(['\\', ':', '\0']) {
            return Err("invalid record path".into());
        }
        path.push(part);
        if path.is_symlink() {
            return Err("symbolic links are not project records".into());
        }
    }
    Ok(path)
}
fn read(name: &str) -> Result<String, String> {
    let p = record_path(name)?;
    if !p.is_file() || p.metadata().map_err(|e| e.to_string())?.len() > LIMIT as u64 {
        return Err("missing or oversized record".into());
    }
    fs::read_to_string(p).map_err(|e| e.to_string())
}
pub(super) fn list(prefix: &str) -> Result<Vec<String>, String> {
    fn walk(path: &Path, items: &mut Vec<String>, depth: u8) -> Result<(), String> {
        if depth == 0 || !path.is_dir() || path.is_symlink() {
            return Ok(());
        }
        for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.is_symlink() || p.file_name().unwrap().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                walk(&p, items, depth - 1)?
            } else if p.is_file() && p.extension().is_some_and(|s| s == "den") {
                items.push(
                    p.strip_prefix(ROOT)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
        Ok(())
    }
    let mut items = vec![];
    if !Path::new(ROOT).is_symlink() {
        walk(&Path::new(ROOT).join(prefix), &mut items, 16)?
    }
    items.sort();
    Ok(items)
}
fn write(name: &str, source: &str) -> Result<Value, String> {
    let path = record_path(name)?;
    if source.len() > LIMIT {
        return Err("record too large".into());
    }
    let report = bboxy450_den::check(source);
    if !report.is_sound() {
        return Err(report.to_text());
    }
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    file.write_all(source.as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    file.persist_noclobber(&path)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(json!({"path":name}))
}

pub fn inbox() -> Result<Value, String> {
    let files = list("messages")?;
    let recent = files
        .iter()
        .rev()
        .take(20)
        .map(|path| json!({"path":path,"source":read(path).ok()}))
        .collect::<Vec<_>>();
    Ok(json!(recent))
}

pub fn call(tool: &str, args: &Value) -> Result<Value, String> {
    let arg = |k: &str| {
        args[k]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("expected {k}"))
    };
    match tool {
        "orient" => Ok(
            json!({"project":std::env::current_dir().map_err(|e|e.to_string())?,"root":ROOT,"tools":TOOLS.iter().map(|t|t.0).collect::<Vec<_>>(),"tasks":list("tasks")?,"messages":list("messages")?,"python":PY,"distill":"Run e-den distill or call knowledge_orient"}),
        ),
        "knowledge_orient" => Ok(
            json!({"root":ROOT,"skill":include_str!("../SKILL.md"),"distill":include_str!("../distill.md")}),
        ),
        "python_execute_orient" => Ok(
            json!({"runtime":PY,"example":{"source":"sorted(records.keys())","paths":["Moon.den"]}}),
        ),
        "knowledge_list" => Ok(json!(list("")?)),
        "task_list" => Ok(json!(list("tasks")?)),
        "knowledge_fetch" => Ok(json!({"source":read(arg("path")?)?})),
        "knowledge_write" => write(arg("path")?, arg("source")?),
        "task_status" => {
            let source = read(arg("path")?)?;
            let doc = bboxy450_den::load(&source).map_err(|_| "invalid task")?;
            let task = &doc[0];
            if task.kind != "task" {
                return Err("expected a task".into());
            }
            let status = task
                .managed
                .iter()
                .chain(&task.fields)
                .find(|f| f.name == "status")
                .map(|f| f.value.text())
                .unwrap_or_else(|| "Open".into());
            Ok(json!({"status":status,"source":source}))
        }
        "task_create" => {
            let name = arg("name")?;
            if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err("use a Den identifier".into());
            }
            let title = json!(arg("title")?);
            let brief = json!(arg("brief")?);
            let verify = arg("verify")?;
            if verify.contains(['\n', '\r']) {
                return Err("one verify command required".into());
            }
            write(
                &format!("tasks/{name}.den"),
                &format!(
                    "module tasks.{name}\ntask {name} {{\n  title {title}\n  brief {brief}\n  verify $ {verify}\n}}\n"
                ),
            )
        }
        "message_list" => inbox(),
        "message_send" => {
            let text = arg("text")?;
            if text.len() > 8192 {
                return Err("message too long".into());
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos();
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let id = format!(
                "M{now}_{}_{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            write(
                &format!("messages/{id}.den"),
                &format!(
                    "module messages.{id}\nrecipe {id} {{\n  title \"Project message\"\n  body {}\n}}\n",
                    json!(text)
                ),
            )
        }
        "python_execute" => python(arg("source")?, args.get("paths")),
        _ => Err("unknown tool".into()),
    }
}

fn python(source: &str, paths: Option<&Value>) -> Result<Value, String> {
    if source.len() > 65536 {
        return Err("source exceeds 64 KiB".into());
    }
    let mut records = json!({});
    let mut total = 0;
    if let Some(paths) = paths {
        let paths = paths.as_array().ok_or("expected paths array")?;
        if paths.len() > 32 {
            return Err("at most 32 records".into());
        }
        for name in paths {
            let key = name.as_str().ok_or("expected path")?;
            let value = read(key)?;
            total += value.len();
            if total > LIMIT {
                return Err("records exceed 1 MiB".into());
            }
            records[key] = json!(value);
        }
    }
    let mut subscriptions = json!([]);
    #[cfg(unix)]
    if source.contains("eden.")
        && let Some(run) = std::env::args().nth(2)
    {
        subscriptions = crate::eden::subscriptions(&run)?;
    }
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("python-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = serde_json::to_writer(
        child.stdin.take().unwrap(),
        &json!({"source":source,"records":records,"subscriptions":subscriptions}),
    );
    let result = child.wait_with_output().map_err(|e| e.to_string())?;
    sent.map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr)
            .chars()
            .take(4096)
            .collect());
    }
    let mut response: Value = serde_json::from_slice(&result.stdout).map_err(|e| e.to_string())?;
    if let Some(tasks) = response
        .as_object_mut()
        .and_then(|o| o.remove("dispatch"))
        .filter(|v| v.as_array().is_some_and(|a| !a.is_empty()))
    {
        let run = std::env::args()
            .nth(2)
            .ok_or("dispatch requires an active Eden run")?;
        for task in tasks.as_array().ok_or("expected tasks")? {
            #[cfg(unix)]
            if let Some(data) = task.get("delivery") {
                crate::eden::emit(&run, data)?;
                continue;
            }
            crate::eden::submit(&run, task["task"].as_str().ok_or("expected task source")?)?;
        }
    }
    Ok(response)
}

pub fn worker() -> Result<(), String> {
    use monty_types::{CompileOptions, MontyObject, PrintWriter, ResourceLimits, ResourceTracker};
    monty_alloc::set_hard_limit(Some(96 * LIMIT))?;
    let request: Value = serde_json::from_reader(std::io::stdin().take(8 * LIMIT as u64))
        .map_err(|e| e.to_string())?;
    let code = request["source"].as_str().ok_or("expected source")?;
    let records = request["records"]
        .as_object()
        .ok_or("expected records")?
        .iter()
        .map(|(k, v)| {
            (
                MontyObject::string(k.clone()),
                MontyObject::string(v.as_str().unwrap_or("").to_string()),
            )
        })
        .collect::<Vec<_>>();
    let limits = ResourceLimits {
        max_feed_duration: Some(Duration::from_secs(3)),
        max_memory: Some(64 * LIMIT),
        ..Default::default()
    };
    let mut runner = monty::MontyRun::new(
        if code.contains("eden.") {
            format!(
                "{}\n{code}\nprint('\\n' + json.dumps(eden.requests))",
                include_str!("eden.py")
            )
        } else {
            code.to_owned()
        },
        "den.py",
        vec!["records".into(), "_subscriptions".into()],
        CompileOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    let mut stdout = String::new();
    let value = runner
        .run(
            vec![
                MontyObject::dict(records),
                MontyObject::string(request["subscriptions"].to_string()),
            ],
            ResourceTracker::new(limits),
            PrintWriter::collect_string(&mut stdout),
        )
        .map_err(|e| e.to_string())?
        .py_repr();
    if value.len() + stdout.len() > LIMIT {
        return Err("output exceeds 1 MiB".into());
    }
    if code.contains("eden.") {
        let (output, tasks) = stdout
            .trim_end()
            .rsplit_once('\n')
            .ok_or("missing dispatch output")?;
        let tasks: Value = serde_json::from_str(tasks).map_err(|e| e.to_string())?;
        println!(
            "{}",
            json!({"stdout":output,"result":value,"dispatch":tasks})
        );
    } else {
        println!("{}", json!({"stdout":stdout,"result":value}));
    }
    Ok(())
}
