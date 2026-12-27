use std::{collections::HashMap, path::PathBuf};

use gpui_kit::{Modifiers, VisualTestContext};
use magenta_application::RunWorkspaceAgent;

use super::super::runs::ReviewState;
use super::*;

mod owner_question;

#[cfg(target_os = "macos")]
const OPEN_INBOX: &str = "cmd-shift-i";
#[cfg(not(target_os = "macos"))]
const OPEN_INBOX: &str = "ctrl-shift-i";

struct NoProvider;

impl AgentProvider for NoProvider {
    fn start(&self, _: AgentRequest) -> AgentProviderStream {
        unreachable!("the review inbox does not start agent runs")
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        unreachable!("a recovered workspace review cannot replay an approval")
    }
}

type SessionIdentity = (PathBuf, String);

#[derive(Default)]
struct SavedReviews {
    sessions: Mutex<HashMap<PathBuf, AgentSession>>,
    restore_calls: Mutex<Vec<SessionIdentity>>,
    apply_calls: Mutex<Vec<SessionIdentity>>,
    write_calls: Mutex<Vec<(SessionIdentity, AgentSessionState)>>,
    fail_next_decision_write: AtomicBool,
}

impl WorkspaceAccess for SavedReviews {
    fn prepare(
        &self,
        _: PathBuf,
        _: WorkspaceOperation,
        _: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        unreachable!("recovery does not prepare tool invocations")
    }

    fn commit(&self, _: PathBuf, _: WorkspaceMutation) -> WorkspaceFuture<String> {
        unreachable!("recovery routes decisions through the saved session")
    }
}

impl WorkspaceSessionAccess for SavedReviews {
    fn ensure_session_available(&self, _: PathBuf) -> WorkspaceFuture<()> {
        unreachable!("opening the inbox never starts a session")
    }

    fn start_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<PathBuf> {
        unreachable!("opening the inbox never starts a session")
    }

    fn restore_session(&self, root: PathBuf, session: String) -> WorkspaceFuture<Vec<String>> {
        assert_eq!(self.sessions.lock()[&root].id, session);
        self.restore_calls.lock().push((root, session));
        Box::pin(async { Ok(vec!["review.txt".into()]) })
    }

    fn session_has_changes(&self, _: PathBuf, _: String) -> WorkspaceFuture<bool> {
        Box::pin(async { Ok(true) })
    }

    fn apply_session(&self, root: PathBuf, session: String) -> WorkspaceFuture<Vec<String>> {
        assert_eq!(self.sessions.lock()[&root].id, session);
        self.apply_calls.lock().push((root, session));
        Box::pin(async { Ok(vec!["review.txt".into()]) })
    }

    fn discard_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<()> {
        unreachable!("this scenario does not discard edits")
    }
}

impl AgentSessionStore for SavedReviews {
    fn pending_sessions(&self, root: PathBuf) -> AgentDataFuture<Vec<AgentSession>> {
        let pending = self.sessions.lock().get(&root).cloned().filter(|session| {
            matches!(
                session.state,
                AgentSessionState::Running | AgentSessionState::AwaitingReview
            )
        });
        Box::pin(async move { Ok(pending.into_iter().collect()) })
    }

    fn create_session(&self, _: PathBuf, _: AgentSession) -> AgentDataFuture<()> {
        unreachable!("the inbox does not create persisted sessions")
    }

    fn set_session_state(
        &self,
        root: PathBuf,
        id: String,
        state: AgentSessionState,
    ) -> AgentDataFuture<()> {
        self.write_calls
            .lock()
            .push(((root.clone(), id.clone()), state));
        if state == AgentSessionState::Applied
            && self.fail_next_decision_write.swap(false, Ordering::SeqCst)
        {
            return failure();
        }
        let mut sessions = self.sessions.lock();
        let session = sessions.get_mut(&root).unwrap();
        assert_eq!(session.id, id);
        session.state = state;
        drop(sessions);
        Box::pin(async { Ok(()) })
    }

    fn session(&self, root: PathBuf, id: String) -> AgentDataFuture<Option<AgentSession>> {
        let session = self
            .sessions
            .lock()
            .get(&root)
            .filter(|session| session.id == id)
            .cloned();
        Box::pin(async move { Ok(session) })
    }
}

fn response(thread: u64, id: u64) -> Message {
    Message {
        id: MessageId(id),
        conversation_id: ConversationId(thread),
        role: MessageRole::Assistant,
        command_id: None,
        content: "Changes ready for review.".into(),
        status: MessageStatus::Stopped,
        attachments: Vec::new(),
        generation_outcome: None,
        failure: None,
        assistant_trace: AssistantTrace::default(),
    }
}

fn persist_review(
    ports: &TestPorts,
    workspace: &SavedReviews,
    thread: u64,
    message: u64,
    sequence: i64,
    root: &str,
    archived: bool,
) -> (ConversationPage, SessionIdentity) {
    let root = PathBuf::from(root);
    let mut loaded = page(thread);
    let mut history = summary(thread, &format!("Project {thread}"));
    history.mode = ConversationMode::Agent;
    history.workspace_root = Some(root.clone());
    loaded.conversation.mode = history.mode.clone();
    loaded
        .conversation
        .workspace_root
        .clone_from(&history.workspace_root);
    loaded.conversation.title.clone_from(&history.title);
    if archived {
        ports.archived.lock().push(history);
    } else {
        ports.summaries.lock().push(history);
    }
    let assistant = StoredMessage {
        message: response(thread, message),
        sequence: MessageSequence(sequence),
        created_at: Timestamp(sequence * 100),
        generation: loaded.conversation.generation.clone(),
        omitted_context_messages: 0,
    };
    ports
        .review_targets
        .lock()
        .push((loaded.conversation.clone(), assistant.clone()));
    loaded.page.has_newer = true;
    loaded.page.newer_cursor = Some(assistant.sequence);
    loaded.page.messages.push(assistant);
    let id = format!("conversation-{thread}-message-{message}-attempt-123-0");
    workspace.sessions.lock().insert(
        root.clone(),
        AgentSession {
            id: id.clone(),
            conversation_id: ConversationId(thread),
            agentfs_path: PathBuf::from("saved-review.db"),
            state: AgentSessionState::Running,
            created_at: Timestamp(0),
            updated_at: Timestamp(0),
        },
    );
    (loaded, (root, id))
}

fn click(visual: &mut VisualTestContext, id: &'static str) {
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

fn assert_only_second_applied(
    workspace: &SavedReviews,
    first_session: &SessionIdentity,
    second_session: &SessionIdentity,
) {
    assert_eq!(
        workspace.apply_calls.lock().as_slice(),
        std::slice::from_ref(second_session)
    );
    assert_eq!(
        workspace
            .write_calls
            .lock()
            .iter()
            .filter(|(identity, state)| {
                identity == second_session && *state == AgentSessionState::Applied
            })
            .count(),
        2
    );
    assert_eq!(
        workspace.sessions.lock()[&second_session.0].state,
        AgentSessionState::Applied
    );
    assert_eq!(
        workspace.sessions.lock()[&first_session.0].state,
        AgentSessionState::AwaitingReview
    );
}

#[gpui_kit::test]
fn attention_shortcut_cycles_through_recovered_decisions_in_closed_tabs(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let workspace = Arc::new(SavedReviews::default());
    let (first, _) = persist_review(&ports, &workspace, 1, 13, 86, "/project/frontend", false);
    let (second, _) = persist_review(&ports, &workspace, 2, 22, 8, "/project/service", false);
    for loaded in [first.clone(), second, first] {
        ports.loads.lock().push_back(Box::pin(async { Ok(loaded) }));
    }
    let agent =
        RunWorkspaceAgent::new(Arc::new(NoProvider), ports.clone(), workspace.clone(), None)
            .with_workspace_sessions(workspace.clone(), workspace.clone());
    let (window, view) =
        setup_with_project_agent(cx, ports.clone(), size(px(1120.), px(760.)), Some(agent));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    for id in [1, 2, 1] {
        visual.simulate_keystrokes("f8");
        visual.run_until_parked();
        assert_eq!(
            view.read_with(cx, |main, _| main.tab.id),
            Some(ConversationId(id))
        );
        assert!(visual.debug_bounds("workspace-review-ready").is_some());
    }
    assert_eq!(
        *ports.around_loads.lock(),
        [
            (ConversationId(1), MessageSequence(86)),
            (ConversationId(2), MessageSequence(8)),
            (ConversationId(1), MessageSequence(86))
        ]
    );
    assert!(workspace.apply_calls.lock().is_empty());
}

#[gpui_kit::test]
fn recovered_inbox_reply_uses_its_saved_model(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let workspace = Arc::new(SavedReviews::default());
    persist_review(&ports, &workspace, 1, 13, 86, "/project/frontend", false);
    {
        let mut targets = ports.review_targets.lock();
        let (conversation, assistant) = &mut targets[0];
        conversation.generation.model = magenta_core::ModelId::new("current-model");
        assistant.generation.model = magenta_core::ModelId::new("original-model");
        assistant.generation.provider = magenta_core::ProviderId::new("original-provider");
        drop(targets);
    }
    let agent =
        RunWorkspaceAgent::new(Arc::new(NoProvider), ports.clone(), workspace.clone(), None)
            .with_workspace_sessions(workspace.clone(), workspace.clone());
    let (window, _view) =
        setup_with_project_agent(cx, ports, size(px(1280.), px(760.)), Some(agent));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(OPEN_INBOX);
    visual.run_until_parked();
    assert!(visual.debug_bounds("reply-model-original-model").is_some());
    assert!(visual.debug_bounds("reply-model-current-model").is_none());
    assert!(workspace.apply_calls.lock().is_empty());
}

#[gpui_kit::test]
fn inbox_recovers_two_projects_and_retries_only_the_failed_decision_write(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let workspace = Arc::new(SavedReviews::default());
    workspace
        .fail_next_decision_write
        .store(true, Ordering::SeqCst);
    let (first, first_session) =
        persist_review(&ports, &workspace, 1, 13, 86, "/project/frontend", false);
    let (second, second_session) =
        persist_review(&ports, &workspace, 2, 22, 8, "/project/service", true);
    for loaded in [second.clone(), second, first] {
        ports.loads.lock().push_back(Box::pin(async { Ok(loaded) }));
    }
    let agent =
        RunWorkspaceAgent::new(Arc::new(NoProvider), ports.clone(), workspace.clone(), None)
            .with_workspace_sessions(workspace.clone(), workspace.clone());
    let (window, view) =
        setup_with_project_agent(cx, ports.clone(), size(px(1120.), px(760.)), Some(agent));
    cx.run_until_parked();
    assert_eq!(
        *workspace.restore_calls.lock(),
        [first_session.clone(), second_session.clone()]
    );
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
    assert!(view.read_with(cx, |main, _| main.tab.id.is_none()));

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "sidebar-review-inbox");
    assert!(visual.debug_bounds("review-inbox-message-13").is_some());
    click(&mut visual, "review-inbox-message-22");
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, Some(ConversationId(2)));
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some(second_session.0.clone())
        );
        assert_eq!(
            main.tab.conversation.read(app).snapshot().unwrap().messages[0].id,
            MessageId(22)
        );
        assert!(main.review_inbox.is_none());
    });
    click(&mut visual, "workspace-review-primary");
    assert!(visual.debug_bounds("workspace-review-failed").is_some());
    assert!(visual.debug_bounds("workspace-review-discard").is_none());

    visual.simulate_keystrokes(OPEN_INBOX);
    assert!(
        view.read_with(cx, |main, _| main.response_runs.inbox_items().iter().any(
            |item| {
                item.target.message == MessageId(22) && item.state == ReviewState::DecisionUnsaved
            }
        ))
    );
    visual.simulate_keystrokes("shift-tab tab enter");
    visual.simulate_event(gpui_kit::KeyUpEvent {
        keystroke: gpui_kit::Keystroke::parse("enter").unwrap(),
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("review-inbox").is_none());
    click(&mut visual, "workspace-review-primary");
    assert_only_second_applied(&workspace, &first_session, &second_session);
    visual.simulate_keystrokes(OPEN_INBOX);
    assert!(visual.debug_bounds("review-inbox-message-22").is_none());
    click(&mut visual, "review-inbox-message-13");
    assert_eq!(
        *ports.around_loads.lock(),
        [
            (ConversationId(2), MessageSequence(8)),
            (ConversationId(2), MessageSequence(8)),
            (ConversationId(1), MessageSequence(86)),
        ]
    );
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, Some(ConversationId(1)));
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some(first_session.0.clone())
        );
        assert_eq!(
            main.tab.conversation.read(app).snapshot().unwrap().messages[0].id,
            MessageId(13)
        );
    });
    assert!(visual.debug_bounds("workspace-review-ready").is_some());
    assert!(ports.saves.lock().is_empty());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn inbox_lists_running_permission_and_unsaved_states_without_deciding(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(540.), px(600.)));
    cx.run_until_parked();
    window
        .update(cx, |_, _, cx| {
            view.update(cx, |main, cx| {
                for id in [41, 42, 43] {
                    main.response_runs
                        .insert_terminal(response(id, id), page(id).conversation);
                }
                let runs = &mut main.response_runs.runs;
                runs.get_mut(&MessageId(41)).unwrap().streaming = true;
                let blocked = runs.get_mut(&MessageId(42)).unwrap();
                blocked.streaming = true;
                blocked.pending_approval = Some((
                    MessageId(42),
                    AgentApprovalRequest {
                        request_id: "new-request".into(),
                        tool_call_id: "new-tool".into(),
                        tool_name: "write_file".into(),
                        reason: "Review a staged edit".into(),
                        subject: AgentApprovalSubject::Workspace {
                            path: "notes.txt".into(),
                            diff: None,
                            protected_read: false,
                        },
                        can_approve_for_run: false,
                    },
                ));
                main.decide_agent_approval(
                    MessageId(42),
                    "old-request",
                    AgentApprovalDecision::Approve,
                    cx,
                );
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(OPEN_INBOX);
    assert!(visual.debug_bounds("review-inbox").is_some());
    assert!(visual.debug_bounds("review-inbox-message-42").is_some());
    let attention = visual.debug_bounds("review-section-true-2").unwrap();
    let ongoing = visual.debug_bounds("review-section-false-1").unwrap();
    let unsaved = visual.debug_bounds("review-inbox-message-43").unwrap();
    assert!(attention.bottom() <= unsaved.top() && unsaved.bottom() <= ongoing.top());
    let expected = [
        (MessageId(42), ReviewState::Approval),
        (MessageId(43), ReviewState::ResponseUnsaved),
        (MessageId(41), ReviewState::Running),
    ];
    view.read_with(cx, |main, _| {
        let actual = main
            .response_runs
            .inbox_items()
            .into_iter()
            .map(|item| (item.target.message, item.state))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    });
    visual.simulate_keystrokes("escape");
    assert!(visual.debug_bounds("review-inbox").is_none());
}
