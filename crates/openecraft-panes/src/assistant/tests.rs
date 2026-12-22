use super::*;
use openecraft_assistant::chat::Role;

#[test]
fn providers_are_added_and_removed_with_ids_of_their_own() {
    let mut s = Settings::default();
    assert!(s.provider().is_none());
    let a = s.add(Kind::Anthropic);
    let o = s.add(Kind::Ollama);
    assert_ne!(a, o);
    assert_eq!(s.provider().unwrap().id, o, "the new provider is used");
    s.remove(&o);
    assert_eq!(s.provider().unwrap().id, a);
    let kept: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(kept, s);
    assert!(!serde_json::to_string(&s).unwrap().contains("key"), "no keys in the settings");
}

#[test]
fn chats_are_kept_with_the_request_as_title() {
    let mut a = Assistant::new(Settings::default());
    a.keep_chat();
    assert!(a.chats.is_empty(), "an empty chat is not kept");
    a.agent.ask(None, "Draw a motor starter".into());
    a.keep_chat();
    assert_eq!((a.chats.len(), a.chats[0].title.as_str()), (1, "Draw a motor starter"));
    let id = a.chat.unwrap();
    a.keep_chat();
    assert_eq!(a.chats.len(), 1, "the same chat is updated");
    a.new_chat();
    assert!(a.agent.messages.is_empty());
    a.open_chat(id);
    assert_eq!(a.agent.messages[0].role, Role::User);
    a.delete_chat(id);
    assert!(a.chats.is_empty() && a.agent.messages.is_empty());
}

#[test]
fn an_error_answer_ends_the_request_with_its_message() {
    let mut a = Assistant::new(Settings::default());
    a.settings.add(Kind::Anthropic);
    a.agent.ask(None, "Hi".into());
    let p = a.settings.provider().unwrap().clone();
    a.agent.request(&p, "k", "", &[]).unwrap();
    let gen = a.generation.fetch_add(1, Ordering::SeqCst) + 1;
    a.inbox.lock().unwrap().extend([Event::Status(gen, 401), Event::Chunk(gen, br#"{"error":{"message":"invalid x-api-key"}}"#.to_vec()), Event::End(gen)]);
    a.poll();
    assert!(!a.agent.busy());
    assert!(a.agent.notice.as_deref().unwrap().contains("invalid x-api-key"));
}

#[test]
fn a_chat_keeps_the_session_of_its_program() {
    let mut a = Assistant::new(Settings::default());
    a.agent.ask(None, "List the pages".into());
    a.agent.session = Some(Session { kind: Kind::ClaudeCode, id: "s1".into() });
    a.keep_chat();
    let id = a.chat.unwrap();
    a.new_chat();
    assert_eq!(a.agent.session, None);
    a.open_chat(id);
    assert_eq!(a.agent.session, Some(Session { kind: Kind::ClaudeCode, id: "s1".into() }));
    // Chats kept before programs existed have no session.
    let old: Chat = serde_json::from_str(r#"{"id":1,"title":"t","when":"w","messages":[]}"#).unwrap();
    assert_eq!(old.session, None);
}

#[test]
fn a_program_that_is_missing_ends_the_request_with_a_message() {
    let mut a = Assistant::new(Settings::default());
    let id = a.settings.add(Kind::Codex);
    a.settings.providers[0].program = "/nowhere/codex-missing".into();
    let p = a.settings.providers.iter().find(|p| p.id == id).unwrap().clone();
    a.agent.ask(None, "Hi".into());
    let (input, session) = a.agent.program_request(p.kind, "Rules.").unwrap();
    a.start_program(&egui::Context::default(), &p, input, session);
    assert!(!a.agent.busy());
    assert!(a.agent.notice.as_deref().is_some_and(|n| n.contains("/nowhere/codex-missing")));
    a.stop();
}

#[test]
fn changes_waiting_for_the_user_are_refused_when_the_endpoint_stops() {
    use std::io::{Read, Write};
    let endpoint = Endpoint::start(0, "old".into(), Arc::new(|| {})).unwrap();
    let port = endpoint.port();
    let asking = std::thread::spawn(move || {
        let body = r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#;
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer old\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        answer
    });
    let incoming = loop {
        if let Some(incoming) = endpoint.poll().pop() {
            break incoming;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let mut a = Assistant::new(Settings::default());
    a.external.push_back(External { incoming, tool: "set_property".into(), args: Default::default() });
    // A new token or a stopped endpoint: the change asked for before does not wait any longer.
    a.refuse_external();
    assert!(a.external.is_empty());
    let answer = asking.join().unwrap();
    assert!(answer.contains("-32000") && answer.contains("\"id\":3"), "{answer}");
    drop(endpoint);
}
