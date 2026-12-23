//! Native commit history and immutable diff previews with local fixtures.

use super::*;
use crate::app::tests::commits::{FILE, TestCommits, open};

#[test]
#[ignore = "Exports Git history previews with a native GPU renderer"]
fn export_commit_previews() {
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1180., 800.), false);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            open(main, Arc::new(TestCommits::default()), None, window, cx);
        });
    })
    .unwrap();
    save(&mut cx, handle, "dark-project-commits");

    let (mut cx, handle, view) = preview(AppearanceMode::Light, (1180., 800.), false);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            open(
                main,
                Arc::new(TestCommits::default()),
                Some(FILE),
                window,
                cx,
            );
        });
    })
    .unwrap();
    save(&mut cx, handle, "light-project-file-history");
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(("commit-entry", 0_usize), cx);
    })
    .unwrap();
    save(&mut cx, handle, "light-project-commit-files");

    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (420., 680.), false);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            open(main, Arc::new(TestCommits::default()), None, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(("commit-entry", 0_usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(("commit-file", 1_usize), cx);
    })
    .unwrap();
    save(&mut cx, handle, "compact-project-commit-diff");
}
