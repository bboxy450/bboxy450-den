// Electric Den https://github.com/bboxy450/bboxy450-den
// Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
//! Read-only views over fully verified snapshot answers.
use super::{field, parse};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

pub(super) enum View {
    List,
    Get(String),
    Check(String),
}

impl View {
    pub fn show(
        self,
        run: &str,
        answers: Vec<(&Value, String)>,
        json_mode: bool,
    ) -> Result<(), String> {
        let mut output = match self {
            Self::List => Value::Array(
                answers
                    .iter()
                    .map(|(node, answer)| describe(run, node, answer, false))
                    .collect(),
            ),
            Self::Get(ref id) | Self::Check(ref id) => {
                let (node, answer) = answers
                    .into_iter()
                    .find(|(node, _)| node["name"] == *id)
                    .ok_or("unknown artifact node")?;
                let item = describe(run, node, &answer, true);
                if matches!(self, Self::Check(_)) {
                    json!({"run":run,"node":id,"status":check(&item)?})
                } else {
                    item
                }
            }
        };
        if json_mode {
            println!("{output}");
        } else if let Some(items) = output.as_array() {
            for item in items {
                println!(
                    "{}  {} ({})  parents {}",
                    item["node"], item["name"], item["kind"], item["parents"]
                );
            }
        } else {
            let body = output.as_object_mut().and_then(|obj| obj.remove("answer"));
            println!("{output:#}");
            if let Some(Value::String(answer)) = body {
                println!("{answer}");
            }
        }
        Ok(())
    }
}

fn describe(run: &str, node: &Value, answer: &str, full: bool) -> Value {
    let mut item = json!({
        "run": run, "node": node["name"], "parents": node["parents"], "result": node["result"],
        "name": node["name"], "kind": "answer",
        "locator": format!("outputs/{}.den", node["name"].as_str().unwrap())
    });
    if let Ok(record) = parse(answer)
        && let (Ok(kind), Ok(locator)) = (field(&record, "kind"), field(&record, "locator"))
    {
        item["name"] = json!(record.name);
        item["kind"] = json!(kind);
        // Only publish simple handles. Never echo a URL, its credentials or its raw envelope.
        if !locator
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-./".contains(&b))
        {
            item["locator"] = Value::Null;
            return item;
        }
        item["locator"] = json!(locator);
        for key in ["digest", "operations"] {
            if let Ok(value) = field(&record, key) {
                item[key] = json!(value);
            }
        }
    }
    if full {
        item["answer"] = json!(answer);
    }
    item
}

fn check(item: &Value) -> Result<&'static str, String> {
    if item["kind"] != "file" {
        return Err("only local file artifacts can be checked".into());
    }
    let expected = item["digest"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("expected a SHA-256 digest")?;
    let path = item["locator"].as_str().ok_or("invalid file locator")?;
    if path
        .split('/')
        .any(|part| part.is_empty() || part.starts_with('.'))
    {
        return Err("expected a project-relative file".into());
    }
    let mut file = match open_local(Path::new(path)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok("missing"),
        Err(_) => return Err("unsafe or unreadable file".into()),
    };
    if !file.metadata().map_err(super::error)?.is_file() {
        return Err("expected a regular file".into());
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).map_err(super::error)?;
    Ok(
        if format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) {
            "matching"
        } else {
            "changed"
        },
    )
}

#[cfg(target_os = "macos")]
fn open_local(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    // Darwin fcntl.h: O_NOFOLLOW_ANY rejects links in every component.
    const O_NOFOLLOW_ANY: i32 = 0x20000000;
    const O_NONBLOCK: i32 = 4;
    fs::File::options()
        .read(true)
        .custom_flags(O_NOFOLLOW_ANY | O_NONBLOCK)
        .open(path)
}

#[cfg(target_os = "linux")]
fn open_local(path: &Path) -> io::Result<fs::File> {
    use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
    const O_NOFOLLOW: i32 = 0o400000;
    const O_NONBLOCK: i32 = 0o4000;
    let mut file = fs::File::open(".")?;
    for part in path {
        let base = format!("/proc/self/fd/{}", file.as_raw_fd());
        file = fs::File::options()
            .read(true)
            .custom_flags(O_NOFOLLOW | O_NONBLOCK)
            .open(Path::new(&base).join(part))?;
    }
    Ok(file)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn open_local(_: &Path) -> io::Result<fs::File> {
    Err(io::ErrorKind::Unsupported.into())
}
