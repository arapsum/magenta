use std::path::PathBuf;

use futures_channel::oneshot;
use futures_util::FutureExt as _;
use magenta_application::{RunWorkspaceAgent, SendMessageInput, SendTarget};

use crate::components::conversation::{WorkspaceReviewAction, WorkspaceReviewStatus};

use super::*;

mod submission;

const THREAD: ConversationId = ConversationId(1);
const RESPONSE: MessageId = MessageId(2);

struct ReviewProvider;

impl AgentProvider for ReviewProvider {
    fn start(&self, _: AgentRequest) -> AgentProviderStream {
        Box::pin(futures_util::stream::iter([
            Ok(AgentProviderEvent::Started),
            Ok(AgentProviderEvent::TextDelta("Work is ready.".to_owned())),
            Ok(AgentProviderEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))),
        ]))
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        unreachable!("review lifecycle tests do not invoke tools")
    }
}

#[derive(Default)]
struct ReviewWorkspace {
    before_start: Mutex<Option<oneshot::Receiver<Result<(), WorkspaceError>>>>,
    staged_changes: bool,
    proposed_path: Option<String>,
    proposal: Option<AgentWorkspaceChange>,
    recovering: bool,
    unreadable: AtomicBool,
    fail_decision: AtomicBool,
    previews: Mutex<Vec<String>>,
    restores: AtomicUsize,
    failed_checks: usize,
    checks: AtomicUsize,
    decisions: Mutex<Vec<WorkspaceReviewAction>>,
    states: Mutex<Vec<AgentSessionState>>,
    next_apply: Mutex<Option<oneshot::Receiver<Result<(), WorkspaceError>>>>,
}

impl WorkspaceAccess for ReviewWorkspace {
    fn prepare(
        &self,
        _: PathBuf,
        _: WorkspaceOperation,
        _: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        unreachable!("review lifecycle tests do not invoke tools")
    }

    fn commit(&self, _: PathBuf, _: WorkspaceMutation) -> WorkspaceFuture<String> {
        unreachable!("review lifecycle tests do not invoke tools")
    }
}

impl WorkspaceSessionAccess for ReviewWorkspace {
    fn ensure_session_available(&self, _: PathBuf) -> WorkspaceFuture<()> {
        let pending = self.before_start.lock().take();
        if let Some(wait) = pending {
            return Box::pin(async move { wait.await.unwrap() });
        }
        Box::pin(async { Ok(()) })
    }

    fn start_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<PathBuf> {
        Box::pin(async { Ok(PathBuf::from("review.db")) })
    }

    fn restore_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<Vec<String>> {
        let failed = self.restores.fetch_add(1, Ordering::SeqCst) < self.failed_checks;
        Box::pin(async move {
            if failed {
                Err(WorkspaceError::new(std::io::Error::other(
                    "review unavailable",
                )))
            } else {
                Ok(vec!["src/main.rs".to_owned()])
            }
        })
    }

    fn preview_session_change(
        &self,
        _: PathBuf,
        _: String,
        path: String,
    ) -> WorkspaceFuture<Option<AgentWorkspaceChange>> {
        self.previews.lock().push(path.clone());
        if let Some(change) = self.proposal.clone() {
            return Box::pin(async move { Ok(Some(change)) });
        }
        Box::pin(async move {
            Ok(Some(AgentWorkspaceChange {
                call_id: String::new(),
                path,
                kind: WorkspaceChangeKind::Modify,
                content: "fn main() {}".to_owned(),
                diff: "@@ -1 +1 @@\n-fn old() {}\n+fn main() {}".to_owned(),
                state: WorkspaceChangeState::Staged,
                error: None,
            }))
        })
    }

    fn review_session_paths(&self, _: PathBuf, _: String) -> WorkspaceFuture<Option<Vec<String>>> {
        let path = self.proposed_path.clone();
        Box::pin(async move { Ok(path.map(|file| vec![file])) })
    }

    fn session_has_changes(&self, _: PathBuf, _: String) -> WorkspaceFuture<bool> {
        let check = self.checks.fetch_add(1, Ordering::SeqCst);
        let failed = check < self.failed_checks;
        let staged_changes = self.staged_changes;
        Box::pin(async move {
            if failed {
                Err(WorkspaceError::new(std::io::Error::other(
                    "review check failed",
                )))
            } else {
                Ok(staged_changes)
            }
        })
    }

    fn apply_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<Vec<String>> {
        self.decisions.lock().push(WorkspaceReviewAction::Apply);
        let file = self
            .proposed_path
            .clone()
            .unwrap_or_else(|| "src/main.rs".into());
        let result = self.next_apply.lock().take();
        Box::pin(async move {
            if let Some(result) = result {
                result.await.unwrap()?;
            }
            Ok(vec![file])
        })
    }

    fn discard_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<()> {
        self.decisions.lock().push(WorkspaceReviewAction::Discard);
        Box::pin(async { Ok(()) })
    }
}

impl AgentSessionStore for ReviewWorkspace {
    fn pending_sessions(&self, _: PathBuf) -> AgentDataFuture<Vec<AgentSession>> {
        if self.unreadable.load(Ordering::SeqCst) {
            return failure();
        }
        let recovering = self.recovering;
        Box::pin(async move {
            if !recovering {
                return Ok(Vec::new());
            }
            Ok(vec![AgentSession {
                id: "conversation-1-message-2-attempt-123-0".to_owned(),
                conversation_id: THREAD,
                agentfs_path: PathBuf::from("review.db"),
                state: AgentSessionState::Running,
                created_at: Timestamp(0),
                updated_at: Timestamp(0),
            }])
        })
    }

    fn create_session(&self, _: PathBuf, _: AgentSession) -> AgentDataFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn set_session_state(
        &self,
        _: PathBuf,
        _: String,
        state: AgentSessionState,
    ) -> AgentDataFuture<()> {
        if state == AgentSessionState::Applied && self.fail_decision.swap(false, Ordering::SeqCst) {
            return failure();
        }
        self.states.lock().push(state);
        Box::pin(async { Ok(()) })
    }

    fn session(&self, _: PathBuf, _: String) -> AgentDataFuture<Option<AgentSession>> {
        Box::pin(async { Ok(None) })
    }
}

pub(super) fn pending_proposal(
    root: PathBuf,
    proposal: Option<AgentWorkspaceChange>,
) -> magenta_application::PendingAgentGeneration {
    pending_review(
        Arc::new(TestPorts::default()),
        Arc::new(ReviewWorkspace {
            staged_changes: true,
            proposal,
            proposed_path: Some("src/search.rs".into()),
            ..Default::default()
        }),
        root,
    )
}

fn pending_review(
    ports: Arc<TestPorts>,
    workspace: Arc<ReviewWorkspace>,
    workspace_root: PathBuf,
) -> magenta_application::PendingAgentGeneration {
    let mut conversation = page(THREAD.0).conversation;
    conversation.workspace_root = Some(workspace_root.clone());
    conversation.mode = ConversationMode::Agent;
    let message = |id, role, content: &str, status| Message {
        id,
        conversation_id: THREAD,
        role,
        command_id: None,
        content: content.to_owned(),
        status,
        attachments: Vec::new(),
        generation_outcome: None,
        failure: None,
        assistant_trace: AssistantTrace::default(),
    };
    let user_message = message(
        MessageId(1),
        MessageRole::User,
        "Update the project",
        MessageStatus::Complete,
    );
    *ports.prepared_turn.lock() = Some(PreparedTurn {
        conversation: conversation.clone(),
        assistant_message: message(
            RESPONSE,
            MessageRole::Assistant,
            "",
            MessageStatus::Streaming,
        ),
        user_message: user_message.clone(),
        context: vec![user_message],
        agent_run_id: None,
        user_sequence: MessageSequence(1),
        assistant_sequence: MessageSequence(2),
        context_report: ContextBudgetReport::default(),
    });
    let agent = RunWorkspaceAgent::new(Arc::new(ReviewProvider), ports, workspace.clone(), None)
        .with_workspace_sessions(workspace.clone(), workspace);
    agent
        .execute(
            SendMessageInput {
                target: SendTarget::Existing(THREAD),
                prompt: "Update the project".to_owned(),
                command_id: None,
                attachments: Vec::new(),
                generation: conversation.generation,
            },
            workspace_root,
        )
        .now_or_never()
        .unwrap()
        .unwrap()
}

fn start_review(
    cx: &mut TestAppContext,
    workspace: Arc<ReviewWorkspace>,
) -> (TestWindow, Arc<TestPorts>) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let pending = pending_review(ports.clone(), workspace, std::env::temp_dir());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.id = Some(THREAD);
                let message_id = main.response_runs.start_agent(pending, window, cx);
                main.sync_run(message_id, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    ((window, view), ports)
}

#[gpui_kit::test]
fn final_review_recovers_after_apply_fails_and_serializes_decisions(cx: &mut TestAppContext) {
    use WorkspaceReviewAction::{Apply, Discard};

    let (sender, receiver) = oneshot::channel();
    let workspace = Arc::new(ReviewWorkspace {
        staged_changes: true,
        next_apply: Mutex::new(Some(receiver)),
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = start_review(cx, workspace.clone());
    assert_eq!(workspace.checks.load(Ordering::SeqCst), 1);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.resolve_workspace_review(RESPONSE, Apply, window, cx);
                main.resolve_workspace_review(RESPONSE, Discard, window, cx);
                assert!(!main.request_close(window, cx));
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(*workspace.decisions.lock(), [Apply]);

    sender
        .send(Err(WorkspaceError::new(std::io::Error::other(
            "conflicting edit",
        ))))
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(main.response_runs.control_tasks.is_empty());
        assert!(main.response_runs.has_workspace_review_for(Some(THREAD)));
        assert_eq!(
            main.response_runs.indicator(THREAD),
            Some(super::super::runs::RunIndicator::AwaitingApproval),
        );
        assert_eq!(main.close_requested, super::super::CloseState::Open);
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workspace-review-failed").is_some());

    let discard = visual.debug_bounds("workspace-review-discard").unwrap();
    visual.simulate_click(discard.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("workspace-review-failed").is_none());
    assert_eq!(*workspace.decisions.lock(), [Apply, Discard]);
    assert_eq!(
        *workspace.states.lock(),
        [
            AgentSessionState::AwaitingReview,
            AgentSessionState::Discarded
        ]
    );
    assert_eq!(ports.saves.lock().len(), 1);
    assert!(view.read_with(cx, |main, _| !main.response_runs.has_blocking_work()));
}

#[gpui_kit::test]
fn a_failed_review_check_remains_recoverable(cx: &mut TestAppContext) {
    use WorkspaceReviewAction::{Apply, Finish};

    let workspace = Arc::new(ReviewWorkspace {
        staged_changes: true,
        failed_checks: 2,
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = start_review(cx, workspace.clone());
    view.read_with(cx, |main, _| {
        assert_eq!(
            main.response_runs.runs[&RESPONSE].workspace_review_status,
            Some(WorkspaceReviewStatus::Failed(Finish))
        );
        assert!(main.response_runs.has_workspace_review_for(Some(THREAD)));
    });

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.resolve_workspace_review(RESPONSE, Finish, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(workspace.checks.load(Ordering::SeqCst), 3);
    assert!(view.read_with(cx, |main, _| {
        main.response_runs.has_workspace_review_for(Some(THREAD))
    }));

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.request_close(window, cx));
                main.resolve_workspace_review(RESPONSE, Apply, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        *workspace.states.lock(),
        [
            AgentSessionState::AwaitingReview,
            AgentSessionState::Applied
        ]
    );
    assert_eq!(ports.saves.lock().len(), 1);
    assert!(view.read_with(cx, |main, _| !main.response_runs.has_blocking_work()));
    assert!(window.update(cx, |_, _, _| {}).is_err());
}

#[gpui_kit::test]
fn deleting_another_thread_cannot_close_an_unresolved_review(cx: &mut TestAppContext) {
    let workspace = Arc::new(ReviewWorkspace {
        staged_changes: true,
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = start_review(cx, workspace);
    let other = ConversationId(THREAD.0 + 1);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.set_history(vec![summary(other.0, "Another thread")], cx);
                });
                main.confirm_delete_conversation(other, window, cx);
                main.confirm_pending_deletion(window, cx);
                assert!(!main.request_close(window, cx));
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(ports.deleted.lock().as_slice(), &[other]);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(main.response_runs.has_workspace_review_for(Some(THREAD)));
                main.resolve_workspace_review(RESPONSE, WorkspaceReviewAction::Discard, window, cx);
            });
        })
        .expect("review must remain accessible until the user decides");
    cx.run_until_parked();
    assert!(window.update(cx, |_, _, _| {}).is_err());
}

fn reopen(
    cx: &mut TestAppContext,
    workspace: Arc<ReviewWorkspace>,
    archived: bool,
) -> (TestWindow, Arc<TestPorts>) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let mut loaded = page(THREAD.0);
    let mut item = summary(THREAD.0, "Update the project");
    item.workspace_root = Some(PathBuf::from("/example/project"));
    item.mode = ConversationMode::Agent;
    loaded
        .conversation
        .workspace_root
        .clone_from(&item.workspace_root);
    loaded.conversation.mode = ConversationMode::Agent;
    if archived {
        ports.archived.lock().push(item);
    } else {
        ports.summaries.lock().push(item);
    }
    let assistant = StoredMessage {
        message: Message {
            id: RESPONSE,
            conversation_id: THREAD,
            role: MessageRole::Assistant,
            command_id: None,
            content: "The changes are ready for review.\n\n".repeat(16),
            status: MessageStatus::Stopped,
            attachments: Vec::new(),
            generation_outcome: None,
            failure: None,
            assistant_trace: AssistantTrace::default(),
        },
        sequence: MessageSequence(11),
        created_at: Timestamp(5000),
        generation: loaded.conversation.generation.clone(),
        omitted_context_messages: 0,
    };
    ports
        .review_targets
        .lock()
        .push((loaded.conversation.clone(), assistant.clone()));
    loaded.page.messages.push(assistant);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(loaded) }));
    let agent = RunWorkspaceAgent::new(
        Arc::new(ReviewProvider),
        ports.clone(),
        workspace.clone(),
        None,
    )
    .with_workspace_sessions(workspace.clone(), workspace);
    let (window, view) =
        setup_with_project_agent(cx, ports.clone(), size(px(1100.), px(700.)), Some(agent));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(main.response_runs.blocks_deletion(THREAD));
                assert!(!main.response_runs.has_active_for(Some(THREAD)));
                assert!(!main.response_runs.blocks_deletion(ConversationId(8)));
                main.navigate(Some(THREAD), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    ((window, view), ports)
}

#[gpui_kit::test]
fn restart_finds_the_original_page_and_retries_an_unavailable_overlay(cx: &mut TestAppContext) {
    let workspace = Arc::new(ReviewWorkspace {
        recovering: true,
        failed_checks: 1,
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = reopen(cx, workspace.clone(), false);
    assert_eq!(*ports.around_loads.lock(), [(THREAD, MessageSequence(11))]);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.can_write(cx));
                assert_eq!(
                    main.response_runs.indicator(THREAD),
                    Some(super::super::runs::RunIndicator::AwaitingApproval)
                );
                let unrelated = main.response_runs.overlay_page(page(THREAD.0));
                assert_eq!(unrelated.page.messages, Vec::<StoredMessage>::new());
                main.resolve_workspace_review(RESPONSE, WorkspaceReviewAction::Apply, window, cx);
                main.resolve_workspace_review(RESPONSE, WorkspaceReviewAction::Finish, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(workspace.restores.load(Ordering::SeqCst), 2);
    assert!(workspace.decisions.lock().is_empty());
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workspace-review-ready").is_some());
    let discard = visual.debug_bounds("workspace-review-discard").unwrap();
    visual.simulate_click(discard.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        *workspace.decisions.lock(),
        [WorkspaceReviewAction::Discard]
    );
    assert!(ports.saves.lock().is_empty());
    view.read_with(cx, |main, _| {
        assert!(!main.response_runs.blocks_deletion(THREAD));
        assert!(main.response_runs.indicator(THREAD).is_none());
    });
}

#[gpui_kit::test]
fn an_unreadable_review_store_only_blocks_affected_history_and_can_retry(cx: &mut TestAppContext) {
    let workspace = Arc::new(ReviewWorkspace {
        recovering: true,
        unreadable: AtomicBool::new(true),
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = reopen(cx, workspace.clone(), false);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.set_conversation_archived(THREAD, true, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert!(ports.archived.lock().is_empty());
    workspace.unreadable.store(false, Ordering::SeqCst);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.can_write(cx));
                assert_eq!(main.history_warning().unwrap().code, "MAG-REVIEW-HISTORY");
                assert!(!main.response_runs.has_blocking_work());
                main.load_history(window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(main.history_warning().is_none());
                assert!(main.response_runs.run_for_message(RESPONSE).is_some());
                assert!(!main.can_write(cx));
                main.load_history(window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(workspace.restores.load(Ordering::SeqCst), 1);
}

#[gpui_kit::test]
fn preview_a_recovered_edit_then_retry_only_the_decision_write(cx: &mut TestAppContext) {
    let workspace = Arc::new(ReviewWorkspace {
        recovering: true,
        fail_decision: AtomicBool::new(true),
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = reopen(cx, workspace.clone(), false);
    assert!(workspace.previews.lock().is_empty());
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let preview = visual.debug_bounds("review-file-0").unwrap();
    visual.simulate_click(preview.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(*workspace.previews.lock(), ["src/main.rs"]);
    view.read_with(cx, |main, cx| {
        assert!(main.tab.workbench_open);
        assert!(!main.sidebar.read(cx).is_collapsed());
        assert!(main.show_sidebar(px(1600.), cx));
        assert!(!main.show_sidebar(px(1280.), cx));
        assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 1);
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let apply = visual.debug_bounds("workspace-review-primary").unwrap();
    let composer = visual.debug_bounds("prompt-input-content").unwrap();
    assert!(
        (apply.bottom() < composer.top() || apply.left() > composer.right())
            && apply.size.height >= px(26.)
            && apply.left() >= px(0.),
        "decision {apply:?} composer {composer:?}"
    );
    visual.simulate_click(apply.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(*workspace.decisions.lock(), [WorkspaceReviewAction::Apply]);
    assert!(visual.debug_bounds("workspace-review-failed").is_some());
    assert!(visual.debug_bounds("workspace-review-discard").is_none());
    let retry = visual.debug_bounds("workspace-review-primary").unwrap();
    visual.simulate_click(retry.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("workspace-review-failed").is_none());
    assert_eq!(*workspace.decisions.lock(), [WorkspaceReviewAction::Apply]);
    assert_eq!(
        *workspace.states.lock(),
        [
            AgentSessionState::AwaitingReview,
            AgentSessionState::Applied
        ]
    );
    assert!(ports.saves.lock().is_empty());
    view.read_with(cx, |main, cx| {
        assert!(!main.response_runs.blocks_deletion(THREAD));
        assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 0);
    });
}

#[gpui_kit::test]
fn recovered_reviews_stay_reachable_with_the_archive_filter_off(cx: &mut TestAppContext) {
    let workspace = Arc::new(ReviewWorkspace {
        recovering: true,
        ..ReviewWorkspace::default()
    });
    let ((window, view), ports) = reopen(cx, workspace.clone(), true);
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("sidebar-conversation-1").is_some());
    let discard = visual.debug_bounds("workspace-review-discard").unwrap();
    visual.simulate_click(discard.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        *workspace.decisions.lock(),
        [WorkspaceReviewAction::Discard]
    );
    assert_eq!(ports.archived.lock()[0].id, THREAD);
    assert!(ports.summaries.lock().is_empty());
    assert!(visual.debug_bounds("sidebar-conversation-1").is_none());
    assert!(!view.read_with(cx, |main, app| {
        main.tab.composer.read(app).submission_is_ready()
    }));
}
