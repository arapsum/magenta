use super::*;

pub(super) fn populate(ports: &TestPorts) {
    ports.saved_queries.lock().extend([
        "from:assistant has:code layout".to_owned(),
        "has:image since:week".to_owned(),
        "release notes from:me".to_owned(),
        "is:archived design review".to_owned(),
    ]);
    let now = chrono::Utc::now().timestamp_millis();
    *ports.search_results.lock() = Some(
        [
            (
                "Responsive layout for the editor",
                "Keep the layout flexible when the sidebar opens.",
                18,
            ),
            (
                "Split view and reading width",
                "Use the available width to choose a layout.",
                79,
            ),
            (
                "Designing the notes panel",
                "The first layout keeps the actions close to the title.",
                164,
            ),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (title, snippet, minutes))| {
            let start = snippet.find("layout").unwrap();
            let id = u64::try_from(index).unwrap() + 1;
            ConversationSearchResult {
                conversation_id: ConversationId(id),
                message_id: Some(MessageId(id)),
                message_sequence: Some(MessageSequence(1)),
                title: title.to_owned(),
                title_highlights: title.find("layout").map(|i| i..i + 6).into_iter().collect(),
                snippet: snippet.to_owned(),
                snippet_highlights: std::iter::once(start..start + 6).collect(),
                updated_at: Timestamp(now - minutes * 60_000),
            }
        })
        .collect(),
    );
}

#[test]
#[ignore = "Exports the history finder through the native renderer"]
fn export_history_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (344., 456.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| main.open_finder(window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("saved-searches", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(("run-search", 0_usize), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, _, cx| {
            let query = view.read(cx).finder_input.read(cx);
            assert_eq!(query.value(), "from:assistant has:code layout");
            let end = query.value().len();
            assert_eq!(query.selected_range(), end..end);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-history-filters"));
        if name == "compact" {
            view.read_with(&cx, |main, cx| {
                assert!(main.finder_input.read(cx).scroll_offset().x < px(0.));
            });
        }
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("saved-searches", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-saved-searches"));
        if name == "compact" {
            cx.update_window(handle.into(), |_, window, cx| {
                window.click("saved-searches", cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| {
                let key =
                    gpui_kit::Keystroke::parse_with_os("down", cx.platform_info().os).unwrap();
                window.dispatch_keystroke(key, cx);
            })
            .unwrap();
            save(&mut cx, handle, "compact-history-next");
        }
    }
}

#[test]
fn compact_finder_controls_have_visible_icons() {
    use gpui_kit::assets::IconName as Glyph;
    for glyph in [
        Glyph::Bookmark,
        Glyph::Check,
        Glyph::ListFilter,
        Glyph::X,
        Glyph::User,
        Glyph::Bot,
        Glyph::Code,
        Glyph::Image,
        Glyph::CalendarDays,
        Glyph::Archive,
    ] {
        let path = glyph.path();
        let bytes = PreviewAssets
            .load(&path)
            .unwrap()
            .unwrap_or_else(|| panic!("missing {path}"));
        assert!(
            bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml"),
            "{path}"
        );
    }
}
