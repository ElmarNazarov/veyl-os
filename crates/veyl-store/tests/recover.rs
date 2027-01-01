use veyl_proto::{
    Action, AgentMode, ApprovalState, Decision, ErrorCode, JournalState, NoArgs, RunState,
};
use veyl_store::Store;

#[test]
fn a_restart_interrupts_runs_and_expires_approvals() {
    use RunState::*;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let paths: [&[RunState]; 6] = [
        &[],
        &[Starting],
        &[Starting, Running],
        &[Starting, Running, WaitingApproval],
        &[Starting, Cancelling],
        &[Starting, Running, Completed],
    ];
    let action = Action::SystemUpdate(NoArgs {});
    let (unfinished, completed, approval, entry) = {
        let store = Store::open(&path).unwrap();
        let mut ids = Vec::new();
        for (n, steps) in paths.iter().enumerate() {
            let chat = store
                .create_chat(None, "c", "claude", None, AgentMode::Ask)
                .unwrap();
            let (run, _) = store.start_run(&chat.id, "a", &n.to_string()).unwrap();
            for state in *steps {
                store.set_run_state(&run.id, *state, None).unwrap();
            }
            ids.push(run.id);
        }
        let completed = ids.pop().unwrap();
        let approval = store.create_approval(&ids[3], &action, 900).unwrap();
        let entry = store.journal_begin(Some(&ids[2]), &action).unwrap();
        (ids, completed, approval, entry)
    };

    let store = Store::open(&path).unwrap();
    let now = approval.created_at + 1;
    let report = store.recover(now).unwrap();

    let ids: Vec<&str> = report.runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, unfinished);
    for run in &report.runs {
        assert_eq!(run.state, Interrupted);
        assert_eq!(run.ended_at, Some(now));
    }
    let error = store.set_run_state(&completed, Failed, None).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);

    assert_eq!(report.approvals.len(), 1);
    assert_eq!(report.approvals[0].id, approval.id);
    assert_eq!(report.approvals[0].state, ApprovalState::Expired);
    assert!(store.pending_approvals(now).unwrap().is_empty());
    let error = store
        .decide_approval(&approval.id, &approval.args_hash, Decision::Allow, now)
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Denied);

    assert_eq!(report.journal.len(), 1);
    assert_eq!(report.journal[0].id, entry.id);
    assert_eq!(report.journal[0].state, JournalState::Failed);
    assert!(report.journal[0].error.is_some());

    let again = store.recover(now).unwrap();
    assert_eq!(again, Default::default());
}
