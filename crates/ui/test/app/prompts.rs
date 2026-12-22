use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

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
    let (mut visual, view) = fixture(cx, &ports, 980.);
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
    let (mut visual, view) = fixture(cx, &ports, 980.);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.navigate(Some(ConversationId(9)), window, cx)
        })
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
    let (mut visual, view) = fixture(cx, &ports, 980.);
    visual.simulate_input("Hello ");
    let set_operation = |visual: &mut VisualTestContext, operation| {
        visual.update(|_, cx| {
            view.update(cx, |main, cx| {
                main.operation = operation;
                main.update_composer_availability(cx);
            })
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
