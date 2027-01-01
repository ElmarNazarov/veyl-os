use veyl_proto::{
    Action, AgentMode, AppArgs, Approval, ApprovalState, Decision, ErrorCode, Run, RunState,
};
use veyl_store::Store;

fn action(app_id: &str) -> Action {
    Action::AppRemove(AppArgs {
        app_id: app_id.into(),
    })
}

fn setup() -> (Store, Run, Approval) {
    let store = Store::open_in_memory().unwrap();
    let chat = store
        .create_chat(None, "c", "claude", None, AgentMode::Ask)
        .unwrap();
    let (run, _) = store.start_run(&chat.id, "a", "k").unwrap();
    let approval = store
        .create_approval(&run.id, &action("org.example.A"), 900)
        .unwrap();
    (store, run, approval)
}

#[test]
fn an_approval_binds_the_run_and_the_exact_arguments() {
    let (store, run, approval) = setup();
    assert_eq!(approval.run_id, run.id);
    assert_eq!(approval.chat_id, run.chat_id);
    assert_eq!(approval.args_hash, action("org.example.A").hash());
    assert_eq!(approval.expires_at, approval.created_at + 900);
    let pending = store.pending_approvals(approval.created_at).unwrap();
    assert_eq!(pending, vec![approval.clone()]);

    let wrong = store
        .decide_approval(
            &approval.id,
            &action("org.example.B").hash(),
            Decision::Allow,
            approval.created_at,
        )
        .unwrap_err();
    assert_eq!(wrong.code, ErrorCode::Conflict);

    let allowed = store
        .decide_approval(
            &approval.id,
            &approval.args_hash,
            Decision::Allow,
            approval.expires_at - 1,
        )
        .unwrap();
    assert_eq!(allowed.state, ApprovalState::Allowed);
    assert!(
        store
            .pending_approvals(approval.created_at)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_second_decision_is_refused() {
    let (store, _, approval) = setup();
    let now = approval.created_at;
    let denied = store
        .decide_approval(&approval.id, &approval.args_hash, Decision::Deny, now)
        .unwrap();
    assert_eq!(denied.state, ApprovalState::Denied);
    let again = store
        .decide_approval(&approval.id, &approval.args_hash, Decision::Allow, now)
        .unwrap_err();
    assert_eq!(again.code, ErrorCode::Conflict);
}

#[test]
fn an_expired_approval_is_refused_and_stays_expired() {
    let (store, _, approval) = setup();
    assert!(
        store
            .pending_approvals(approval.expires_at)
            .unwrap()
            .is_empty()
    );
    for now in [approval.expires_at, approval.created_at] {
        let error = store
            .decide_approval(&approval.id, &approval.args_hash, Decision::Allow, now)
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Denied);
    }
}

#[test]
fn a_finished_run_expires_its_approvals() {
    let (store, run, approval) = setup();
    store
        .set_run_state(&run.id, RunState::Cancelled, None)
        .unwrap();
    assert!(
        store
            .pending_approvals(approval.created_at)
            .unwrap()
            .is_empty()
    );
    let error = store
        .decide_approval(
            &approval.id,
            &approval.args_hash,
            Decision::Allow,
            approval.created_at,
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Denied);
    let late = store
        .create_approval(&run.id, &action("x"), 900)
        .unwrap_err();
    assert_eq!(late.code, ErrorCode::Conflict);
}

#[test]
fn a_cancelling_run_takes_no_decision() {
    let (store, run, approval) = setup();
    store
        .set_run_state(&run.id, RunState::Starting, None)
        .unwrap();
    store
        .set_run_state(&run.id, RunState::Cancelling, None)
        .unwrap();
    assert!(
        store
            .pending_approvals(approval.created_at)
            .unwrap()
            .is_empty()
    );
    let error = store
        .decide_approval(
            &approval.id,
            &approval.args_hash,
            Decision::Allow,
            approval.created_at,
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Denied);
}

#[test]
fn unknown_ids_are_not_found() {
    let (store, _, _) = setup();
    let error = store
        .decide_approval("nope", "h", Decision::Allow, 0)
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
    let error = store
        .create_approval("nope", &action("x"), 900)
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}
