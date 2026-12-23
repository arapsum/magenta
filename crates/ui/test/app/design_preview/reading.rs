//! Reading, navigation and export snapshots in a disposable conversation.
use super::*;
use crate::app::thread_find::FindInThread;

pub(super) fn populate(ports: &TestPorts) {
    for (id, snippet) in [
        (1, "How wide should the reading column be?"),
        (
            2,
            "Start with a clear reading column, then let the controls recede until they’re needed.",
        ),
    ] {
        let word = "column";
        let start = snippet.find(word).unwrap();
        ports.thread_matches.lock().push(ConversationMatch {
            message_id: MessageId(id),
            message_sequence: MessageSequence(id.cast_signed()),
            snippet: snippet.into(),
            snippet_highlights: std::iter::once(start..start + word.len()).collect(),
        });
    }
}

fn example(cx: &mut HeadlessAppContext, view: &Entity<MainView>) {
    let lines = (1..=9)
        .map(|n| format!("    Step::new({n}),"))
        .collect::<Vec<_>>()
        .join("\n");
    let code = format!(
        "Use a short collection to keep the order explicit.\n\n```rust\nlet steps = [\n{lines}\n];\n```\n\nEach step owns its position."
    );
    load_turns(
        cx,
        view,
        &[
            (MessageRole::User, "How wide should the reading column be?"),
            (
                MessageRole::Assistant,
                "Start with a clear reading column, then let the controls recede until they’re needed.",
            ),
            (MessageRole::User, "Which actions should stay visible?"),
            (
                MessageRole::Assistant,
                "Keep Copy and Quote beside the text.",
            ),
            (MessageRole::User, "How would you order the steps in Rust?"),
            (MessageRole::Assistant, &code),
        ],
    );
}

#[test]
#[ignore = "Exports conversation navigation, code and transcript options"]
fn export_reading_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Light, "light-export", (1100., 790.)),
        (AppearanceMode::Dark, "compact-export", (344., 360.)),
        (AppearanceMode::Dark, "dark-find", (1180., 800.)),
        (AppearanceMode::Light, "compact-find", (368., 560.)),
        (AppearanceMode::Dark, "dark-questions", (1180., 850.)),
        (AppearanceMode::Light, "light-reply-menu", (1180., 850.)),
        (AppearanceMode::Dark, "dark-code", (1180., 850.)),
        (AppearanceMode::Light, "compact-tabs", (640., 540.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        example(&mut cx, &view);
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            match name {
                "dark-questions" => window.click("titlebar-questions", cx),
                "light-reply-menu" => window.click(("reply-actions", 6_u64), cx),
                "dark-code" => {}
                "compact-tabs" => view.update(cx, |main, cx| {
                    for prompt in [
                        "Review the timeline",
                        "Write a test",
                        "Fix the build",
                        "Summarize notes",
                        "Which draft should we share with the team?",
                    ] {
                        main.open_prompt_in_new_tab(prompt.into(), window, cx);
                    }
                }),
                "dark-find" | "compact-find" => {
                    view.update(cx, |main, cx| {
                        main.on_thread_find_action(FindInThread::Open, window, cx);
                        main.thread_find
                            .input
                            .update(cx, |input, cx| input.set_value("column", window, cx));
                        main.search_thread(window, cx);
                    });
                }
                _ => view.update(cx, |main, cx| {
                    main.open_export(ConversationId(1), window, cx);
                }),
            }
        })
        .unwrap();
        cx.run_until_parked();
        if name.ends_with("-find") {
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.on_thread_find_action(FindInThread::Next, window, cx);
                    assert_eq!(main.thread_find.current_hit(), Some(MessageId(2)));
                });
            })
            .unwrap();
        } else if name == "compact-export" {
            cx.update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                window.press("right", cx);
            })
            .unwrap();
        }
        save(&mut cx, handle, name);
    }
}
