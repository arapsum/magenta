use super::*;
use crate::app::{activity::Scope, tabs::TabAction};

#[test]
#[ignore = "Exports the native activity views using synthetic history"]
fn export_history_tool_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (388., 608.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_activity(Scope::Insights, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-insights"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("activity-tools", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-tool-history"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("activity-session", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-session-reader"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("activity-close", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.on_tab_action(TabAction::New, window, cx);
                main.open_activity(Scope::Chats, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-references"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(("reference-match", 0usize), cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-reference-preview"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("activity-close", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.on_tab_action(TabAction::SessionBoard, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-session-board"));
    }
}
