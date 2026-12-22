use super::*;
use serde_json::json;
use std::io::Read;

fn send(port: u16, headers: &str, body: &str) -> (String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

fn send_raw(port: u16, request: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "{request}").unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn messages_with_the_token_reach_the_editor_and_get_its_answer() {
    let endpoint = Endpoint::start(0, "secret".into(), Arc::new(|| {})).unwrap();
    let port = endpoint.port();
    assert!(endpoint.url().ends_with("/mcp"));
    let answering = std::thread::spawn(move || {
        let mut answered = 0;
        while answered < 2 {
            for incoming in endpoint.poll() {
                let reply = incoming.message.get("id").map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": {} }));
                incoming.answer(reply);
                answered += 1;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let auth = "Authorization: Bearer secret\r\n";
    let (status, body) = send(port, auth, r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["id"], 1);
    let (status, _) = send(port, auth, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!(status, "HTTP/1.1 202 Accepted");
    answering.join().unwrap();
}

#[test]
fn requests_without_the_token_or_from_other_pages_are_refused() {
    let endpoint = Endpoint::start(0, "secret".into(), Arc::new(|| {})).unwrap();
    let port = endpoint.port();
    assert_eq!(send(port, "", "{}").0, "HTTP/1.1 401 Unauthorized");
    assert_eq!(send(port, "Authorization: Bearer secreT\r\n", "{}").0, "HTTP/1.1 401 Unauthorized");
    assert_eq!(send(port, "Authorization: Bearer secret\r\nOrigin: http://evil.example\r\n", "{}").0, "HTTP/1.1 403 Forbidden");
    assert_eq!(send(port, "Authorization: Bearer secret\r\n", "[1]").0, "HTTP/1.1 400 Bad Request");
}

#[test]
fn only_the_endpoint_itself_is_an_allowed_origin() {
    assert!(origin_allowed(None, 5) && origin_allowed(Some("http://localhost:5"), 5) && !origin_allowed(Some("http://localhost:6"), 5));
}

#[test]
fn host_version_and_method_headers_are_checked() {
    let endpoint = Endpoint::start(0, "secret".into(), Arc::new(|| {})).unwrap();
    let port = endpoint.port();
    let auth = "Authorization: Bearer secret\r\n";
    let ping = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
    // A Host that names another computer (DNS rebinding) is refused.
    let answer = send_raw(
        port,
        &format!("POST {PATH} HTTP/1.1\r\nHost: evil.example\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{ping}", ping.len()),
    );
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(answer.contains("\"id\":7"), "JSON-RPC error with the id: {answer}");
    // An unsupported protocol version is refused with its code.
    let (status, body) = send(port, &format!("{auth}MCP-Protocol-Version: 2099-01-01\r\n"), ping);
    assert_eq!(status, "HTTP/1.1 400 Bad Request");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], -32022);
    // Mcp-Method must match the message.
    let (status, body) = send(port, &format!("{auth}MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\n"), ping);
    assert_eq!(status, "HTTP/1.1 400 Bad Request");
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], -32020);
    // The modern revision requires Mcp-Method.
    let (status, _) = send(port, &format!("{auth}MCP-Protocol-Version: 2026-07-28\r\n"), ping);
    assert_eq!(status, "HTTP/1.1 400 Bad Request");
    // 401 names the scheme and answers as JSON-RPC.
    let answer = send_raw(port, &format!("POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"));
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    assert!(answer.contains("WWW-Authenticate: Bearer"), "{answer}");
    assert!(answer.contains("\"jsonrpc\":\"2.0\""), "{answer}");
    assert!(host_allowed(Some("127.0.0.1"), port) && host_allowed(Some(&format!("localhost:{port}")), port));
    assert!(!host_allowed(Some("localhost:1"), port) && !host_allowed(None, port));
}

#[test]
fn oversized_and_malformed_heads_are_refused() {
    let endpoint = Endpoint::start(0, "secret".into(), Arc::new(|| {})).unwrap();
    let port = endpoint.port();
    let big = "x".repeat(MAX_LINE + 1);
    let answer = send_raw(port, &format!("POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Big: {big}\r\n\r\n"));
    assert!(answer.starts_with("HTTP/1.1 400"), "{}", &answer[..80.min(answer.len())]);
    let answer = send_raw(port, &format!("POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\nnot a header\r\n\r\n"));
    assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
    let answer = send_raw(
        port,
        &format!(
            "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer secret\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            MAX_BODY + 1
        ),
    );
    assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
}

#[test]
fn a_stopped_endpoint_frees_its_port_at_once() {
    let first = Endpoint::start(0, "old".into(), Arc::new(|| {})).unwrap();
    let port = first.port();
    // A new token: the endpoint stops and starts again on the same port right away.
    drop(first);
    let second = Endpoint::start(port, "new".into(), Arc::new(|| {}));
    assert!(second.is_ok(), "{:?}", second.err());
}
