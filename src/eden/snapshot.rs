// Electric Den https://github.com/bboxy450/bboxy450-den
// Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
//! Recorded inference is data. No replay path calls a harness or a tool.
use super::{Job, artifact, fetch, field, parse, run_path, save};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

pub(super) fn request(prompt: &str, flags: &[String]) -> String {
    digest(&json!([prompt, flags]).to_string())
}

#[derive(Default)]
pub(super) struct Snapshot {
    nodes: BTreeMap<String, Value>,
    order: Vec<String>,
}

impl Snapshot {
    pub fn record(
        &mut self,
        prefix: &str,
        job: &Job,
        prompt: &str,
        answer: &str,
    ) -> Result<(), String> {
        let name = &job.record.name;
        let parents: Vec<_> = job
            .needs
            .iter()
            .map(|id| json!([id, self.nodes[id]["result"]]))
            .collect();
        let task = digest(&job.source);
        let state = digest(&json!([task, prompt, parents]).to_string());
        let receipt = format!(
            "module outputs.{name}\nrecipe {name} {{\n title \"Recorded reply\"\n state {}\n body {}\n}}\n",
            json!(state),
            json!(answer)
        );
        save(&format!("{prefix}/outputs/{name}.den"), &receipt)?;
        self.nodes.insert(
            name.clone(),
            json!({"name":name,"task":task,"request":prompt,"parents":parents,
            "feed_from":job.feed_from,"state":state,"result":digest(&receipt)}),
        );
        self.order.push(name.clone());
        Ok(())
    }

    pub fn finish(self, prefix: &str, source: &str, jobs: &[Job]) -> Result<(), String> {
        if jobs.len() != self.nodes.len() {
            eprintln!("Run stopped before completion. No compiled graph written.");
            return Ok(());
        }
        // Stable plan order for the graph. Completion order only drives playback.
        let nodes: Vec<_> = jobs.iter().map(|j| &self.nodes[&j.record.name]).collect();
        let body = json!({"version":1,"source":digest(source),"nodes":nodes,"order":self.order})
            .to_string();
        let mut text = format!(
            "module runs.Compiled\nrecipe Compiled {{\n title \"Recorded Den run\"\n digest {}\n link \"start.den\"\n",
            json!(digest(&body))
        );
        for j in jobs {
            let name = &j.record.name;
            text.push_str(&format!(
                " link \"tasks/{name}.den\"\n link \"outputs/{name}.den\"\n"
            ));
        }
        text.push_str(&format!(" body {}\n}}\n", json!(body)));
        save(&format!("{prefix}/compiled.den"), &text)
    }
}

pub(super) fn replay(
    run: &str,
    source: &str,
    json_mode: bool,
    view: Option<artifact::View>,
) -> Result<bool, String> {
    let prefix = run_path(run)?;
    let manifest = parse(&fetch(&format!("{prefix}/compiled.den"))?)?;
    let body = field(&manifest, "body")?;
    if digest(&body) != field(&manifest, "digest")? {
        return Err("compiled graph checksum mismatch".into());
    }
    let data: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    if data["version"] != 1
        || data["source"] != digest(source)
        || fetch(&format!("{prefix}/start.den"))? != source
    {
        return Err("source or snapshot version changed; refusing replay".into());
    }
    let mut results = BTreeMap::new();
    let mut hashes = BTreeMap::new();
    for node in data["nodes"].as_array().ok_or("missing nodes")? {
        let name = node["name"].as_str().ok_or("missing node name")?;
        if name.contains('/') {
            return Err("invalid node name".into());
        }
        for parent in node["parents"].as_array().ok_or("missing parents")? {
            let id = parent[0].as_str().ok_or("invalid parent")?;
            if hashes.get(id) != Some(&parent[1]) {
                return Err(format!("broken dependency: {id}"));
            }
        }
        let state = digest(&json!([node["task"], node["request"], node["parents"]]).to_string());
        if state != node["state"] {
            return Err(format!("invalid input state: {name}"));
        }
        hashes.insert(name, node["result"].clone());
        let task = fetch(&format!("{prefix}/tasks/{name}.den"))?;
        let receipt = fetch(&format!("{prefix}/outputs/{name}.den"))?;
        let record = parse(&receipt)?;
        if digest(&task) != node["task"]
            || digest(&receipt) != node["result"]
            || field(&record, "state")? != node["state"]
            || record.name != name
        {
            return Err(format!("changed task or result: {name}"));
        }
        if results
            .insert(name, (node, field(&record, "body")?))
            .is_some()
        {
            return Err("duplicate node".into());
        }
    }
    let mut answers = Vec::new();
    for name in data["order"].as_array().ok_or("missing order")? {
        let answer = results
            .remove(name.as_str().ok_or("invalid task ID")?)
            .ok_or("invalid output order")?;
        answers.push(answer);
    }
    if !results.is_empty() {
        return Err("incomplete output order".into());
    }
    // Validate the entire snapshot before emitting even the first answer.
    if let Some(view) = view {
        view.show(run, answers, json_mode)?;
    } else if json_mode {
        let replies: Vec<_> = answers
            .iter()
            .map(|(node, body)| (&node["name"], body))
            .collect();
        println!("{}", json!({"graph":data,"answers":replies}));
    } else {
        for (_, answer) in answers {
            println!("{answer}")
        }
    }
    Ok(true)
}
