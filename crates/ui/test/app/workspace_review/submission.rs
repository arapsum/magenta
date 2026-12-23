use super::*;
use crate::app::tests::reuse_prompt::{click, stored_message};

const DRAFT: &str = "Create a Hono CRUD backend\nin this directory";

#[gpui_kit::test]
fn delayed_project_send_acknowledges_enter_preserves_the_draft_and_recovers(
    cx: &mut TestAppContext,
) {
    let empty = tempfile::tempdir().unwrap();
    let root = empty.path().canonicalize().unwrap();
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    let workspace = Arc::new(ReviewWorkspace::default());
    let agent = RunWorkspaceAgent::new(
        Arc::new(ReviewProvider),
        ports.clone(),
        workspace.clone(),
        None,
    )
    .with_workspace_sessions(workspace.clone(), workspace.clone());
    let (window, view) =
        setup_with_project_agent(cx, ports.clone(), size(px(390.), px(600.)), Some(agent));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.set_project(Some(main.project_for_history(root.clone(), cx)), window, cx);
            main.tab
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx));
        });
    });
    let (release, wait) = oneshot::channel();
    *workspace.before_start.lock() = Some(wait);
    let (first, second) = DRAFT.split_once('\n').unwrap();
    visual.simulate_input(first);
    visual.simulate_keystrokes("shift-enter");
    visual.simulate_input(second);
    view.read_with(cx, |main, app| {
        assert_eq!(main.operation, Operation::Idle);
        assert_eq!(main.tab.composer.read(app).prompt_text(app), DRAFT);
    });
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let status = visual.debug_bounds("prompt-preparing").unwrap();
    let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
    assert!(status.left() >= surface.left() && status.right() <= surface.right());
    assert!(visual.debug_bounds("prompt-submit").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        let composer = main.tab.composer.read(cx);
        assert_eq!(main.operation, Operation::Preparing);
        assert_eq!(composer.prompt_text(cx), DRAFT);
        assert!(composer.request(cx).is_none());
        assert!(!composer.can_change_project());
    });
    release
        .send(Err(WorkspaceError::new(std::io::Error::other("busy"))))
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-preparing").is_none());
    view.read_with(cx, |main, cx| {
        let composer = main.tab.composer.read(cx);
        assert!(composer.inline_error().is_some());
        assert_eq!(composer.request(cx).unwrap().prompt.as_ref(), DRAFT);
    });

    *ports.prepared_turn.lock() = Some(prepared_project_turn(root));
    let (release, wait) = oneshot::channel();
    *workspace.before_start.lock() = Some(wait);
    click(&mut visual, "prompt-submit");
    assert!(visual.debug_bounds("prompt-preparing").is_some());
    release.send(Ok(())).unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-preparing").is_none());
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(THREAD));
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "");
    });
    assert_eq!(ports.saves.lock().len(), 1);
}

fn prepared_project_turn(root: PathBuf) -> PreparedTurn {
    let mut thread = page(THREAD.0);
    thread.conversation.workspace_root = Some(root);
    thread.conversation.mode = ConversationMode::Agent;
    let user = stored_message(&thread, 1, MessageRole::User, DRAFT);
    let mut assistant = stored_message(&thread, 2, MessageRole::Assistant, "");
    assistant.message.status = MessageStatus::Streaming;
    PreparedTurn {
        conversation: thread.conversation,
        user_message: user.message.clone(),
        assistant_message: assistant.message,
        context: vec![user.message],
        agent_run_id: None,
        user_sequence: user.sequence,
        assistant_sequence: assistant.sequence,
        context_report: ContextBudgetReport::default(),
    }
}
