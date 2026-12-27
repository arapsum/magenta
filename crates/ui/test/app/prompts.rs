use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

mod portable;

#[cfg(target_os = "macos")]
const OPEN: &str = "cmd-shift-p";
#[cfg(not(target_os = "macos"))]
const OPEN: &str = "ctrl-shift-p";

#[cfg(target_os = "macos")]
const CONFIRM: &str = "cmd-enter";
#[cfg(not(target_os = "macos"))]
const CONFIRM: &str = "ctrl-enter";

fn template(name: &str, body: &str) -> PromptTemplate {
    PromptTemplate {
        name: name.to_owned(),
        body: body.to_owned(),
    }
}

fn fixture(
    cx: &mut TestAppContext,
    ports: &Arc<TestPorts>,
    width: f32,
) -> (VisualTestContext, Entity<MainView>) {
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(width), px(700.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            window.activate_window();
            view.read(cx)
                .tab
                .composer
                .clone()
                .update(cx, |composer, cx| composer.focus(window, cx));
        })
        .unwrap();
    cx.run_until_parked();
    (VisualTestContext::from_window(window.into(), cx), view)
}

fn click(visual: &mut VisualTestContext, id: &'static str) {
    visual.run_until_parked();
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

fn draft(view: &Entity<MainView>, cx: &TestAppContext) -> String {
    view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx))
}

#[gpui_kit::test]
fn a_saved_template_reopens_and_inserts_only_after_all_fields_are_filled(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_input("Before ");
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-new");
    visual.simulate_input("Brief");
    visual.simulate_keystrokes("enter");
    visual.simulate_input("Explain {{topic}} to {{audience}}. Why {{topic}}?");
    visual.simulate_keystrokes(CONFIRM);
    visual.run_until_parked();
    assert_eq!(
        *ports.prompts.lock(),
        [template(
            "Brief",
            "Explain {{topic}} to {{audience}}. Why {{topic}}?"
        )]
    );
    assert!(visual.debug_bounds("library-preview").is_some());
    click(&mut visual, "library-close");
    assert_eq!(draft(&view, cx), "Before ");
    click(&mut visual, "prompt-library-trigger");
    visual.simulate_input("BRI audience");
    visual.simulate_keystrokes("enter");
    visual.simulate_input("oceans");
    click(&mut visual, "library-insert");
    assert!(visual.debug_bounds("library-preview").is_some());
    assert_eq!(draft(&view, cx), "Before ");
    click(&mut visual, "library-variable-1");
    visual.simulate_input("children");
    click(&mut visual, "library-insert");
    assert_eq!(
        draft(&view, cx),
        "Before Explain oceans to children. Why oceans?"
    );
    assert!(view.read_with(cx, |main, _| main.library.is_none()));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(!ports.prompts.lock()[0].body.contains("children"));
}

#[gpui_kit::test]
fn a_late_history_load_keeps_search_focused_and_the_new_conversation_untouched(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let (sender, receiver) = futures_channel::oneshot::channel();
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { receiver.await.unwrap() }));
    ports
        .prompts
        .lock()
        .extend([template("Alpha", "First"), template("Beta", "Second")]);
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.navigate(Some(ConversationId(9)), window, cx);
        });
    });
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    let original_key = view.read_with(cx, |main, _| main.tab.key());
    assert!(visual.debug_bounds("library-search").is_some());
    sender.send(Ok(page(9))).unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(9)));
        // History can reuse a pristine tab. The tab key alone cannot identify the draft.
        assert_eq!(main.tab.key(), original_key);
    });
    visual.simulate_input("beta");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(draft(&view, cx), "");
    assert!(visual.debug_bounds("library-preview").is_some());
    visual.simulate_keystrokes(CONFIRM);
    click(&mut visual, "library-new-tab");
    assert_eq!(draft(&view, cx), "Second");
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 2);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_preview_becomes_insertable_when_the_original_draft_is_ready(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.prompts.lock().push(template("Greeting", "World"));
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_input("Hello ");
    let set_operation = |visual: &mut VisualTestContext, operation| {
        visual.update(|_, cx| {
            view.update(cx, |main, cx| {
                main.operation = operation;
                main.update_composer_availability(cx);
            });
        });
        visual.run_until_parked();
    };
    set_operation(&mut visual, Operation::Preparing);
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-row-0");
    click(&mut visual, "library-insert");
    assert_eq!(draft(&view, cx), "Hello ");
    set_operation(&mut visual, Operation::Idle);
    click(&mut visual, "library-insert");
    assert_eq!(draft(&view, cx), "Hello World");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";

#[gpui_kit::test]
fn a_draft_can_be_saved_edited_duplicated_and_deleted_without_changing_the_original(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_input("My draft");
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-draft");
    visual.simulate_input("First");
    click(&mut visual, "library-save");
    assert_eq!(*ports.prompts.lock(), [template("First", "My draft")]);

    click(&mut visual, "library-duplicate");
    click(&mut visual, "library-save");
    assert_eq!(ports.prompts.lock()[1], template("First copy", "My draft"));
    click(&mut visual, "library-edit");
    visual.simulate_input("FIRST");
    click(&mut visual, "library-save");
    assert!(visual.debug_bounds("library-error").is_some());
    assert_eq!(ports.prompts.lock()[1].name, "First copy");
    click(&mut visual, "library-name");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("Second");
    visual.simulate_keystrokes("enter");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("Edited");
    click(&mut visual, "library-save");
    assert_eq!(ports.prompts.lock()[1], template("Second", "Edited"));

    click(&mut visual, "library-delete");
    click(&mut visual, "library-cancel");
    assert_eq!(ports.prompts.lock().len(), 2);
    click(&mut visual, "library-delete");
    click(&mut visual, "library-confirm-delete");
    assert_eq!(*ports.prompts.lock(), [template("First", "My draft")]);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.library.is_none()));
    assert_eq!(draft(&view, cx), "My draft");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn storage_failures_allow_retry_and_a_stale_window_keeps_its_edits(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_prompt_load.store(true, Ordering::SeqCst);
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-error").is_some());
    assert!(visual.debug_bounds("library-new").is_none());
    ports.fail_prompt_load.store(false, Ordering::SeqCst);
    click(&mut visual, "library-retry");
    click(&mut visual, "library-sample");
    ports.fail_prompt_save.store(true, Ordering::SeqCst);
    click(&mut visual, "library-save");
    assert!(ports.prompts.lock().is_empty());
    assert!(visual.debug_bounds("library-error").is_some());
    ports.fail_prompt_save.store(false, Ordering::SeqCst);
    click(&mut visual, "library-save");
    assert_eq!(ports.prompts.lock()[0].name, "Explain a topic");

    click(&mut visual, "library-edit");
    visual.simulate_input("Edited");
    let other = template("Another window", "External edit");
    ports.prompts.lock()[0] = other.clone();
    click(&mut visual, "library-save");
    assert!(visual.debug_bounds("library-error").is_some());
    assert!(visual.debug_bounds("library-body").is_some());
    assert_eq!(*ports.prompts.lock(), [other]);
    assert_eq!(draft(&view, cx), "");
}

#[gpui_kit::test]
fn compact_library_supports_keyboard_navigation_and_an_independent_unsent_tab(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports.prompts.lock().extend([
        template("Beta", "/review {{name}}"),
        template("Alpha", "Wrong choice"),
    ]);
    let (mut visual, view) = fixture(cx, &ports, 380.);
    visual.simulate_input("Original");
    click(&mut visual, "prompt-add-menu-trigger");
    click(&mut visual, "prompt-open-library");
    let dialog = visual.debug_bounds("prompt-library").unwrap();
    assert!(dialog.size.width <= px(380.));
    visual.simulate_keystrokes("down enter");
    visual.simulate_input("first");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-search").is_some());
    visual.simulate_keystrokes("enter");
    visual.simulate_input("second");
    click(&mut visual, "library-new-tab");
    assert_eq!(draft(&view, cx), "/review second");
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 2);
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    assert_eq!(draft(&view, cx), "Original");
    assert_eq!(ports.prompts.lock()[0].body, "/review {{name}}");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn preview_replaces_the_active_selection_with_one_undoable_edit(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.prompts.lock().push(template("Greeting", "Hello"));
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_input("Replace");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-row-0");
    visual.simulate_keystrokes(CONFIRM);
    visual.run_until_parked();
    assert_eq!(draft(&view, cx), "Hello");
    visual.dispatch_action(gpui_kit::component::input::Undo);
    visual.run_until_parked();
    assert_eq!(draft(&view, cx), "Replace");
}

#[gpui_kit::test]
fn renaming_keeps_the_saved_result_selected_and_cancel_restores_preview_values(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports.prompts.lock().extend([
        template("Alpha", "Other"),
        template("Beta", "Hello {{name}}"),
    ]);
    let (mut visual, view) = fixture(cx, &ports, 1100.);
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    visual.simulate_input("Beta");
    visual.simulate_keystrokes("enter");
    click(&mut visual, "library-edit");
    visual.simulate_input("Gamma");
    click(&mut visual, "library-save");
    click(&mut visual, "library-back");
    visual.simulate_keystrokes("enter");
    visual.simulate_input("Ada");
    for action in ["library-edit", "library-duplicate", "library-delete"] {
        click(&mut visual, action);
        click(&mut visual, "library-cancel");
    }
    click(&mut visual, "library-insert");
    assert_eq!(draft(&view, cx), "Hello Ada");
    assert_eq!(ports.prompts.lock()[1], template("Gamma", "Hello {{name}}"));
}

fn task_ports() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    ports
        .prompts
        .lock()
        .push(template("Weekly brief", "Summarize {{topic}}."));
    let mut thread = page(12);
    thread.conversation.title = "Task · Weekly brief".into();
    let user =
        super::reuse_prompt::stored_message(&thread, 30, MessageRole::User, "Summarize Mars.");
    let mut agent = super::reuse_prompt::stored_message(&thread, 31, MessageRole::Assistant, "");
    agent.message.status = MessageStatus::Streaming;
    thread.page.messages = vec![user.clone(), agent.clone()];
    let loaded = thread.clone();
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(loaded) }));
    *ports.prepared_turn.lock() = Some(PreparedTurn {
        conversation: thread.conversation,
        user_message: user.message.clone(),
        assistant_message: agent.message,
        context: vec![user.message],
        agent_run_id: None,
        user_sequence: user.sequence,
        assistant_sequence: agent.sequence,
        context_report: ContextBudgetReport::default(),
    });
    ports
        .streams
        .lock()
        .push_back(Box::pin(futures_util::stream::pending()));
    ports
}

#[gpui_kit::test]
fn a_confirmed_template_starts_one_cancellable_task_in_a_separate_tab(cx: &mut TestAppContext) {
    let ports = task_ports();
    let (mut visual, view) = fixture(cx, &ports, 720.);
    visual.simulate_input("Unrelated draft");
    visual.simulate_keystrokes(OPEN);
    visual.simulate_keystrokes("enter");
    visual.simulate_input("Mars");
    click(&mut visual, "library-review-task");
    assert!(visual.debug_bounds("task-details").is_some());
    visual.simulate_keystrokes(CONFIRM);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "task-back");
    click(&mut visual, "library-review-task");
    click(&mut visual, "task-confirm");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    view.read_with(cx, |main, _| {
        assert!(main.library.is_none());
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(main.tab.id, Some(ConversationId(12)));
        let items = main.response_runs.inbox_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].target.message, MessageId(31));
    });
    visual.simulate_keystrokes("ctrl-tab");
    assert_eq!(draft(&view, cx), "Unrelated draft");
    click(&mut visual, "sidebar-review-inbox");
    click(&mut visual, "review-inbox-message-31");
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            assert_eq!(main.tab.id, Some(ConversationId(12)));
            main.stop_active_run(window, cx);
        });
    });
    visual.run_until_parked();
    assert_eq!(
        ports.saves.lock().last().unwrap().status,
        MessageStatus::Stopped
    );
}

#[gpui_kit::test]
fn stale_task_review_keeps_the_preview_and_does_not_run(cx: &mut TestAppContext) {
    let ports = task_ports();
    let (mut visual, view) = fixture(cx, &ports, 428.);
    visual.simulate_keystrokes(OPEN);
    visual.simulate_keystrokes("enter");
    visual.simulate_input("Mars");
    click(&mut visual, "library-review-task");
    ports.prompts.lock().clear();
    click(&mut visual, "task-confirm");
    assert!(visual.debug_bounds("library-error").is_some());
    assert!(visual.debug_bounds("task-details").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.prepared_turn.lock().is_some());
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
}

#[gpui_kit::test]
fn template_requirements_follow_the_filtered_template_and_count_unique_fields(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports.prompts.lock().extend([
        template("Brief", "For {{team}} and {{team}} about {{topic}}"),
        template("Plain", r"Show \{{topic}} as text"),
    ]);
    let (mut visual, _) = fixture(cx, &ports, 360.);
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-fields-0-2").is_some());
    assert!(visual.debug_bounds("library-fields-1-0").is_some());
    visual.simulate_input("Plain");
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-fields-0-0").is_some());
    assert!(visual.debug_bounds("library-fields-0-2").is_none());
}
