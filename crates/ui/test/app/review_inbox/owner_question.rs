use super::*;
use crate::app::runs::RunIndicator;

const THREAD: ConversationId = ConversationId(1);
const RESPONSE: MessageId = MessageId(2);
const QUESTION: &str = "Should imported projects keep their existing display names?";
const REPLY: &str = "Keep the existing display names.";

#[derive(Default)]
struct QuestionProvider(Mutex<Vec<AgentResumeRequest>>);

impl AgentProvider for QuestionProvider {
    fn start(&self, request: AgentRequest) -> AgentProviderStream {
        assert!(
            request
                .tools
                .iter()
                .any(|tool| tool.name == "ask_owner" && !tool.mutating)
        );
        Box::pin(futures_util::stream::iter([
            Ok(AgentProviderEvent::Started),
            Ok(AgentProviderEvent::ToolCall {
                call: AgentToolCall {
                    id: "name-choice".into(),
                    name: "ask_owner".into(),
                    arguments: serde_json::json!({"question": QUESTION}).to_string(),
                },
                continuation: AgentContinuation {
                    provider: request.generation.provider,
                    model: request.generation.model,
                    effort: request.generation.effort,
                    payload: vec![57],
                },
            }),
        ]))
    }

    fn resume(&self, request: AgentResumeRequest) -> AgentProviderStream {
        self.0.lock().push(request);
        Box::pin(futures_util::stream::iter([
            Ok(AgentProviderEvent::TextDelta(
                "I’ll preserve their names.".into(),
            )),
            Ok(AgentProviderEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))),
        ]))
    }
}

struct QuestionWorkspace;

impl WorkspaceAccess for QuestionWorkspace {
    fn prepare(
        &self,
        _: PathBuf,
        _: WorkspaceOperation,
        _: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        panic!("the owner question must not access the workspace");
    }

    fn commit(&self, _: PathBuf, _: WorkspaceMutation) -> WorkspaceFuture<String> {
        panic!("the owner reply must not grant workspace permission");
    }
}

struct ProjectRun {
    window: WindowHandle<Root>,
    view: Entity<MainView>,
    ports: Arc<TestPorts>,
    provider: Arc<QuestionProvider>,
    _project: tempfile::TempDir,
}

fn start_project_question(cx: &mut TestAppContext) -> ProjectRun {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let mut thread = page(THREAD.0);
    thread.conversation.workspace_root = Some(root.clone());
    thread.conversation.mode = ConversationMode::Agent;
    let prompt = "Review project import behavior.";
    let user =
        crate::app::tests::reuse_prompt::stored_message(&thread, 1, MessageRole::User, prompt);
    let mut assistant = crate::app::tests::reuse_prompt::stored_message(
        &thread,
        RESPONSE.0,
        MessageRole::Assistant,
        "",
    );
    assistant.message.status = MessageStatus::Streaming;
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
    *ports.prepared_turn.lock() = Some(PreparedTurn {
        conversation: thread.conversation,
        user_message: user.message.clone(),
        assistant_message: assistant.message,
        context: vec![user.message],
        agent_run_id: None,
        user_sequence: user.sequence,
        assistant_sequence: assistant.sequence,
        context_report: ContextBudgetReport::default(),
    });
    let provider = Arc::new(QuestionProvider::default());
    let agent = RunWorkspaceAgent::new(
        provider.clone(),
        ports.clone(),
        Arc::new(QuestionWorkspace),
        None,
    );
    let (window, view) =
        setup_with_project_agent(cx, ports.clone(), size(px(980.), px(720.)), Some(agent));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.set_project(Some(main.project_for_history(root, cx)), window, cx);
            main.tab
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx));
        });
    });
    visual.simulate_input(prompt);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        let run = main.response_runs.run_for_message(RESPONSE).unwrap();
        let question = run.owner_question().unwrap();
        assert_eq!(question.prompt, QUESTION);
        assert_eq!(
            (question.remaining_rounds, question.remaining_tool_calls),
            (63, 255)
        );
        assert_eq!(
            main.response_runs.indicator(THREAD),
            Some(RunIndicator::AwaitingReply)
        );
        assert_eq!(
            main.response_runs.inbox_items()[0].state,
            ReviewState::Question
        );
    });
    assert!(provider.0.lock().is_empty());
    ProjectRun {
        window,
        view,
        ports,
        provider,
        _project: project,
    }
}

#[gpui_kit::test]
fn owner_question_can_resume_once_from_review_inbox_after_closing_the_tab(cx: &mut TestAppContext) {
    let run = start_project_question(cx);
    let mut visual = VisualTestContext::from_window(run.window.into(), cx);
    visual.update(|window, cx| {
        run.view.update(cx, |main, cx| {
            main.close_tab(main.tab.key(), true, window, cx);
        });
    });
    visual.simulate_keystrokes(OPEN_INBOX);
    click(&mut visual, "review-inbox-message-2");
    assert!(visual.debug_bounds("review-question-limits").is_some());
    click(&mut visual, "review-question-send");
    assert!(run.provider.0.lock().is_empty());
    visual.simulate_input(REPLY);
    click(&mut visual, "review-question-send");

    let resumes = run.provider.0.lock();
    assert_eq!(resumes.len(), 1);
    assert_eq!(resumes[0].continuation.payload, [57]);
    assert_eq!(
        resumes[0].outputs,
        [AgentToolOutput {
            call_id: "name-choice".into(),
            output: REPLY.into(),
            is_error: false,
        }]
    );
    drop(resumes);
    assert!(visual.debug_bounds("review-inbox-message-2").is_none());
    run.view.read_with(cx, |main, _| {
        assert!(main.tab.id.is_none());
        assert_eq!(
            main.response_runs.indicator(THREAD),
            Some(RunIndicator::NewReply)
        );
    });
    let saved = run.ports.saves.lock();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].status, MessageStatus::Complete);
    assert_eq!(saved[0].assistant_trace.entries[0].input, QUESTION);
    assert_eq!(saved[0].assistant_trace.entries[0].output, REPLY);
}

#[gpui_kit::test]
fn owner_question_can_stop_from_the_conversation_review_link(cx: &mut TestAppContext) {
    let run = start_project_question(cx);
    let mut visual = VisualTestContext::from_window(run.window.into(), cx);
    click(&mut visual, "open-agent-owner-question");
    assert!(visual.debug_bounds("review-question-reply-input").is_some());
    click(&mut visual, "review-question-stop");
    assert!(visual.debug_bounds("review-inbox-message-2").is_none());
    assert!(run.provider.0.lock().is_empty());
    let saved = run.ports.saves.lock();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].status, MessageStatus::Stopped);
    assert_eq!(
        saved[0].assistant_trace.entries[0].status,
        AssistantTraceStatus::Stopped
    );
}

#[gpui_kit::test]
fn session_board_and_attention_shortcut_reach_a_closed_owner_question(cx: &mut TestAppContext) {
    let run = start_project_question(cx);
    let mut visual = VisualTestContext::from_window(run.window.into(), cx);
    visual.update(|window, cx| {
        run.view.update(cx, |main, cx| {
            main.close_tab(main.tab.key(), true, window, cx);
        });
    });
    visual.simulate_input("Keep this unrelated draft");
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-alt-b"
    } else {
        "ctrl-alt-b"
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("session-group-Attention").is_some());
    assert!(visual.debug_bounds("session-group-Idle").is_some());
    click(&mut visual, "session-row-0");
    assert!(visual.debug_bounds("session-board").is_some());
    click(&mut visual, "session-open");
    assert!(visual.debug_bounds("review-question-reply-input").is_some());
    assert!(run.provider.0.lock().is_empty());
    visual.simulate_keystrokes("escape f8");
    visual.run_until_parked();
    assert!(visual.debug_bounds("review-question-reply-input").is_some());
    assert!(visual.debug_bounds("session-board").is_none());
    run.view.read_with(cx, |main, app| {
        assert!(main.tab.id.is_none());
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this unrelated draft"
        );
    });
    assert!(run.provider.0.lock().is_empty());
    assert!(run.ports.saves.lock().is_empty());
}
