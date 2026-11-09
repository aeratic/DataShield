//! The MCP bridge: `datashield-tui mcp`.
//!
//! A Model Context Protocol server on stdin/stdout, the shape Claude Code,
//! Codex and the other local agents start a tool server in. It owns NOTHING:
//! no vault, no key, no index. Every tool call is translated into one request
//! to the localhost agent API (`api.rs`) of the DataShield that is running on
//! this machine, and the answer is handed back as text. When no DataShield is
//! up, or no vault is open, the tool says so and the agent asks the user.
//!
//! Where the token comes from: `agent.json` in the data directory (see
//! `App::sync_agent_file`), which exists only while the server is up AND the
//! user has switched the `token file (MCP)` row on. It is re-read on EVERY
//! call — the token changes each session, a lock removes the file, and the
//! bridge must notice both without being restarted.
//!
//! The protocol here is the small, synchronous core of MCP (2024-11-05):
//! `initialize`, `tools/list`, `tools/call`, `ping`, newline-delimited
//! JSON-RPC 2.0. Nothing is streamed, no async runtime is introduced; one
//! request in, one response out, in order.

use anyhow::Result;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::time::Duration;
use zeroize::Zeroizing;

const PROTOCOL: &str = "2024-11-05";

/// The tools, as `tools/list` describes them — one per API endpoint a local
/// agent has a use for, each gated by the same setting as the endpoint.
fn tools() -> Value {
    json!([
        {
            "name": "datashield_status",
            "description": "Whether DataShield is running on this machine and a vault is open for this agent. Call it first when another tool answers that the vault is locked.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "datashield_search",
            "description": "Search the open DataShield vault. scope 'items' finds entries (logins, cards, notes: labels, categories and non-secret field text; secret values are never searched or returned). scope 'memo' searches the Memorandum notes. Returns ids, labels, snippets and scores; use an id with datashield_reveal or datashield_totp.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "What to look for (natural language works when semantic search is on)." },
                    "scope": { "type": "string", "enum": ["items", "memo"], "default": "items" },
                    "mode": { "type": "string", "enum": ["literal", "rag"], "description": "Force literal or semantic matching; omit for the best available." },
                    "k": { "type": "integer", "minimum": 1, "maximum": 50, "default": 8 }
                },
                "required": ["query"],
                "additionalProperties": false
            }
        },
        {
            "name": "datashield_reveal",
            "description": "Read the fields of one item, SECRET VALUES INCLUDED (password, TOTP seed...). Only works when the user has switched 'API reveal' on in DataShield's settings; otherwise it answers not-found. Pass field to get a single field.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The item id from datashield_search." },
                    "field": { "type": "string", "description": "One field key, e.g. 'password' or 'username'." }
                },
                "required": ["id"],
                "additionalProperties": false
            }
        },
        {
            "name": "datashield_totp",
            "description": "The current 6-digit one-time code of an item that has a TOTP seed, and how many seconds it stays valid. The seed itself never leaves. Only works when the user has switched 'API TOTP' on in DataShield's settings (RAG / API section).",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string", "description": "The item id from datashield_search." } },
                "required": ["id"],
                "additionalProperties": false
            }
        }
    ])
}

/// Serves stdin until it closes. Never returns an error for a bad client
/// message — those are answered as JSON-RPC errors — only for a broken pipe.
pub fn run() -> Result<()> {
    let agent_file = crate::paths::resolve()?.agent_file;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Some(reply) = handle_line(&line, &agent_file) else {
            continue;
        };
        let mut text = Zeroizing::new(reply.to_string());
        text.push('\n');
        out.write_all(text.as_bytes())?;
        out.flush()?;
    }
    Ok(())
}

/// One JSON-RPC message in, the response out — `None` for a notification
/// (no `id`), which gets no answer by the protocol.
fn handle_line(line: &str, agent_file: &std::path::Path) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(Value::Null, -32700, "parse error")),
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    // a notification: nothing goes back, whatever it was
    let id = match id {
        Some(id) if !id.is_null() => id,
        _ => return None,
    };
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "datashield", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "DataShield is the user's local password manager. Search with datashield_search; values only leave through datashield_reveal and only when the user enabled it. If a tool answers that the vault is locked, ask the user to open DataShield and unlock a vault.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call(&params, agent_file),
        _ => Err((-32601, "method not found".to_string())),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error(id, code, &message),
    })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// `tools/call`: the tool's result is ALWAYS a tool result (text, maybe
/// `isError`), never a JSON-RPC error — an agent reads the former, and "the
/// vault is locked" is an answer for it to act on, not a protocol failure.
fn call(params: &Value, agent_file: &std::path::Path) -> Result<Value, (i64, String)> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let outcome = match name {
        "datashield_status" => status(agent_file),
        "datashield_search" => {
            let body = json!({
                "scope": args.get("scope").and_then(Value::as_str).unwrap_or("items"),
                "query": args.get("query").and_then(Value::as_str).unwrap_or(""),
                "mode": args.get("mode"),
                "k": args.get("k"),
            });
            unless_locked(agent_file, post(agent_file, "/search", &body).map(pretty))
        }
        "datashield_reveal" => {
            let body = json!({ "id": args.get("id"), "field": args.get("field") });
            let out = post(agent_file, "/reveal", &body).map(pretty).map_err(|e| match e.as_str() {
                "not-found" => "not-found: either no item has that id, or 'API reveal' is off in DataShield's settings (RAG / API section) — ask the user to switch it on if they want values read.".to_string(),
                _ => e,
            });
            unless_locked(agent_file, out)
        }
        "datashield_totp" => {
            let body = json!({ "id": args.get("id") });
            let out = post(agent_file, "/totp", &body).map(pretty).map_err(|e| match e.as_str() {
                "not-found" => "not-found: either no item has that id, it has no TOTP, or 'API TOTP' is off in DataShield's settings (RAG / API section) — ask the user to switch it on if they want one-time codes.".to_string(),
                _ => e,
            });
            unless_locked(agent_file, out)
        }
        _ => return Err((-32602, format!("unknown tool {name}"))),
    };
    Ok(match outcome {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": true }),
    })
}

fn pretty(v: Value) -> String {
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Where the API is, and how to speak to it — read fresh for every call.
struct Door {
    port: u16,
    token: Zeroizing<String>,
}

const LOCKED: &str = "vault-locked: DataShield is not running, no vault is open, or the 'token file (MCP)' setting is off. Ask the user to open DataShield, unlock a vault and check settings → RAG / API → token file (MCP).";
/// The API answers but says no vault is open (the server stays up with an
/// empty snapshot while `API unlock` is on).
const CLOSED: &str = "vault-locked: DataShield is running but no vault is open. Ask the user to unlock a vault in DataShield, then try again.";

/// Whether the API says a vault is open right now. `None` when it cannot be
/// asked (no token file, no server) — the caller already has an answer then.
fn vault_open(agent_file: &std::path::Path) -> Option<bool> {
    post(agent_file, "/status", &json!({}))
        .ok()?
        .get("vault_open")?
        .as_bool()
}

/// An answer that may really mean "the vault is locked": an empty search, a
/// `not-found` for an id that was valid a minute ago. Asked once per such
/// answer, so the agent is told the truth it can act on.
fn unless_locked(
    agent_file: &std::path::Path,
    outcome: Result<String, String>,
) -> Result<String, String> {
    let suspicious = match &outcome {
        Ok(text) => text.contains("\"hits\": []"),
        Err(text) => text.starts_with("not-found"),
    };
    if suspicious && vault_open(agent_file) == Some(false) {
        return Err(CLOSED.to_string());
    }
    outcome
}

fn door(agent_file: &std::path::Path) -> Result<Door, String> {
    let text = Zeroizing::new(std::fs::read_to_string(agent_file).map_err(|_| LOCKED.to_string())?);
    let v: Value = serde_json::from_str(&text).map_err(|_| LOCKED.to_string())?;
    let port = v
        .get("port")
        .and_then(Value::as_u64)
        .ok_or_else(|| LOCKED.to_string())? as u16;
    let token = v
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| LOCKED.to_string())?;
    Ok(Door {
        port,
        token: Zeroizing::new(token.to_string()),
    })
}

fn status(agent_file: &std::path::Path) -> Result<String, String> {
    let door = door(agent_file)?;
    let answer = post(agent_file, "/status", &json!({}))?;
    match answer.get("vault_open").and_then(Value::as_bool) {
        Some(true) => Ok(format!(
            "open: DataShield is listening on 127.0.0.1:{} and a vault is open for this agent.",
            door.port
        )),
        _ => Err(CLOSED.to_string()),
    }
}

/// One POST to the API. `Err` carries the API's own `error` word, or a
/// sentence when the API could not be reached at all.
fn post(agent_file: &std::path::Path, path: &str, body: &Value) -> Result<Value, String> {
    let door = door(agent_file)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(2))
        .timeout_read(Duration::from_secs(30))
        .build();
    let url = format!("http://127.0.0.1:{}{}", door.port, path);
    let text = Zeroizing::new(body.to_string());
    let sent = agent
        .post(&url)
        .set("Authorization", &format!("Bearer {}", door.token.as_str()))
        .set("Content-Type", "application/json")
        .send_string(&text);
    match sent {
        Ok(resp) => {
            let raw = Zeroizing::new(resp.into_string().map_err(|e| e.to_string())?);
            serde_json::from_str(&raw).map_err(|e| e.to_string())
        }
        Err(ureq::Error::Status(401, _)) => Err(LOCKED.to_string()),
        Err(ureq::Error::Status(_, resp)) => {
            let raw = resp.into_string().unwrap_or_default();
            let word = serde_json::from_str::<Value>(&raw)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string))
                .unwrap_or(raw);
            Err(word)
        }
        Err(ureq::Error::Transport(_)) => Err(LOCKED.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_agent(dir: &tempfile::TempDir, port: u16) -> std::path::PathBuf {
        let p = dir.path().join("agent.json");
        std::fs::write(&p, format!(r#"{{"port":{port},"token":"deadbeef"}}"#)).unwrap();
        p
    }

    #[test]
    fn initialize_answers_with_tools_capability_and_the_crate_version() {
        let dir = tempfile::tempdir().unwrap();
        let reply = handle_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            dir.path(),
        )
        .unwrap();
        assert_eq!(reply["result"]["protocolVersion"], PROTOCOL);
        assert_eq!(
            reply["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
        assert!(reply["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn a_notification_gets_no_answer() {
        let dir = tempfile::tempdir().unwrap();
        assert!(handle_line(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            dir.path()
        )
        .is_none());
    }

    #[test]
    fn tools_list_names_the_four_tools() {
        let dir = tempfile::tempdir().unwrap();
        let reply = handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            dir.path(),
        )
        .unwrap();
        let names: Vec<&str> = reply["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "datashield_status",
                "datashield_search",
                "datashield_reveal",
                "datashield_totp"
            ]
        );
    }

    #[test]
    fn without_the_token_file_every_tool_says_the_vault_is_locked_as_a_tool_error() {
        let dir = tempfile::tempdir().unwrap();
        let line = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"datashield_search","arguments":{"query":"x"}}}"#;
        let reply = handle_line(line, &dir.path().join("agent.json")).unwrap();
        assert_eq!(reply["result"]["isError"], true);
        assert!(reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("vault-locked"));
        assert!(
            reply.get("error").is_none(),
            "a locked vault is an answer, not a protocol error"
        );
    }

    #[test]
    fn a_stale_token_file_pointing_at_a_dead_port_reads_as_locked() {
        let dir = tempfile::tempdir().unwrap();
        // bind-and-drop to get a port nothing listens on
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let p = tmp_agent(&dir, port);
        let err = post(&p, "/search", &json!({})).unwrap_err();
        assert!(err.starts_with("vault-locked"));
    }

    /// The whole chain, against a REAL server: token file → bearer → `/search`
    /// → hits, then the file gone → `vault-locked`, with nothing restarted.
    #[test]
    fn against_a_live_api_the_bridge_searches_and_then_notices_the_token_file_going() {
        use crate::api::{ApiEntry, ApiIndex, ApiPolicy, ApiServer};
        let _guard = crate::api::port_guard();
        let index = ApiIndex {
            items: vec![ApiEntry {
                id: "i1".to_string(),
                ts: None,
                label: Some("Acme".to_string()),
                category: Some("Login".to_string()),
                caption: None,
                text: "Acme\nLogin\nusername\nbruno@example.com".to_string(),
                vec: None,
            }],
            vault_open: true,
            ..ApiIndex::default()
        };
        let server = ApiServer::start(0, index, std::path::PathBuf::new(), ApiPolicy::default())
            .expect("bound");
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("agent.json");
        std::fs::write(
            &p,
            format!(
                r#"{{"port":{},"token":"{}"}}"#,
                server.port(),
                server.token().as_str()
            ),
        )
        .unwrap();

        let line = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"datashield_search","arguments":{"query":"acme","mode":"literal"}}}"#;
        let reply = handle_line(line, &p).unwrap();
        assert!(reply["result"].get("isError").is_none(), "{reply}");
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("\"id\": \"i1\""), "{text}");
        assert!(text.contains("bruno@example.com"), "{text}");

        let status = handle_line(r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"datashield_status"}}"#, &p).unwrap();
        assert!(
            status["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("open:"),
            "{status}"
        );

        // the vault closes but the server stays (API unlock on): an empty
        // search is reported as "locked", not as "no hits"
        server.refresh(ApiIndex {
            vault_open: false,
            ..ApiIndex::default()
        });
        let reply = handle_line(line, &p).unwrap();
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        assert!(
            reply["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("no vault is open"),
            "{reply}"
        );

        // a lock in the app removes the file: the very next call sees it
        std::fs::remove_file(&p).unwrap();
        let reply = handle_line(line, &p).unwrap();
        assert_eq!(reply["result"]["isError"], true);
        let port = server.port();
        server.stop();
        assert!(crate::api::wait_port_closed(port));
    }

    #[test]
    fn an_unknown_tool_is_a_protocol_error() {
        let dir = tempfile::tempdir().unwrap();
        let line = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}"#;
        let reply = handle_line(line, dir.path()).unwrap();
        assert_eq!(reply["error"]["code"], -32602);
    }

    #[test]
    fn garbage_is_a_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let reply = handle_line("{not json", dir.path()).unwrap();
        assert_eq!(reply["error"]["code"], -32700);
    }
}
