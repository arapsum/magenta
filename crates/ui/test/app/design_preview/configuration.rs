//! Exercise the embedded routes in the actual desktop renderer.
use super::*;

#[test]
#[ignore = "Exports Configuration in light, dark, compact and wide windows"]
fn export_configuration_previews() {
    for (appearance, theme) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        for (size, label) in [((360., 700.), "compact"), ((1280., 840.), "wide")] {
            let (mut cx, handle, view) = preview(appearance.clone(), size, false);
            cx.update(|cx| crate::settings::update(|s| s.reduce_motion = true, cx));
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| {
                    main.open_configuration(w, cx);
                    main.configuration.as_mut().unwrap().use_sample_programs();
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{theme}-{label}-config"));
            if label == "compact" {
                cx.update_window(handle.into(), |_, w, cx| {
                    w.click(("config-agent", 0_usize), cx);
                })
                .unwrap();
                save(&mut cx, handle, &format!("{theme}-{label}-details"));
            }
            for (id, name) in [
                ("config-providers", "providers"),
                ("config-prompts", "prompts"),
            ] {
                cx.update_window(handle.into(), |_, w, cx| w.click(id, cx))
                    .unwrap();
                save(&mut cx, handle, &format!("{theme}-{label}-{name}"));
            }
        }
    }
}
