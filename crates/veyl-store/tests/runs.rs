use veyl_proto::{AgentMode, Chat, ErrorCode, Role, RunState};
use veyl_store::Store;

fn setup() -> (Store, Chat) {
    let store = Store::open_in_memory().unwrap();
    let chat = store
        .create_chat(None, "c", "claude", None, AgentMode::Ask)
        .unwrap();
    (store, chat)
}

#[test]
fn the_same_idempotency_key_returns_the_first_run() {
    let (store, chat) = setup();
    let (first, created) = store.start_run(&chat.id, "hi", "k1").unwrap();
    assert!(created);
    assert_eq!(first.state, RunState::Queued);
    let (again, created) = store.start_run(&chat.id, "hi", "k1").unwrap();
    assert!(!created);
    assert_eq!(again, first);

    store
        .set_run_state(&first.id, RunState::Cancelled, None)
        .unwrap();
    let (finished, created) = store.start_run(&chat.id, "hi", "k1").unwrap();
    assert!(!created);
    assert_eq!(finished.id, first.id);
}

#[test]
fn one_chat_has_one_unfinished_run_and_chats_are_independent() {
    let (store, chat) = setup();
    let other = store
        .create_chat(None, "d", "claude", None, AgentMode::Ask)
        .unwrap();
    let (first, _) = store.start_run(&chat.id, "a", "k1").unwrap();
    let busy = store.start_run(&chat.id, "b", "k2").unwrap_err();
    assert_eq!(busy.code, ErrorCode::Busy);
    assert!(store.start_run(&other.id, "b", "k1").unwrap().1);

    store
        .set_run_state(&first.id, RunState::Failed, Some("boom"))
        .unwrap();
    assert!(store.start_run(&chat.id, "b", "k2").unwrap().1);
}

#[test]
fn start_run_checks_its_arguments() {
    let (store, chat) = setup();
    let missing = store.start_run("nope", "a", "k").unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    let empty = store.start_run(&chat.id, "a", "").unwrap_err();
    assert_eq!(empty.code, ErrorCode::InvalidArgument);
}

#[test]
fn follows_legal_transitions_and_refuses_the_rest() {
    let (store, chat) = setup();
    let (run, _) = store.start_run(&chat.id, "a", "k").unwrap();
    for state in [
        RunState::Starting,
        RunState::Running,
        RunState::WaitingApproval,
        RunState::Running,
    ] {
        let next = store.set_run_state(&run.id, state, None).unwrap();
        assert_eq!(next.state, state);
        assert_eq!(next.ended_at, None);
    }
    let done = store
        .set_run_state(&run.id, RunState::Completed, None)
        .unwrap();
    assert!(done.ended_at.is_some());

    for state in [RunState::Running, RunState::Failed, RunState::Completed] {
        let error = store.set_run_state(&run.id, state, None).unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
    }
    let missing = store
        .set_run_state("nope", RunState::Running, None)
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}

#[test]
fn a_message_may_only_name_a_run_of_its_chat() {
    let (store, chat) = setup();
    let other = store
        .create_chat(None, "d", "claude", None, AgentMode::Ask)
        .unwrap();
    let (run, _) = store.start_run(&chat.id, "a", "k").unwrap();
    let message = store
        .add_message(&chat.id, Some(&run.id), Role::Assistant, "ok")
        .unwrap();
    assert_eq!(message.run_id, Some(run.id.clone()));
    for (chat_id, run_id) in [(&other.id, run.id.as_str()), (&chat.id, "nope")] {
        let error = store
            .add_message(chat_id, Some(run_id), Role::User, "x")
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound);
    }
}
