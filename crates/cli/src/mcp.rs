//! One stdio connection = one scope. No general filesystem, scan, history,
//! cleanup, process control, shell or collection of other tasks is exposed.
use afterrun_core::Engine;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{self, BufRead, Read, Write},
};

const MAX_LINE: u64 = 1 << 20;
const VERSION: &str = "2025-06-18";

fn tools() -> Value {
    json!({"tools":[
        {"name":"scratch_create","description":"Create a new private temporary directory for disposable work. Never put deliverables, credentials or repositories inside it.",
        "inputSchema":{"type":"object","properties":{"name":{"type":"string","minLength":1,"maxLength":100}},"required":["name"],"additionalProperties":false}},
        {"name":"scratch_finish","description":"Declare a scratch folder created on this connection disposable after the user's retention period. Verify exports first. This does not move or delete files.",
        "inputSchema":{"type":"object","properties":{"id":{"type":"string"},"disposable":{"type":"boolean","enum":[true]}},"required":["id","disposable"],"additionalProperties":false}}
    ]})
}

fn call(params: &Value, owned: &mut HashSet<String>) -> Result<Value> {
    let args = params["arguments"]
        .as_object()
        .context("Missing arguments")?;
    match params["name"].as_str() {
        Some("scratch_create") => {
            ensure!(
                args.len() == 1 && owned.len() < 100,
                "Invalid arguments or too many tasks"
            );
            let task = Engine::open()?.create_task(
                params["arguments"]["name"]
                    .as_str()
                    .context("Expected name")?,
            )?;
            owned.insert(task.id.clone());
            Ok(json!({"id":task.id,"path":task.path}))
        }
        Some("scratch_finish") => {
            let id = params["arguments"]["id"].as_str().context("Expected id")?;
            ensure!(
                args.len() == 2 && params["arguments"]["disposable"] == true && owned.contains(id),
                "Only this connection's disposable tasks are allowed"
            );
            Engine::open()?.change_task(id, true)?;
            owned.remove(id);
            Ok(json!({"finished":id}))
        }
        _ => anyhow::bail!("Unknown tool"),
    }
}

fn reply(id: Value, body: Value) -> Result<()> {
    let mut out = json!({"jsonrpc":"2.0","id":id});
    out.as_object_mut()
        .unwrap()
        .extend(body.as_object().unwrap().clone());
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{out}")?;
    stdout.flush()?;
    Ok(())
}

pub fn serve() -> Result<()> {
    let mut owned = HashSet::new();
    let mut stdin = io::stdin().lock();
    let mut initialized = false;
    let mut session = None;
    loop {
        let mut line = Vec::new();
        if stdin
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        ensure!(line.len() <= MAX_LINE as usize, "Message too large");
        let Ok(req) = serde_json::from_slice::<Value>(&line) else {
            reply(
                Value::Null,
                json!({"error":{"code":-32700,"message":"Parse error"}}),
            )?;
            continue;
        };
        let method = req["method"].as_str().unwrap_or("");
        if req["jsonrpc"] != "2.0" || method.is_empty() {
            reply(
                Value::Null,
                json!({"error":{"code":-32600,"message":"Invalid request"}}),
            )?;
            continue;
        }
        let Some(id) = req.get("id") else {
            if initialized && session.is_none() && method == "notifications/initialized" {
                // Observability is optional and cannot block a client's work.
                session = Engine::open().and_then(|e| e.register_mcp()).ok();
            }
            continue;
        };
        let body = match method {
            "initialize" => {
                initialized = true;
                json!({"result":{"protocolVersion":VERSION,"capabilities":{"tools":{}},
                    "serverInfo":{"name":"afterrun","version":env!("CARGO_PKG_VERSION")}}})
            }
            "ping" => json!({"result":{}}),
            _ if !initialized => json!({"error":{"code":-32002,"message":"Not initialized"}}),
            "tools/list" => json!({"result":tools()}),
            "tools/call" => {
                let (failed, text) = match call(&req["params"], &mut owned) {
                    Ok(v) => (false, v.to_string()),
                    Err(err) => (true, err.to_string()),
                };
                json!({"result":{"isError":failed,"content":[{"type":"text","text":text}]}})
            }
            _ => json!({"error":{"code":-32601,"message":"Method not found"}}),
        };
        reply(id.clone(), body)?;
    }
}
