use super::*;
use std::path::Path;

use gpui_kit::{Modifiers, VisualTestContext, px};
use magenta_core::{ProjectInstructionStore, StorageError, StorageErrorKind};
use parking_lot::Mutex;

#[derive(Default)]
struct Store(Mutex<HashMap<std::path::PathBuf, String>>);

impl ProjectInstructionStore for Store {
    fn load_instructions(&self, root: &Path) -> Result<String, StorageError> {
        Ok(self.0.lock().get(root).cloned().unwrap_or_default())
    }

    fn save_instructions(
        &self,
        root: &Path,
        expected: &str,
        text: &str,
    ) -> Result<(), StorageError> {
        let mut values = self.0.lock();
        if values.get(root).map_or("", String::as_str) != expected {
            return Err(StorageError::new(
                StorageErrorKind::Conflict,
                std::io::Error::other("stale"),
            ));
        }
        values.insert(root.to_owned(), text.into());
        drop(values);
        Ok(())
    }
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    visual.run_until_parked();
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn project_defaults_one_turn_overrides_and_folder_switches_are_isolated(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let store = Arc::new(Store::default());
    let first = std::env::temp_dir().join("first");
    let second = std::env::temp_dir().join("second");
    let window = cx.open_window(size(px(760.), px(670.)), PromptComposer::new);
    window
        .update(cx, |composer, _, cx| {
            composer.set_models(vec![model("one", EffortLevel::Medium)], cx);
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_instruction_store(Some(store.clone()));
            composer.set_workspace(Some(first.clone()), cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "project-instructions");
    click(&mut visual, "instructions-editor");
    visual.simulate_input("Use examples");
    click(&mut visual, "instructions-save");
    assert_eq!(store.load_instructions(&first).unwrap(), "Use examples");

    click(&mut visual, "project-instructions");
    click(&mut visual, "instructions-skip");
    window
        .update(&mut visual, |composer, window, cx| {
            composer.prepare_continuation("Explain", window, cx);
            let request = composer.request(cx).unwrap();
            assert!(request.project_instructions.is_none());
            composer.clear_submitted(&request, window, cx);
            assert_eq!(composer.project_instructions(), Some("Use examples"));
        })
        .unwrap();
    click(&mut visual, "project-instructions");
    click(&mut visual, "instructions-editor");
    #[cfg(target_os = "macos")]
    visual.simulate_keystrokes("cmd-a");
    #[cfg(not(target_os = "macos"))]
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("Be brief");
    click(&mut visual, "instructions-once");
    window
        .update(&mut visual, |composer, window, cx| {
            composer.prepare_continuation("Question", window, cx);
            let request = composer.request(cx).unwrap();
            assert_eq!(request.project_instructions.as_deref(), Some("Be brief"));
            assert_eq!(store.load_instructions(&first).unwrap(), "Use examples");
            composer.prepare_model_retry(magenta_core::MessageId(21), window, cx);
            assert!(composer.project_instructions().is_none());
            composer.set_workspace(Some(second.clone()), cx);
            assert!(composer.project_instructions().is_none());
        })
        .unwrap();
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert!(composer.project_instructions().is_none());
            composer.set_workspace(Some(first.clone()), cx);
        })
        .unwrap();
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.project_instructions(), Some("Use examples"));
            composer.set_workspace(None, cx);
            assert!(composer.project_instructions().is_none());
        })
        .unwrap();
}

#[gpui_kit::test]
fn stale_editor_keeps_edits_and_requires_a_choice_before_sending(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let store = Arc::new(Store::default());
    let root = std::env::temp_dir().join("shared");
    let window = cx.open_window(size(px(760.), px(670.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![model("one", EffortLevel::Medium)], cx);
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_instruction_store(Some(store.clone()));
            composer.set_workspace(Some(root.clone()), cx);
            composer.prepare_continuation("Describe", window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "project-instructions");
    click(&mut visual, "instructions-editor");
    visual.simulate_input("My edits");
    store
        .save_instructions(&root, "", "Updated in another tab")
        .unwrap();
    click(&mut visual, "instructions-save");
    assert!(visual.debug_bounds("instructions-error").is_some());
    window
        .update(&mut visual, |composer, _, cx| {
            assert!(composer.request(cx).is_none());
            assert_eq!(
                composer
                    .instructions
                    .editor
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .value(),
                "My edits"
            );
        })
        .unwrap();
    click(&mut visual, "instructions-reload");
    window
        .update(&mut visual, |composer, _, cx| {
            let request = composer.request(cx).unwrap();
            assert_eq!(
                request.project_instructions.as_deref(),
                Some("Updated in another tab")
            );
        })
        .unwrap();
}
