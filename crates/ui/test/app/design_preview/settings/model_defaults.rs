use super::*;
use gpui_kit::MouseButton;
use magenta_core::GenerationPreference;

fn fixed_model(ports: &TestPorts, explicit: bool) {
    let name = "local";
    let fixed = ModelDescriptor {
        display_name: "Local model".into(),
        default_effort: EffortLevel::None,
        supported_efforts: if explicit {
            vec![EffortLevel::None]
        } else {
            Vec::new()
        },
        ..model(name)
    };
    let saved =
        GenerationPreference::new(fixed.provider.clone(), fixed.id.clone(), EffortLevel::High);
    *ports.models.lock() = vec![fixed];
    ports.settings.lock().generation.chat = Some(saved);
}

fn open_defaults(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.render_frame(cx);
    let bounds = window
        .find_by_label("Toggle Model defaults submenu")
        .bounds();
    let point = point(px(80.), bounds.center().y);
    window.pointer_move(point, None, cx);
    window.pointer_down(point, MouseButton::Left, cx);
    window.pointer_up(point, MouseButton::Left, cx);
    window.render_frame(cx);
}

const CHAT: &str = "Chat effort: High (unavailable)";
const PROJECT: &str = "Project effort: High (unavailable)";

fn show_stale_effort(label: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.activate_window();
    for _ in 0..26 {
        window.press("tab", cx);
        if window.find_by_label(label).focused() == Some(true) {
            window.press("enter", cx);
            return;
        }
    }
    panic!("The unavailable effort needs a keyboard path to recovery");
}

fn choose_none(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.press("up", cx);
    window.press("enter", cx);
}

#[test]
#[ignore = "Exports stale effort recovery in Model defaults in both themes"]
fn export_effort_settings_previews() {
    for (theme, name, explicit) in [
        (AppearanceMode::Light, "light", true),
        (AppearanceMode::Light, "compact", true),
        (AppearanceMode::Dark, "dark", false),
    ] {
        let (mut cx, main, view) = preview_with(theme, (900., 760.), false, |ports| {
            fixed_model(ports, explicit);
        });
        let settings = open_appearance(&mut cx, main, &view);
        cx.run_until_parked();
        cx.update_window(settings.into(), |_, w, cx| {
            if name == "compact" {
                w.resize(size(px(640.), px(480.)));
                w.bounds_changed(cx);
            }
            open_defaults(w, cx);
        })
        .unwrap();
        save(&mut cx, settings, &format!("{name}-stale-effort"));
        cx.update_window(settings.into(), |_, w, cx| show_stale_effort(CHAT, w, cx))
            .unwrap();
        save(&mut cx, settings, &format!("{name}-effort-recovery"));
        cx.update_window(settings.into(), |_, w, cx| choose_none(w, cx))
            .unwrap();
        save(&mut cx, settings, &format!("{name}-effort-corrected"));
    }
}

#[gpui_kit::test]
fn unavailable_saved_effort_can_be_cleared_by_keyboard_when_only_none_remains(
    cx: &mut TestAppContext,
) {
    check_saved_effort(cx, false);
}

#[gpui_kit::test]
fn unavailable_saved_effort_can_be_cleared_for_projects_with_explicit_none(
    cx: &mut TestAppContext,
) {
    check_saved_effort(cx, true);
}

fn check_saved_effort(cx: &mut TestAppContext, explicit: bool) {
    let ports = super::super::super::temporary::connected();
    fixed_model(&ports, explicit);
    {
        let mut saved = ports.settings.lock();
        saved.generation.work = saved.generation.chat.clone();
    }
    let (label, remaining) = if explicit {
        (PROJECT, CHAT)
    } else {
        (CHAT, PROJECT)
    };
    let (main, view) = super::super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let settings = open_appearance(cx, main, &view);
    let mut visual = VisualTestContext::from_window(settings.into(), cx);
    visual.run_until_parked();
    visual.update(open_defaults);
    visual.run_until_parked();
    visual.update(|w, cx| show_stale_effort(label, w, cx));
    visual.run_until_parked();
    visual.update(choose_none);
    visual.run_until_parked();
    visual.update(|w, cx| {
        assert!(w.focused(cx).is_some());
        w.press("tab", cx);
    });
    visual.run_until_parked();
    visual.update(|w, _| assert_eq!(w.find_by_label("Search...").focused(), Some(true)));
    visual.update(|w, cx| {
        assert!(w.try_find_by_label(label).is_none());
        assert!(w.try_find_by_label("Chat effort: None").is_none());
        assert!(w.try_find_by_label("Project effort: None").is_none());
        w.find_by_label(remaining);
        let active = crate::settings::generation(cx);
        let (scope, other) = if explicit {
            (active.work, active.chat)
        } else {
            (active.chat, active.work)
        };
        assert_eq!(scope.unwrap().effort, EffortLevel::None);
        assert_eq!(other.unwrap().effort, EffortLevel::High);
    });
    let saved = ports
        .saved_settings
        .lock()
        .last()
        .unwrap()
        .generation
        .clone();
    let corrected = if explicit {
        saved.work.as_ref()
    } else {
        saved.chat.as_ref()
    }
    .unwrap();
    assert_eq!(corrected.model, ModelId::new("local"));
    assert_eq!(corrected.effort, EffortLevel::None);
    visual.update(|w, _| w.remove_window());
    cx.run_until_parked();
    let reopened = open_appearance(cx, main, &view);
    let mut visual = VisualTestContext::from_window(reopened.into(), cx);
    visual.run_until_parked();
    visual.update(open_defaults);
    visual.run_until_parked();
    visual.update(|w, cx| {
        assert_eq!(crate::settings::generation(cx), saved);
        assert!(w.try_find_by_label(label).is_none());
        assert!(w.try_find_by_label("Chat effort: None").is_none());
        assert!(w.try_find_by_label("Project effort: None").is_none());
        w.find_by_label(remaining);
    });
}
