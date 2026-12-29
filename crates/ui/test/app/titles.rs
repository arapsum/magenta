use super::reuse_prompt::{click, load_page, stored_message};
use super::temporary::{connected, queue};
use super::*;
use futures_channel::mpsc::UnboundedSender;
use gpui_kit::{VisualTestContext, test::TestWindowExt as _};
use magenta_core::conversation_title::fallback_from_prompt;

const ID: ConversationId = ConversationId(27);
const TREES: &str = "when did the first trees start to appear on Earth?";
const JVM: &str = "how does the JVM work?";
type Sender = UnboundedSender<Result<GenerationEvent, ProviderError>>;

impl TestPorts {
    pub(super) fn seed_pending_title(
        &self,
        id: ConversationId,
        prompt: &str,
        generation: GenerationConfig,
    ) {
        let current = fallback_from_prompt(prompt, "");
        let mut item = summary(id.0, &current);
        item.title_pending = true;
        item.provider = generation.provider.clone();
        self.summaries.lock().push(item);
        self.pending_titles.lock().insert(
            id,
            PendingTitle {
                current,
                opening_prompt: prompt.into(),
                generation,
            },
        );
    }

    pub(super) fn write_title(
        &self,
        id: ConversationId,
        current: Option<&str>,
        title: String,
    ) -> bool {
        let mut items = self.summaries.lock();
        let Some(item) = items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        if current.is_some_and(|name| !item.title_pending || item.title != name) {
            return false;
        }
        item.title = title;
        item.title_pending = false;
        drop(items);
        self.pending_titles.lock().remove(&id);
        true
    }
}

pub(super) fn turn(prompt: &str, answer: u64) -> PreparedTurn {
    let mut chat = page(ID.0);
    chat.conversation.title = fallback_from_prompt(prompt, "");
    let user = stored_message(&chat, 1, MessageRole::User, prompt);
    let mut reply = stored_message(&chat, answer, MessageRole::Assistant, "");
    reply.message.status = MessageStatus::Streaming;
    PreparedTurn {
        conversation: chat.conversation,
        user_message: user.message.clone(),
        assistant_message: reply.message,
        context: vec![user.message],
        agent_run_id: None,
        user_sequence: MessageSequence(0),
        assistant_sequence: MessageSequence(answer.cast_signed() - 1),
        context_report: ContextBudgetReport::default(),
    }
}

fn complete(sender: &Sender, text: &str) {
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta(text.into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
}

fn interrupt(sender: &Sender) {
    sender
        .unbounded_send(Err(ProviderError::with_kind(
            ProviderId::new("openai"),
            ProviderErrorKind::Transport,
            std::io::Error::other("offline"),
        )))
        .unwrap();
}

fn send(visual: &mut VisualTestContext, view: &Entity<MainView>, text: &str) {
    visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
    });
    visual.run_until_parked();
    visual.simulate_input(text);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
}

fn start(cx: &mut TestAppContext, ports: &Arc<TestPorts>) -> (VisualTestContext, Entity<MainView>) {
    *ports.prepared_turn.lock() = Some(turn(TREES, 2));
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    send(&mut visual, &view, TREES);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    (visual, view)
}

fn assert_title(cx: &TestAppContext, view: &Entity<MainView>, title: &str) {
    view.read_with(cx, |main, app| {
        assert!(main.title_tasks.is_empty());
        assert_eq!(main.sidebar.read(app).title_for(ID).as_deref(), Some(title));
        assert_eq!(main.tab_title(&main.tab, app), title);
        assert_eq!(
            main.tab
                .conversation
                .read(app)
                .conversation_details()
                .unwrap()
                .title,
            title
        );
    });
}

#[gpui_kit::test]
fn successful_retry_names_the_failed_chat_from_the_opening_prompt(cx: &mut TestAppContext) {
    check_title_retry(cx, &connected());
}

#[gpui_kit::test]
fn default_only_catalog_accepts_send_title_and_retry(cx: &mut TestAppContext) {
    let ports = connected();
    ports.models.lock()[0].supported_efforts.clear();
    check_title_retry(cx, &ports);
}

fn check_title_retry(cx: &mut TestAppContext, ports: &Arc<TestPorts>) {
    let answer = queue(ports);
    let title = queue(ports);
    let (mut visual, view) = start(cx, ports);
    interrupt(&title);
    interrupt(&answer);
    visual.run_until_parked();
    assert_eq!(ports.saves.lock()[0].status, MessageStatus::Failed);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);

    let retry = queue(ports);
    let recovered = queue(ports);
    *ports.prepared_turn.lock() = Some(turn(TREES, 3));
    let chat = page(ID.0);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(chat) }));
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.retry_response(MessageId(2), None, window, cx);
        });
    });
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
    complete(&retry, "The Devonian period.");
    visual.run_until_parked();
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 4);
    assert!(
        requests
            .iter()
            .all(|r| r.generation.effort == EffortLevel::Medium)
    );
    assert_eq!(requests[1].messages, requests[3].messages);
    assert!(requests[3].messages[0].content.ends_with(TREES));
    complete(&recovered, "Origins of Early Trees");
    visual.run_until_parked();
    assert_title(cx, &view, "Origins of Early Trees");
}

#[gpui_kit::test]
fn late_title_failure_after_an_answer_retries_once_without_a_loop(cx: &mut TestAppContext) {
    let ports = connected();
    let answer = queue(&ports);
    let title = queue(&ports);
    let retry = queue(&ports);
    let (visual, view) = start(cx, &ports);
    complete(&answer, "The Devonian period.");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    interrupt(&title);
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
    interrupt(&retry);
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
    assert!(ports.pending_titles.lock().contains_key(&ID));
    assert_title(cx, &view, &fallback_from_prompt(TREES, ""));
}

#[gpui_kit::test]
fn subsequent_stream_snapshots_preserve_a_finished_title(cx: &mut TestAppContext) {
    let ports = connected();
    let answer = queue(&ports);
    let title = queue(&ports);
    let (mut visual, view) = start(cx, &ports);
    complete(&title, "## Early Tree Evolution ##  \nDetails");
    visual.run_until_parked();
    complete(&answer, "The Devonian period.");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert_title(cx, &view, "Early Tree Evolution");
    check_title_destinations(&mut visual, "Early Tree Evolution");
}

fn reopen_stopped(cx: &mut TestAppContext, ports: &Arc<TestPorts>) -> TestWindow {
    let mut chat = page(ID.0);
    chat.conversation.title = JVM.into();
    ports.seed_pending_title(ID, JVM, chat.conversation.generation.clone());
    let mut stopped = stored_message(&chat, 2, MessageRole::Assistant, "");
    stopped.message.status = MessageStatus::Stopped;
    chat.page.messages = vec![stored_message(&chat, 1, MessageRole::User, JVM), stopped];
    load_page(cx, ports.clone(), chat)
}

#[gpui_kit::test]
fn a_stopped_chat_reopens_locally_and_the_sidebar_can_name_it_without_a_replay(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (window, view) = reopen_stopped(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    let title = queue(&ports);
    click(&mut visual, "conversation-more-27");
    visual.update(|window, cx| window.within("popup-menu").click(2_usize, cx));
    visual.run_until_parked();
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages.len(), 1);
    assert!(requests[0].messages[0].content.ends_with(JVM));
    assert_eq!(requests[0].messages[0].attachments.len(), 0);
    assert!(requests[0].instructions.is_none());
    complete(&title, "Java Virtual Machine");
    visual.run_until_parked();
    assert!(ports.saves.lock().is_empty());
    assert_title(cx, &view, "Java Virtual Machine");
}

#[gpui_kit::test]
fn a_followup_after_restart_recovers_the_original_title_without_sending_the_new_prompt_twice(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (window, view) = reopen_stopped(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let followup = "Explain bytecode verification.";
    let mut next = turn(followup, 4);
    next.conversation.title = JVM.into();
    next.user_message.id = MessageId(3);
    next.user_sequence = MessageSequence(2);
    *ports.prepared_turn.lock() = Some(next);
    let answer = queue(&ports);
    let title = queue(&ports);
    send(&mut visual, &view, followup);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    complete(&answer, "Verification checks method bodies.");
    visual.run_until_parked();
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 2);
    let request = &requests[1].messages[0];
    assert!(request.content.ends_with(JVM));
    assert!(!request.content.contains(followup));
    complete(&title, "Java Virtual Machine");
    visual.run_until_parked();
    assert_title(cx, &view, "Java Virtual Machine");
}

#[gpui_kit::test]
fn manual_rename_while_streaming_cancels_the_title_and_prevents_a_retry(cx: &mut TestAppContext) {
    let ports = connected();
    let answer = queue(&ports);
    let title = queue(&ports);
    let (mut visual, view) = start(cx, &ports);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.rename_conversation(ID, "Repair #128...".into(), window, cx);
        });
    });
    visual.run_until_parked();
    assert!(title.is_closed());
    complete(&answer, "The Devonian period.");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert_title(cx, &view, "Repair #128...");
    check_title_destinations(&mut visual, "Repair #128...");
}

fn check_title_destinations(visual: &mut VisualTestContext, title: &str) {
    use gpui_kit::test::TestQueryExt as _;
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    for (key, prefix) in [
        ("shift-a", format!("{title}, Tab ")),
        ("alt-b", format!("No project · {title}")),
    ] {
        visual.simulate_keystrokes(&format!("{modifier}-{key}"));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert!(
                w.elements()
                    .iter()
                    .any(|r| r.label().is_some_and(|label| label.starts_with(&prefix))),
                "{prefix}"
            );
        });
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }
}
