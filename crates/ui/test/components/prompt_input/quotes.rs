use super::*;
use gpui_kit::{
    Modifiers, VisualTestContext,
    component::input::{Copy, Cut, Redo, SelectAll, Undo},
    px,
};

fn click(visual: &mut VisualTestContext, name: &'static str) {
    let rect = visual
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("missing {name}"));
    visual.simulate_click(rect.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn quotes_keep_their_position_through_copy_cut_undo_and_reopening(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(720.), px(520.)), PromptComposer::new);
    let expected = "Notes λ\n\n> **old**\n>\n> /plan α\n\nWhy?\n\n> β\n\n";
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            composer.insert_prompt("Notes λ", window, cx);
            composer.append_quote("**old**\n\n/plan α", window, cx);
            composer.insert_prompt("Why?", window, cx);
            composer.append_quote("β", window, cx);
            assert_eq!(composer.prompt_text(cx), expected);
            assert_eq!(
                composer.request(cx).unwrap().prompt.as_ref(),
                expected.trim_end()
            );
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "Previous quote");
    click(&mut visual, "Next quote");
    window
        .update(&mut visual, |composer, window, cx| {
            composer.focus(window, cx);
        })
        .unwrap();
    visual.dispatch_action(SelectAll);
    visual.dispatch_action(Copy);
    assert_eq!(
        visual.read_from_clipboard().unwrap().text().unwrap(),
        expected
    );
    visual.dispatch_action(Cut);
    visual.run_until_parked();
    assert_eq!(
        visual.read_from_clipboard().unwrap().text().unwrap(),
        expected
    );
    assert!(visual.debug_bounds("draft-quote").is_none());
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, window, cx| {
            assert_eq!(composer.prompt_text(cx), expected);
            let snapshot = composer.snapshot_draft(cx);
            composer.clear_after_submit(window, cx);
            composer.restore_draft(snapshot, window, cx);
            assert_eq!(composer.prompt_text(cx), expected);
            assert_eq!(composer.input.read(cx).tokens().len(), 2);
            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            composer.set_command_catalog(command_catalog(), cx);
            composer.select_command_by_id("plan", window, cx);
            let request = composer.request(cx).unwrap();
            assert_eq!(request.prompt.as_ref(), expected.trim_end());
            composer.clear_submitted(&request, window, cx);
            assert_eq!(composer.prompt_text(cx), "");
        })
        .unwrap();
}

#[gpui_kit::test]
fn edit_quote_source_is_explicit_and_removal_can_be_undone(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(520.), px(440.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            composer.append_quote("Old **answer**", window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("Explain");
    visual.run_until_parked();
    click(&mut visual, "quote-edit");
    visual.dispatch_action(SelectAll);
    visual.simulate_input("discard");
    window
        .update(&mut visual, |composer, _, cx| {
            assert!(composer.request(cx).is_none());
            assert_eq!(composer.prompt_text(cx), "> Old **answer**\n\nExplain");
        })
        .unwrap();
    click(&mut visual, "quote-cancel");
    click(&mut visual, "quote-edit");
    visual.dispatch_action(SelectAll);
    visual.simulate_input("**New**\n\n- λ");
    click(&mut visual, "quote-apply");
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(
                composer.request(cx).unwrap().prompt.as_ref(),
                "> **New**\n>\n> - λ\n\nExplain"
            );
        })
        .unwrap();
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "> Old **answer**\n\nExplain");
        })
        .unwrap();
    visual.dispatch_action(Redo);
    visual.run_until_parked();
    click(&mut visual, "quote-remove");
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "Explain");
        })
        .unwrap();
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert!(visual.debug_bounds("draft-quote").is_some());
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "> **New**\n>\n> - λ\n\nExplain");
        })
        .unwrap();
}

#[gpui_kit::test]
fn adding_another_passage_keeps_unapplied_source_edits(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(368.), px(490.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            composer.append_quote("First", window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "quote-edit");
    visual.dispatch_action(SelectAll);
    visual.simulate_input("Changed");
    window
        .update(&mut visual, |composer, window, cx| {
            composer.append_quote("Second", window, cx);
            assert!(composer.editing_quote());
        })
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "quote-apply");
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "> Changed\n\n> Second\n\n");
        })
        .unwrap();
}
