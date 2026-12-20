use std::process::Stdio;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{ChildStdin, ChildStdout, Command};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn send(stdin: &mut ChildStdin, value: &Value) {
    let mut line = value.to_string();
    line.push('\n');
    stdin.write_all(line.as_bytes()).await.expect("write");
    stdin.flush().await.expect("flush");
}

async fn recv(lines: &mut Lines<BufReader<ChildStdout>>) -> Value {
    let line = lines
        .next_line()
        .await
        .expect("read stdout")
        .expect("server wrote a response line");
    serde_json::from_str(&line).expect("valid JSON-RPC line")
}

#[tokio::test]
async fn binary_honours_base_url_flag_and_serves_tools_over_stdio() {
    let mock = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/types"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{"decisionTypes": [
                {"uid": "Δ.1", "label": "ΑΝΑΘΕΣΗ", "allowedInDecisions": true},
                {"uid": "2.4.1", "label": "ΚΑΤΗΓΟΡΙΑ", "allowedInDecisions": false}
            ]}"#,
            "application/json",
        ))
        .mount(&mock)
        .await;

    // A trailing slash on the base URL must be tolerated.
    let mut child = Command::new(env!("CARGO_BIN_EXE_diavgeia-mcp"))
        .arg("--base-url")
        .arg(format!("{}/", mock.uri()))
        .arg("--log-level")
        .arg("error")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn diavgeia-mcp");

    let mut stdin = child.stdin.take().expect("stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "cli-test", "version": "0.1"}
            }
        }),
    )
    .await;
    let init = recv(&mut lines).await;
    assert_eq!(init["result"]["serverInfo"]["name"], "diavgeia-mcp");

    send(
        &mut stdin,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;

    send(
        &mut stdin,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    )
    .await;
    let listed = recv(&mut lines).await;
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(names.len(), 14);
    for expected in [
        "search_decisions",
        "advanced_search",
        "get_decision",
        "get_decision_history",
        "find_organizations",
        "get_dictionary",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "get_decision_types", "arguments": {}}
        }),
    )
    .await;
    let called = recv(&mut lines).await;
    let text = called["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    let parsed: Value = serde_json::from_str(text).expect("tool output is JSON");
    assert_eq!(parsed["count"].as_u64(), Some(1));
    assert_eq!(parsed["types"][0]["uid"], "Δ.1");

    let requests = mock.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url.path(), "/types");

    drop(stdin);
    let _ = child.kill().await;
}
