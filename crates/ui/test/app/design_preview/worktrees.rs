//! Native worktree dialog previews with isolated project fixtures.

use super::*;
use crate::app::tests::worktrees::{TestWorktrees, project};

#[test]
#[ignore = "Exports worktree previews with a native GPU renderer"]
fn export_worktree_previews() {
    for (appearance, label, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (420., 680.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        let ports = Arc::new(TestPorts::default());
        let project = project();
        ports.projects.lock().push(project.clone());
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tabs.repository = Some(Arc::new(TestWorktrees::default()));
                main.projects = Some(ProjectCatalog::new(ports.clone(), ports.clone()));
                main.open_worktrees(project, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{label}-project-worktrees"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("worktree-new", cx);
            window.render_frame(cx);
            let mut input = gpui_kit::Keystroke::parse_with_os("s", cx.platform_info().os).unwrap();
            input.key_char = Some("feature/sidebar-search".into());
            assert!(window.dispatch_keystroke(input, cx));
        })
        .unwrap();
        save(&mut cx, handle, &format!("{label}-new-project-worktree"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.click("worktree-review", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{label}-review-project-worktree"));
    }
}
