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
        (AppearanceMode::Dark, "dark-tabs", (1460., 900.)),
        (AppearanceMode::Light, "compact-tabs", (660., 540.)),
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
                "compact-tabs" | "dark-tabs" => view.update(cx, |main, cx| {
                    let first = main.tab.key();
                    let mut chats = vec![summary(1, "A calmer way to work")];
                    main.new_tab(false, window, cx);
                    for (id, title, provider, model) in [
                        (2, "Review release notes", "anthropic", "claude-sonnet"),
                        (3, "Trace the parser", "ollama", "qwen3:8b"),
                    ] {
                        main.new_tab(false, window, cx);
                        let mut item = summary(id, title);
                        item.provider = ProviderId::new(provider);
                        chats.push(item);
                        let mut saved = page(id);
                        saved.conversation.title = title.to_owned();
                        saved.conversation.generation = GenerationConfig::new(
                            ProviderId::new(provider),
                            ModelId::new(model),
                            EffortLevel::None,
                        );
                        main.tab.id = Some(saved.conversation.id);
                        main.tab
                            .conversation
                            .update(cx, |chat, cx| chat.load_page(saved, cx));
                    }
                    let now = chrono::Utc::now().timestamp_millis();
                    for chat in &mut chats {
                        chat.updated_at = Timestamp(now);
                    }
                    main.sidebar
                        .update(cx, |sidebar, cx| sidebar.set_history(chats, cx));
                    main.open_prompt_in_new_tab(
                        "Which draft should we share with the team?".into(),
                        window,
                        cx,
                    );
                    if name == "dark-tabs" {
                        main.select_tab(first, window, cx);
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

#[test]
#[ignore = "Exports rich answers and a focused draft beside a saved conversation"]
fn export_typography_previews() {
    let answer = r#"### Reading the timing report

Start with the **median** for a typical request. The busiest routes can hide a slower path in the overall average. Check each path in `src/routes.rs` against the same sample.

> The report includes successful requests only. Count timeouts separately.

| Route | Median | 95th percentile |
| --- | ---: | ---: |
| List tasks | 12 ms | 49 ms |
| Search | 31 ms | 96 ms |

The arithmetic mean for $n$ samples is

$$
\bar{x} = \frac{1}{n} \sum_{i=1}^n x_i
$$

1. Sort the durations and keep duplicate values.
2. Compare the **same route** before and after the change.

```rust
fn median(sorted: &[u64]) -> Option<u64> {
    sorted.get(sorted.len() / 2).copied()
}
```

For even sample counts this returns the upper middle value."#;
    for (mode, name) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, handle, view) = preview(mode, (1440., 1000.), false);
        load_titled_turns(
            &mut cx,
            &view,
            "Route timing report",
            &[
                (MessageRole::User, "Which route should we look at first?"),
                (MessageRole::Assistant, answer),
            ],
        );
        save(&mut cx, handle, &format!("{name}-typography"));
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| main.open_split(None, window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.input(
                "Compare the search results.\nInclude the timeout count.",
                cx,
            );
            assert!(view.read(cx).other_pane_key().is_some());
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-split-draft"));
    }
}
