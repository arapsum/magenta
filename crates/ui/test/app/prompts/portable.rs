use std::{fs, path::Path};

use magenta_application::{read_prompt_library, save_prompt_library};

use super::*;

fn choose_import(cx: &TestAppContext, visual: &mut VisualTestContext, path: &Path) {
    click(visual, "library-import-json");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files);
        assert!(!options.directories && !options.multiple);
        Some(vec![path.to_owned()])
    });
    visual.run_until_parked();
}

#[gpui_kit::test]
fn portable_import_previews_current_entries_and_requires_confirmation_on_a_narrow_screen(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let saved = [
        template("Keep", "Saved text"),
        template("Unchanged", "Same"),
    ];
    ports.prompts.lock().extend(saved.clone());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("incoming.json");
    let imported = template("Fresh", "  Summarize {{topic}}.\n");
    save_prompt_library(
        &path,
        &[
            template("KEEP", "Conflicting text"),
            saved[1].clone(),
            imported.clone(),
        ],
    )
    .unwrap();
    let (mut visual, view) = fixture(cx, &ports, 380.);
    visual.simulate_input("Private unsent draft");
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-import-json");
    cx.simulate_path_prompt_response(|_| None);
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-search").is_some());
    assert_eq!(*ports.prompts.lock(), saved);

    choose_import(cx, &mut visual, &path);
    assert!(visual.debug_bounds("library-import-review").is_some());
    click(&mut visual, "library-import-entry-2");
    assert!(visual.debug_bounds("library-import-body").is_some());
    assert_eq!(*ports.prompts.lock(), saved);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-search").is_some());
    assert_eq!(*ports.prompts.lock(), saved);

    choose_import(cx, &mut visual, &path);
    visual.simulate_keystrokes(CONFIRM);
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-notice").is_some());
    assert_eq!(
        *ports.prompts.lock(),
        [saved[0].clone(), saved[1].clone(), imported]
    );
    click(&mut visual, "library-close");
    assert_eq!(draft(&view, cx), "Private unsent draft");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn portable_import_can_recover_from_invalid_files_stale_edits_and_write_errors(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let initial = template("Existing", "Before review");
    ports.prompts.lock().push(initial);
    let dir = tempfile::tempdir().unwrap();
    let malformed = dir.path().join("broken.json");
    fs::write(&malformed, "invalid JSON").unwrap();
    let valid = dir.path().join("portable.json");
    let fresh = template("Fresh", "Add this");
    save_prompt_library(&valid, &[template("New", "Incoming"), fresh.clone()]).unwrap();

    let (mut visual, _) = fixture(cx, &ports, 580.);
    visual.simulate_keystrokes(OPEN);
    choose_import(cx, &mut visual, &malformed);
    assert!(visual.debug_bounds("library-error").is_some());
    assert!(visual.debug_bounds("library-search").is_some());

    choose_import(cx, &mut visual, &valid);
    let changed = template("Existing", "Edited elsewhere");
    let colliding = template("New", "Also saved elsewhere");
    *ports.prompts.lock() = vec![changed.clone(), colliding.clone()];
    click(&mut visual, "library-confirm-import");
    assert!(visual.debug_bounds("library-import-refresh").is_some());
    assert_eq!(*ports.prompts.lock(), [changed.clone(), colliding.clone()]);
    click(&mut visual, "library-import-refresh");
    assert!(visual.debug_bounds("library-confirm-import").is_some());
    assert_eq!(*ports.prompts.lock(), [changed.clone(), colliding.clone()]);

    ports.fail_prompt_save.store(true, Ordering::SeqCst);
    click(&mut visual, "library-confirm-import");
    assert!(visual.debug_bounds("library-error").is_some());
    assert!(visual.debug_bounds("library-import-review").is_some());
    ports.fail_prompt_save.store(false, Ordering::SeqCst);
    click(&mut visual, "library-confirm-import");
    assert_eq!(*ports.prompts.lock(), [changed, colliding, fresh]);
}

#[gpui_kit::test]
fn portable_export_saves_original_templates_without_filled_text_and_preserves_collisions(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let saved = [template("Brief", "Explain {{topic}}.")];
    ports.prompts.lock().extend(saved.clone());
    let dir = tempfile::tempdir().unwrap();
    let existing = dir.path().join("existing.json");
    fs::write(&existing, "original file").unwrap();
    let fresh = dir.path().join("library.json");

    let (mut visual, _) = fixture(cx, &ports, 480.);
    visual.simulate_input("Private composer draft");
    visual.simulate_keystrokes(OPEN);
    click(&mut visual, "library-row-0");
    visual.simulate_input("Private variable value");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "library-export-json");
    cx.simulate_new_path_selection(|_| None);
    visual.run_until_parked();
    assert!(!fresh.exists());
    click(&mut visual, "library-export-json");
    cx.simulate_new_path_selection(|_| Some(existing.clone()));
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-error").is_some());
    assert_eq!(fs::read_to_string(existing).unwrap(), "original file");
    click(&mut visual, "library-export-json");
    cx.simulate_new_path_selection(|_| Some(fresh.clone()));
    visual.run_until_parked();
    assert!(visual.debug_bounds("library-notice").is_some());
    assert_eq!(read_prompt_library(&fresh).unwrap(), saved);
    let file = fs::read_to_string(fresh).unwrap();
    assert!(!file.contains("Private"));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
