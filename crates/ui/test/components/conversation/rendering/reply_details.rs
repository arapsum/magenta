use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, WindowHandle, size};
use magenta_core::{ConversationMode, ConversationPage, EffortLevel, MessageSequence, ModelId};

use super::*;
use crate::components::conversation::tests::{conversation, stored_page};

fn open_page(cx: &mut TestAppContext, page: ConversationPage) -> WindowHandle<ConversationView> {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(560.), px(620.)), |window, cx| {
        let composer = cx.new(|cx| PromptComposer::new(window, cx));
        let mut view = ConversationView::new(composer, window, cx);
        view.load_page(page, cx);
        window.activate_window();
        view
    });
    cx.run_until_parked();
    window
}

fn click_details(visual: &mut VisualTestContext) {
    let trigger = visual.debug_bounds("reply-details-toggle").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn saved_reply_details_keep_the_original_model_and_counts_after_reopening(cx: &mut TestAppContext) {
    let mut saved = ConversationPage {
        conversation: conversation(),
        page: stored_page(0..1),
    };
    saved.conversation.mode = ConversationMode::Agent;
    saved.page.has_newer = true;
    saved.page.newer_cursor = Some(MessageSequence(0));
    let reply = &mut saved.page.messages[0];
    reply.message.content = "A saved reply".into();
    reply.generation = GenerationConfig::new(
        ProviderId::new("openai"),
        ModelId::new("gpt-original"),
        EffortLevel::High,
    );
    let usage = TokenUsage {
        input_tokens: 4_201,
        output_tokens: 0,
    };
    reply.message.generation_outcome =
        Some(GenerationOutcome::new(FinishReason::Length, Some(usage)));

    let window = open_page(cx, saved.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("reply-origin").is_some());
    assert!(visual.debug_bounds("reply-details").is_none());
    click_details(&mut visual);
    assert!(visual.debug_bounds("reply-usage-available").is_some());
    let enter = visual.update(|window, cx| {
        window.draw(cx).clear(cx);
        // Work back from the two paging controls to the reply's last action.
        for _ in 0..3 {
            window.focus_prev(cx);
        }
        assert!(window.focused(cx).is_some());
        window.draw(cx).clear(cx);
        gpui_kit::Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap()
    });
    visual.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: enter.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(gpui_kit::KeyUpEvent { keystroke: enter });
    visual.run_until_parked();
    assert!(visual.debug_bounds("reply-details").is_none());
    click_details(&mut visual);

    // Reloading a saved page starts closed and displays the same metadata.
    window
        .update(cx, |view, _, cx| view.load_page(saved, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(visual.debug_bounds("reply-details").is_none());
    click_details(&mut visual);
    assert!(visual.debug_bounds("reply-usage-available").is_some());
    window
        .update(cx, |view, _, _| {
            let details = view.reply_details(&view.messages[0]);
            assert_eq!(details.model, "gpt-original");
            assert_eq!(details.effort, "High");
            assert_eq!(details.provider, "openai");
            assert_eq!(details.usage, Some(usage));
            assert_eq!(details.stop_reason, "Length limit");
        })
        .unwrap();
}

#[gpui_kit::test]
fn stopped_legacy_reply_explains_missing_usage_and_live_reply_has_no_details(
    cx: &mut TestAppContext,
) {
    let mut saved = ConversationPage {
        conversation: conversation(),
        page: stored_page(0..1),
    };
    saved.page.messages[0].message.status = MessageStatus::Streaming;
    let window = open_page(cx, saved.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("reply-details-toggle").is_none());

    saved.page.messages[0].message.status = MessageStatus::Stopped;
    window
        .update(cx, |view, _, cx| view.load_page(saved.clone(), cx))
        .unwrap();
    cx.run_until_parked();
    click_details(&mut visual);
    assert!(visual.debug_bounds("reply-usage-unavailable").is_some());
    assert!(visual.debug_bounds("reply-usage-available").is_none());
    window
        .update(cx, |view, _, _| {
            let details = view.reply_details(&view.messages[0]);
            assert_eq!(details.model, "magenta-demo");
            assert_eq!(details.stop_reason, "Unavailable");
            assert_eq!(details.usage, None);
        })
        .unwrap();

    saved.page.messages[0].message.status = MessageStatus::Complete;
    saved.page.messages[0].message.generation_outcome =
        Some(GenerationOutcome::new(FinishReason::ContentFilter, None));
    window
        .update(cx, |view, _, cx| {
            view.load_page(saved, cx);
            let details = view.reply_details(&view.messages[0]);
            assert_eq!(details.stop_reason, "Content filter");
            assert_eq!(details.usage, None);
        })
        .unwrap();
}
