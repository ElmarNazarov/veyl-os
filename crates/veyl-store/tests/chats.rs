use veyl_proto::{AgentMode, ErrorCode, Role};
use veyl_store::Store;

#[test]
fn migrates_from_empty_and_reopens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/state.db");
    let chat = {
        let store = Store::open(&path).unwrap();
        store
            .create_chat(None, "first", "claude", None, AgentMode::Ask)
            .unwrap()
    };
    let store = Store::open(&path).unwrap();
    assert_eq!(store.list_chats().unwrap(), vec![chat]);
}

#[test]
fn refuses_a_database_from_a_newer_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    let error = Store::open(&path).err().unwrap();
    assert_eq!(error.code, ErrorCode::Unsupported);
}

#[test]
fn creates_renames_and_sets_the_session_of_a_chat() {
    let store = Store::open_in_memory().unwrap();
    let project = store
        .create_project("Site", "/home/u/Projects/site")
        .unwrap();
    let chat = store
        .create_chat(Some(&project.id), "a", "claude", None, AgentMode::Ask)
        .unwrap();
    assert_eq!(chat.project_id.as_deref(), Some(project.id.as_str()));
    assert_eq!(store.rename_chat(&chat.id, "b").unwrap().title, "b");
    let strict = store.set_chat_mode(&chat.id, AgentMode::Strict).unwrap();
    assert_eq!(strict.mode, AgentMode::Strict);
    let updated = store.set_chat_agent_session(&chat.id, Some("s1")).unwrap();
    assert_eq!(updated.agent_session.as_deref(), Some("s1"));
    assert_eq!(store.list_chats().unwrap(), vec![updated]);

    let missing = store
        .create_chat(Some("nope"), "x", "claude", None, AgentMode::Ask)
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    let missing = store.rename_chat("nope", "x").unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    let missing = store.set_chat_agent_session("nope", Some("x")).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}

#[test]
fn creates_lists_and_archives_projects() {
    let store = Store::open_in_memory().unwrap();
    let project = store.create_project("Site", "/p/site").unwrap();
    assert!(!project.archived);
    let twice = store.create_project("Other", "/p/site").unwrap_err();
    assert_eq!(twice.code, ErrorCode::Conflict);
    assert!(store.archive_project(&project.id).unwrap().archived);
    assert!(store.list_projects().unwrap()[0].archived);
    let missing = store.archive_project("nope").unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}

#[test]
fn pages_through_ten_thousand_messages() {
    let store = Store::open_in_memory().unwrap();
    let chat = store
        .create_chat(None, "long", "claude", None, AgentMode::Ask)
        .unwrap();
    let other = store
        .create_chat(None, "other", "claude", None, AgentMode::Ask)
        .unwrap();
    store
        .add_message(&other.id, None, Role::User, "elsewhere")
        .unwrap();
    for n in 1..=10_000 {
        store
            .add_message(&chat.id, None, Role::User, &n.to_string())
            .unwrap();
    }

    let mut before = None;
    let mut seen = Vec::new();
    loop {
        let page = store.history(&chat.id, before, 512).unwrap();
        let Some(first) = page.first() else { break };
        before = Some(first.seq);
        assert!(page.len() <= 512);
        seen.splice(0..0, page.into_iter().map(|m| m.text));
    }
    let expected: Vec<String> = (1..=10_000).map(|n| n.to_string()).collect();
    assert_eq!(seen, expected);
    assert!(store.history(&chat.id, None, 0).unwrap().is_empty());
    let missing = store.history("nope", None, 10).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}
