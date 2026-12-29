//! Offscreen previews for the composer model picker.

use super::*;

pub(super) fn catalog() -> Vec<ModelDescriptor> {
    let selected = ModelDescriptor {
        display_name: "GPT-6.1 Terra".into(),
        description: Some("For multi-step work across code, research, and long documents.".into()),
        supported_efforts: EffortLevel::ALL.to_vec(),
        limits: GenerationLimits {
            context_window_tokens: 400_000,
            max_output_tokens: 128_000,
        },
        ..model("gpt-6.1-terra")
    };
    let mut models = vec![selected];
    models.extend(
        [
            ("gpt-6.1-terra-mini", "GPT-6.1 Terra Mini"),
            ("gpt-6.1-luna", "GPT-6.1 Luna"),
            ("gpt-6.1-luna-mini", "GPT-6.1 Luna Mini"),
            ("gpt-5.6", "GPT-5.6"),
            ("gpt-5.5", "GPT-5.5"),
            ("gpt-5.4", "GPT-5.4"),
            ("gpt-5.4-mini", "GPT-5.4 Mini"),
            ("gpt-5.4-nano", "GPT-5.4 Nano"),
        ]
        .into_iter()
        .map(|(id, display_name)| ModelDescriptor {
            display_name: display_name.to_owned(),
            ..model(id)
        }),
    );
    models
}

type PickerCase = (
    AppearanceMode,
    &'static str,
    (f32, f32),
    Option<&'static str>,
);

fn picker_cases() -> [PickerCase; 12] {
    [
        (AppearanceMode::Dark, "local", (1180., 800.), Some("local")),
        (
            AppearanceMode::Light,
            "local-small",
            (374., 480.),
            Some("local"),
        ),
        (AppearanceMode::Dark, "dark", (1180., 800.), None),
        (AppearanceMode::Light, "light", (1180., 800.), Some("terra")),
        (AppearanceMode::Light, "automatic", (374., 560.), None),
        (
            AppearanceMode::Dark,
            "automatic-empty",
            (374., 480.),
            Some("nebula"),
        ),
        (AppearanceMode::Dark, "compact", (374., 560.), Some("terra")),
        (
            AppearanceMode::Light,
            "short-draft",
            (374., 480.),
            Some("terra"),
        ),
        (
            AppearanceMode::Light,
            "edge-519",
            (374., 519.),
            Some("terra"),
        ),
        (
            AppearanceMode::Light,
            "edge-520",
            (374., 520.),
            Some("terra"),
        ),
        (AppearanceMode::Light, "short", (374., 480.), Some("terra")),
        (AppearanceMode::Dark, "empty", (900., 680.), Some("nebula")),
    ]
}

#[test]
#[ignore = "Exports model search and catalog details with the native GPU renderer"]
fn export_picker_previews() {
    for (appearance, name, viewport, query) in picker_cases() {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        cx.update_window(handle.into(), |_, window, cx| {
            let composer = view.read(cx).tab.composer.clone();
            composer.update(cx, |composer, cx| {
                let mut models = catalog();
                if name.starts_with("local") {
                    models.push(ModelDescriptor {
                        display_name: "Local model".into(),
                        default_effort: EffortLevel::None,
                        supported_efforts: vec![EffortLevel::None],
                        ..model("local")
                    });
                }
                let selected = models[0].clone();
                composer.set_models(models, cx);
                if name.starts_with("automatic") {
                    composer.select_automatic(cx);
                } else {
                    composer.select_model(selected, cx);
                }
                composer.set_thread_active(true, cx);
                if name == "short-draft" || name.starts_with("edge-") {
                    composer.insert_prompt("Keep my draft visible", window, cx);
                }
                composer.focus_model_selector(window, cx);
            });
            window.press("enter", cx);
        })
        .unwrap();
        if let Some(query) = query {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| window.input(query, cx))
                .unwrap();
        }
        if name.starts_with("local") {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, w, cx| w.press("enter", cx))
                .unwrap();
        }
        save(&mut cx, handle, &format!("{name}-model-picker"));
        if name == "short-draft" || name.starts_with("edge-") {
            cx.update_window(handle.into(), |_, w, cx| w.click("effort-high", cx))
                .unwrap();
            save(&mut cx, handle, &format!("{name}-effort"));
            if name != "short-draft" {
                continue;
            }
            for level in [EffortLevel::Medium, EffortLevel::None] {
                let mut models = catalog();
                models[0].default_effort = level.clone();
                models[0].supported_efforts = vec![level.clone()];
                let composer = view.read_with(&cx, |m, _| m.tab.composer.clone());
                composer.update(&mut cx, |composer, cx| composer.set_models(models, cx));
                save(
                    &mut cx,
                    handle,
                    &format!("refreshed-{}", level.wire_value()),
                );
            }
        }
        if name == "compact" {
            for (key, label) in [("down", "highlight"), ("enter", "selection")] {
                cx.update_window(handle.into(), |_, w, cx| w.press(key, cx))
                    .unwrap();
                save(&mut cx, handle, &format!("compact-model-{label}"));
            }
        }
    }
}
