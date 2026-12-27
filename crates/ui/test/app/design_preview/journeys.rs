//! Keep the same draft and window alive across the transitions being compared.
use super::*;

fn key(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App, name: &str, text: Option<&str>) {
    window.render_frame(cx);
    let mut key = gpui_kit::Keystroke::parse_with_os(name, cx.platform_info().os).unwrap();
    key.key_char = text.map(str::to_owned);
    window.dispatch_keystroke(key, cx);
}

#[test]
#[ignore = "Renders an uninterrupted reading and drafting session"]
fn export_rust_journey_previews() {
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1480., 900.), false);
    let title = "Procedural Macros in Rust";
    load_titled_turns(
        &mut cx,
        &view,
        title,
        &[
            (MessageRole::User, "How do procedural macros work in Rust?"),
            (
                MessageRole::Assistant,
                "## Procedural macros\n\nA procedural macro takes Rust tokens as input and produces a new `TokenStream` at compile time. Define it in a separate crate with `proc-macro = true`.\n\n### A function-like macro\n\n```rust\nuse proc_macro::TokenStream;\n\n#[proc_macro]\npub fn identity(input: TokenStream) -> TokenStream {\n    input\n}\n```\n\nHere, `identity!(2 + 3)` expands to the original expression. Use a derive macro to generate trait implementations, or an attribute macro to transform an item.",
            ),
        ],
    );
    cx.update_window(handle.into(), |_, window, cx| {
        view.read(cx).sidebar.clone().update(cx, |sidebar, cx| {
            let mut item = summary(1, title);
            item.updated_at = Timestamp(chrono::Utc::now().timestamp_millis());
            sidebar.set_history(vec![item], cx);
            sidebar.set_active(Some(ConversationId(1)), cx);
        });
        view.read(cx)
            .tab
            .composer
            .clone()
            .update(cx, |composer, cx| composer.focus(window, cx));
    })
    .unwrap();
    save(&mut cx, handle, "dark-rust");
    for (input, name) in [
        ("W", "dark-rust-first"),
        (
            "hat does this expand to?\n\nidentity!(2 + 3)",
            "dark-rust-draft",
        ),
    ] {
        cx.update_window(handle.into(), |_, window, cx| {
            key(window, cx, "w", Some(input));
        })
        .unwrap();
        save(&mut cx, handle, name);
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.resize(size(px(744.), px(720.)));
        window.bounds_changed(cx);
    })
    .unwrap();
    save(&mut cx, handle, "compact-rust-draft");
    view.read_with(&cx, |main, cx| {
        let request = main.tab.composer.read(cx).request(cx).unwrap();
        assert_eq!(
            request.prompt.as_ref(),
            "What does this expand to?\n\nidentity!(2 + 3)"
        );
    });
}

#[test]
#[ignore = "Checks project navigation, task input and the return to the original draft"]
fn export_hono_journey_previews() {
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1680., 920.), false);
    let workbench = workbench::api_preview(&mut cx, handle, &view);
    let draft = "Add a test for a missing title.";
    let composer = view.read_with(&cx, |main, _| main.tab.composer.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        composer.update(cx, |composer, cx| composer.insert_prompt(draft, window, cx));
        workbench.update(cx, |workbench, cx| {
            assert!(workbench.quick_open(
                std::path::Path::new(workbench::HONO),
                "src/app.js".into(),
                None,
                window,
                cx
            ));
        });
    })
    .unwrap();
    save(&mut cx, handle, "dark-hono-file");
    for (id, name) in [
        ("workbench-changes", "dark-hono-changes"),
        ("workbench-files", "dark-hono-files"),
    ] {
        cx.update_window(handle.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        save(&mut cx, handle, name);
    }
    let (origin, breadcrumb) = cx
        .update_window(handle.into(), |_, window, cx| {
            let breadcrumb = window.find("workbench-path-src").bounds();
            composer.update(cx, |composer, cx| composer.focus(window, cx));
            let origin = window.focused(cx).unwrap();
            view.update(cx, |main, cx| main.open_project_tasks(window, cx));
            (origin, breadcrumb)
        })
        .unwrap();
    save(&mut cx, handle, "dark-hono-empty");
    cx.update_window(handle.into(), |_, window, cx| {
        assert!(!origin.is_focused(window));
        key(
            window,
            cx,
            "a",
            Some("Add PATCH /tasks/:id and test missing IDs."),
        );
    })
    .unwrap();
    save(&mut cx, handle, "dark-hono-brief");
    cx.update_window(handle.into(), |_, window, cx| window.click("task-save", cx))
        .unwrap();
    save(&mut cx, handle, "dark-hono-task");
    cx.update_window(handle.into(), |_, window, cx| {
        key(window, cx, "escape", None);
    })
    .unwrap();
    save(&mut cx, handle, "dark-hono-return");
    cx.update_window(handle.into(), |_, window, cx| {
        assert!(origin.is_focused(window));
        assert_eq!(window.find("workbench-path-src").bounds(), breadcrumb);
        assert_eq!(composer.read(cx).draft_title(cx), draft);
        assert!(view.read(cx).project_tasks.is_none());
    })
    .unwrap();
}

#[test]
#[ignore = "Renders the tab menu when sidebar navigation cannot fit"]
fn export_compact_navigation_previews() {
    for (theme, width, name) in [
        (AppearanceMode::Light, 660., "light-tab-navigation"),
        (AppearanceMode::Dark, 360., "compact-tab-navigation"),
    ] {
        let (mut cx, handle, _) = preview(theme, (width, 620.), false);
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("conversation-tab-menu", cx);
        })
        .unwrap();
        save(&mut cx, handle, name);
    }
}

#[test]
#[ignore = "Checks literal Markdown code alongside a rendered expression"]
fn export_literal_math_previews() {
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1130., 800.), false);
    load_turns(
        &mut cx,
        &view,
        &[
            (
                MessageRole::User,
                "How can I show a formula without rendering it?",
            ),
            (
                MessageRole::Assistant,
                "Use a longer outer fence when the example itself contains a fence.\n\n~~~~md\n~~~\n$$x^2$$\n~~~\n~~~~\n\nOutside the example the same formula renders normally.\n\n$$x^2$$",
            ),
        ],
    );
    save(&mut cx, handle, "dark-literal-math");
    load_turns(
        &mut cx,
        &view,
        &[
            (
                MessageRole::User,
                "Can I put the example inside a numbered list?",
            ),
            (
                MessageRole::Assistant,
                "10. Indent the fence with the list text.\n\n    ~~~tex\n    $$x$$\n    ~~~\n\nThe expression outside the list renders normally.\n\n$$y$$",
            ),
        ],
    );
    save(&mut cx, handle, "dark-list-math");
    load_turns(
        &mut cx,
        &view,
        &[
            (
                MessageRole::User,
                "Does the explanation stay with its example?",
            ),
            (
                MessageRole::Assistant,
                "10. Indent the fence with the list text.\n\n    ~~~tex\n    $$x$$\n    ~~~\n\n    Now use $z$ inside the list.\n\nThe expression outside the list renders normally.\n\n$$y$$",
            ),
        ],
    );
    save(&mut cx, handle, "dark-list-continuation");
    load_turns(
        &mut cx,
        &view,
        &[
            (MessageRole::User, "How should the copied examples look?"),
            (
                MessageRole::Assistant,
                "Indented code keeps the delimiters.\n\n    $$x$$\n\n10. Preserve the line continuation.\n\n    ~~~sh\n    echo one \\\n      two\n    ~~~\n\nThe next expression renders normally.\n\n$$y$$",
            ),
        ],
    );
    save(&mut cx, handle, "dark-indented-code");
    load_turns(
        &mut cx,
        &view,
        &[
            (
                MessageRole::User,
                "Does the code after a divider still copy?",
            ),
            (
                MessageRole::Assistant,
                "The first example is literal.\n\n* * *\n\n    $$x$$\n\nThe next expression renders normally.\n\n$$y$$",
            ),
        ],
    );
    save(&mut cx, handle, "dark-divider-code");
    load_turns(
        &mut cx,
        &view,
        &[
            (
                MessageRole::User,
                "How about a divider inside a numbered item?",
            ),
            (MessageRole::Assistant, "1. * * *\n\n       $$x$$\n\n$$y$$"),
        ],
    );
    save(&mut cx, handle, "dark-list-divider");
}
