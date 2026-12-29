// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Model Context Protocol over standard input and output.

use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use antimatter_core::error::Result;
use antimatter_core::ingest::{MARK, read_line};
use antimatter_core::keeper;
use antimatter_core::paths::Paths;
use antimatter_core::shelf::Shelf;
use antimatter_core::store::Store;
use antimatter_core::text::tame;
use serde_json::{Value, json};

use crate::{say, tools};

const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn serve(paths: &Paths) {
    let background = paths.clone();
    std::thread::spawn(move || keeper::keep(&background));
    answer_all(paths, std::io::stdin().lock(), std::io::stdout().lock());
    if let Err(e) = Shelf::new(&paths.home).release(std::process::id()) {
        eprintln!("antimatter: could not switch off added skills: {e}");
    }
}

fn answer_all(paths: &Paths, mut input: impl BufRead, mut output: impl Write) {
    let mut server = Server { paths, store: None };
    let mut line = Vec::new();
    loop {
        line.clear();
        match input.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        let reply = match read_line(&line) {
            None => Some(failure(Value::Null, -32700, "Parse error")),
            Some(Value::Array(batch)) if batch.is_empty() => Some(failure(Value::Null, -32600, "Invalid request")),
            Some(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.into_iter().filter_map(|r| server.answer(r)).collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Some(request) => server.answer(request),
        };
        if let Some(reply) = reply
            && writeln!(output, "{reply}").and_then(|()| output.flush()).is_err()
        {
            return; // Claude Code is gone
        }
    }
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

struct Server<'a> {
    paths: &'a Paths,
    /// Opened by the first tool call, so that a damaged archive is reported where someone reads it.
    store: Option<Store>,
}

impl Server<'_> {
    /// `None` for notifications and replies, which get no answer.
    fn answer(&mut self, mut request: Value) -> Option<Value> {
        let Some(fields) = request.as_object_mut() else {
            return Some(failure(Value::Null, -32600, "Invalid request"));
        };
        let method = fields.remove("method")?;
        let id = fields.remove("id")?;
        let params = fields.remove("params").unwrap_or_default();
        let result = match method.as_str() {
            Some("initialize") => self.greet(&params),
            Some("ping") => json!({}),
            Some("tools/list") => json!({"tools": tools::specs()}),
            Some("tools/call") => {
                let name = params["name"].as_str().unwrap_or_default();
                if !tools::exists(name) {
                    return Some(failure(id, -32602, &format!("Unknown tool: {name}")));
                }
                self.call(name, &params["arguments"])
            }
            Some(other) => return Some(failure(id, -32601, &format!("Method not found: {other}"))),
            None => return Some(failure(id, -32600, "Invalid request")),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn greet(&self, params: &Value) -> Value {
        let asked = params["protocolVersion"].as_str().filter(|v| PROTOCOLS.contains(v));
        json!({
            "protocolVersion": asked.unwrap_or(PROTOCOLS[0]),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "Antimatter", "version": env!("CARGO_PKG_VERSION")},
            "instructions": say::instructions(&self.paths.home, params["clientInfo"]["name"].as_str()),
        })
    }

    fn call(&mut self, name: &str, arguments: &Value) -> Value {
        // A bug in one tool must not take the whole server down.
        let done = catch_unwind(AssertUnwindSafe(|| self.run(name, arguments)));
        let (text, bad) = match done {
            Ok(Ok(text)) => (text, false),
            Ok(Err(e)) => (format!("Error: {e}"), true),
            Err(_) => {
                self.store = None;
                ("Error: this call failed inside Antimatter. Other calls still work.".to_owned(), true)
            }
        };
        json!({"content": [{"type": "text", "text": tame(&format!("{MARK} {text}"))}], "isError": bad})
    }

    fn run(&mut self, name: &str, arguments: &Value) -> Result<String> {
        let store = match &mut self.store {
            Some(open) => open,
            none => none.insert(Store::open(self.paths.clone(), Duration::from_secs(10))?),
        };
        tools::call(store, name, arguments)
    }
}

#[cfg(test)]
#[path = "serve_tests.rs"]
mod tests;
