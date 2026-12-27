use super::reuse_prompt::click;
use super::*;
use gpui_kit::VisualTestContext;

const SPLIT: &str = if cfg!(target_os = "macos") {
    "cmd-alt-s"
} else {
    "ctrl-alt-s"
};

#[gpui_kit::test]
fn switching_panes_preserves_sides_and_closing_keeps_the_other_draft(cx: &mut TestAppContext) {
    let (window, view) = setup_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1500.), px(800.)),
    );
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
        })
        .unwrap();
    let left = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Left");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, cx| main.tab.composer.read(cx).has_draft(cx)));
    visual.simulate_keystrokes(SPLIT);
    visual.run_until_parked();
    let right = view.read_with(cx, |main, _| main.tab.key());
    assert_ne!(left, right);
    visual.simulate_input("Right");
    visual.run_until_parked();
    let before = visual.debug_bounds("split-other").unwrap();
    assert!(before.size.width >= px(420.));
    assert!(before.right() <= visual.debug_bounds("split-active").unwrap().left() + px(1.));
    click(&mut visual, "focus-reading-pane");
    assert_eq!(before, visual.debug_bounds("split-active").unwrap());
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), left);
        assert_eq!(main.other_pane_key(), Some(right));
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Left");
    });
    visual.simulate_keystrokes("f6");
    visual.simulate_input("!");
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), left);
        assert_eq!(main.other_pane_key(), None);
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Left");
    });
    assert!(visual.debug_bounds("reading-pane").is_none());
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-t"
    } else {
        "ctrl-shift-t"
    });
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Right!");
    });
}

#[gpui_kit::test]
fn short_windows_keep_both_headers_and_reuse_the_last_tab(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(640.), px(480.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let first = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::New);
    visual.run_until_parked();
    visual.simulate_input("First");
    visual.dispatch_action(TabAction::New);
    let second = view.read_with(cx, |main, _| main.tab.key());
    visual.simulate_input("Second");
    visual.dispatch_action(TabAction::New);
    let blank = view.read_with(cx, |main, _| main.tab.key());
    visual.run_until_parked();
    click(&mut visual, "toggle-split");
    assert!(visual.debug_bounds("reading-pane").is_none());
    assert!(visual.debug_bounds("split-active").is_some());
    click(&mut visual, "split-other");
    view.read_with(cx, |main, _| {
        assert_ne!(main.tab.key(), first);
        assert_eq!(main.tab.key(), second);
        assert_eq!(main.open_tabs().count(), 3);
    });
    visual.dispatch_action(TabAction::New);
    visual.run_until_parked();
    assert!(visual.debug_bounds("split-other").is_some());
    click(&mut visual, "toggle-split");
    view.read_with(cx, |main, _| {
        assert_eq!(main.other_pane_key(), None);
        assert_eq!(main.tab.key(), blank);
        assert_eq!(main.open_tabs().count(), 3);
    });
}

#[gpui_kit::test]
fn stacking_swapping_and_zooming_preserve_the_active_draft_and_pair(cx: &mut TestAppContext) {
    let (window, view) = setup_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1440.), px(820.)),
    );
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
    });
    visual.simulate_input("First draft");
    visual.simulate_keystrokes(SPLIT);
    visual.simulate_input("Second draft");
    visual.run_until_parked();
    let (active, peer) = view.read_with(cx, |main, _| (main.tab.key(), main.other_pane_key()));
    click(&mut visual, "stack-conversation-panes");
    let top = visual.debug_bounds("split-other").unwrap();
    let bottom = visual.debug_bounds("split-active").unwrap();
    assert_eq!(top.left(), bottom.left());
    assert!(top.bottom() < bottom.top());

    click(&mut visual, "swap-conversation-panes");
    assert_eq!(top, visual.debug_bounds("split-active").unwrap());
    click(&mut visual, "zoom-conversation-pane");
    assert!(visual.debug_bounds("reading-pane").is_none());
    assert!(visual.debug_bounds("split-other").is_none());
    click(&mut visual, "zoom-conversation-pane");
    assert_eq!(bottom, visual.debug_bounds("split-other").unwrap());
    assert!(visual.debug_bounds("reading-pane").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(main.other_pane_key(), peer);
        assert_eq!(main.tab.key(), active);
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Second draft");
    });
    visual.simulate_keystrokes("f6");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(Some(main.tab.key()), peer);
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "First draft");
    });
    assert_eq!(bottom, visual.debug_bounds("split-active").unwrap());
}

#[gpui_kit::test]
fn a_tall_narrow_window_shows_both_panes_automatically(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(555.), px(720.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
    });
    visual.simulate_input("Keep this draft visible");
    visual.simulate_keystrokes(SPLIT);
    visual.run_until_parked();
    assert!(visual.debug_bounds("reading-pane").is_some());
    let active = visual.debug_bounds("split-active").unwrap();
    let other = visual.debug_bounds("split-other").unwrap();
    assert_eq!(active.left(), other.left());
    assert!(other.bottom() < active.top());
}

#[gpui_kit::test]
fn split_waits_for_content_before_creating_a_second_pane(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(SPLIT);
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert!(!main.can_split_tabs(app));
        assert!(main.other_pane_key().is_none());
        assert_eq!(main.open_tabs().count(), 1);
    });
    visual.simulate_input("Compare this plan");
    visual.simulate_keystrokes(SPLIT);
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(main.other_pane_key().is_some());
        assert_eq!(main.open_tabs().count(), 2);
    });
}

#[gpui_kit::test]
fn short_stacked_new_chat_keeps_the_whole_composer_on_screen(cx: &mut TestAppContext) {
    let ports = super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1280.), px(800.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| view.update(cx, |m, cx| m.focus_conversation_input(w, cx)));
    visual.simulate_input("First draft");
    visual.simulate_keystrokes(SPLIT);
    visual.run_until_parked();
    let mut left = "First draft".to_owned();
    let mut right = String::new();
    for (width, height) in [
        (680., 610.),
        (380., 660.),
        (320., 600.),
        (304., 440.),
        (680., 610.),
    ] {
        visual.simulate_resize(size(px(width), px(height)));
        visual.run_until_parked();
        let composer = visual.debug_bounds("prompt-composer-surface").unwrap();
        let header = visual.debug_bounds("split-active").unwrap();
        assert!(
            composer.top() >= header.bottom() && composer.bottom() < px(height),
            "{width}x{height} {composer:?}"
        );
        for (draft, letter) in [(&mut left, "a"), (&mut right, "b")] {
            visual.simulate_keystrokes("f6");
            visual.run_until_parked();
            visual.simulate_input(letter);
            visual.run_until_parked();
            draft.push_str(letter);
            view.read_with(cx, |m, cx| {
                assert_eq!(m.tab.composer.read(cx).prompt_text(cx), draft.as_str());
            });
        }
    }
}

#[gpui_kit::test]
fn compact_split_toggle_tracks_availability_and_keyboard_exit(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(344.), px(640.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| view.update(cx, |m, cx| m.focus_conversation_input(w, cx)));
    assert!(!view.read_with(cx, MainView::can_split_tabs));
    visual.simulate_input("Left");
    visual.run_until_parked();
    view.read_with(cx, |m, cx| {
        assert!(m.can_split_tabs(cx));
        assert_eq!(m.split_label(), "Split conversations");
    });
    for (width, keys, label) in [
        (344., "down down down down enter", "Exit split view"),
        (
            360.,
            "down down down down down down enter",
            "Split conversations",
        ),
    ] {
        visual.simulate_resize(size(px(width), px(640.)));
        visual.run_until_parked();
        click(&mut visual, "conversation-tab-menu");
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
        assert_eq!(view.read_with(cx, |m, _| m.split_label()), label);
    }
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn clicking_the_native_drag_region_keeps_the_insertion_point(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(1280.), px(800.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| view.update(cx, |m, cx| m.focus_conversation_input(w, cx)));
    visual.simulate_input("ac");
    visual.simulate_keystrokes("left");
    visual.run_until_parked();
    click(&mut visual, "title-bar-drag-region");
    visual.simulate_input("b");
    visual.run_until_parked();
    view.read_with(cx, |m, cx| {
        assert_eq!(m.tab.composer.read(cx).prompt_text(cx), "abc");
    });
}
