use serde_json::json;
use veyl_proto::{Action, ActionOutcome, AgentMode, AppArgs, ErrorCode, JournalState, UndoData};
use veyl_store::Store;

fn action() -> Action {
    Action::AppInstall(AppArgs {
        app_id: "org.example.A".into(),
    })
}

fn outcome(undo: Option<UndoData>) -> ActionOutcome {
    ActionOutcome {
        data: json!({}),
        undo,
        restart_required: false,
    }
}

fn undo() -> UndoData {
    UndoData::RemoveApp {
        app_id: "org.example.A".into(),
    }
}

#[test]
fn records_success_and_undo() {
    let store = Store::open_in_memory().unwrap();
    let entry = store.journal_begin(None, &action()).unwrap();
    assert_eq!(entry.state, JournalState::Running);
    assert_eq!(entry.action, action());
    let early = store.journal_mark_undone(&entry.id).unwrap_err();
    assert_eq!(early.code, ErrorCode::Conflict);

    let done = store
        .journal_finish(&entry.id, outcome(Some(undo())))
        .unwrap();
    assert_eq!(done.state, JournalState::Succeeded);
    assert_eq!(done.undo, Some(undo()));
    let twice = store.journal_finish(&entry.id, outcome(None)).unwrap_err();
    assert_eq!(twice.code, ErrorCode::Conflict);

    let undone = store.journal_mark_undone(&entry.id).unwrap();
    assert_eq!(undone.state, JournalState::Undone);
    let again = store.journal_mark_undone(&entry.id).unwrap_err();
    assert_eq!(again.code, ErrorCode::Conflict);
}

#[test]
fn records_failure() {
    let store = Store::open_in_memory().unwrap();
    let entry = store.journal_begin(None, &action()).unwrap();
    let failed = store.journal_fail(&entry.id, "no network").unwrap();
    assert_eq!(failed.state, JournalState::Failed);
    assert_eq!(failed.error.as_deref(), Some("no network"));
    let error = store.journal_mark_undone(&entry.id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
}

#[test]
fn an_entry_without_undo_data_cannot_be_undone() {
    let store = Store::open_in_memory().unwrap();
    let entry = store.journal_begin(None, &action()).unwrap();
    store.journal_finish(&entry.id, outcome(None)).unwrap();
    let error = store.journal_mark_undone(&entry.id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
}

#[test]
fn lists_newest_first_up_to_the_limit() {
    let store = Store::open_in_memory().unwrap();
    let chat = store
        .create_chat(None, "c", "claude", None, AgentMode::Ask)
        .unwrap();
    let (run, _) = store.start_run(&chat.id, "a", "k").unwrap();
    let first = store.journal_begin(Some(&run.id), &action()).unwrap();
    assert_eq!(first.run_id, Some(run.id));
    let second = store.journal_begin(None, &action()).unwrap();
    assert_eq!(store.journal(10).unwrap(), vec![second.clone(), first]);
    assert_eq!(store.journal(1).unwrap(), vec![second]);
}

#[test]
fn unknown_ids_are_not_found() {
    let store = Store::open_in_memory().unwrap();
    let error = store.journal_begin(Some("nope"), &action()).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
    let error = store.journal_finish("nope", outcome(None)).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}
