use super::*;

fn populate(
    m: &mut MainView,
    root: &std::path::Path,
    w: &mut Window,
    cx: &mut Context<'_, MainView>,
) {
    populate_projects(m, root, [(301, "first/api"), (302, "second/api")], w, cx);
}

fn populate_projects(
    m: &mut MainView,
    root: &std::path::Path,
    entries: [(u64, &str); 2],
    w: &mut Window,
    cx: &mut Context<'_, MainView>,
) {
    let projects = entries.map(|(id, label)| {
        let path = root.join(label);
        std::fs::create_dir_all(&path).unwrap();
        super::super::tasks::seed(m.task_store.as_ref(), &path);
        let message = background(m, &path, id, w, cx);
        // Give keyboard traversal a stable newest-first order even when
        // both pending requests arrive within a single clock tick.
        let reply = &mut m.response_runs.runs.get_mut(&message).unwrap().assistant;
        reply.created_at = magenta_core::Timestamp(id.cast_signed());
        reply.generation.provider = magenta_core::ProviderId::new("decision-provider");
        pause(m, message, cx);
        m.project_for_history(path, cx)
    });
    m.sidebar
        .update(cx, |s, cx| s.set_projects(projects.into(), cx));
    m.open_review_inbox(w, cx);
}

pub(super) fn capture() {
    use AppearanceMode::{Dark, Light};
    for (width, mode, inbox, sessions) in [
        (
            360.,
            Dark,
            Some(("Inbox-narrow", Some("Inbox-narrow-last"))),
            None,
        ),
        (1149., Light, Some(("Inbox-compact", None)), None),
        (452., Dark, None, Some("Sessions-compact-dark")),
        (1159., Light, None, Some("Sessions-compact-light")),
        (1160., Light, None, Some("Sessions-edge-light")),
        (1160., Dark, None, Some("Sessions-edge-dark")),
        (
            1200.,
            Dark,
            Some(("Inbox-wide", Some("Inbox-last"))),
            Some("Sessions-duplicate-projects"),
        ),
        (1200., Light, None, Some("Sessions-medium-light")),
        (1280., Light, None, Some("Sessions-laptop-light")),
        (1280., Dark, None, Some("Sessions-laptop-dark")),
    ] {
        let (mut cx, h, v) = preview(mode, (width, 800.), false);
        let root = tempfile::tempdir().unwrap();
        cx.update_window(h.into(), |_, w, cx| {
            v.update(cx, |m, cx| populate(m, root.path(), w, cx));
        })
        .unwrap();
        cx.run_until_parked();
        if let Some((name, last)) = inbox {
            save(&mut cx, h, name);
            if let Some(name) = last {
                cx.update_window(h.into(), |_, w, cx| {
                    for _ in 0..3 {
                        w.press("tab", cx);
                    }
                })
                .unwrap();
                save(&mut cx, h, name);
            }
        }
        if let Some(name) = sessions {
            cx.update_window(h.into(), |_, w, cx| {
                w.press("escape", cx);
                v.update(cx, |m, cx| {
                    m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
                });
            })
            .unwrap();
            cx.run_until_parked();
            save(&mut cx, h, name);
        }
    }
}
