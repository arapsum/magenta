use super::*;
use magenta_core::{
    EffortLevel, GenerationConfig, ModelId, ProviderId,
    project_tasks::{Contribution, Stage, Step},
};

fn output(text: &str) -> Contribution {
    Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("provider"),
            ModelId::new("model"),
            EffortLevel::High,
        ),
        text: text.to_owned(),
    }
}

#[test]
fn project_tasks_preserve_the_review_trail_and_reject_stale_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private/tasks.json");
    let project = dir.path().join("one/service");
    let other = dir.path().join("two/service");
    let store = JsonTaskStore::new(path.clone());
    let write = |change| store.update(&project, change);
    assert_eq!(
        write(Change::Create("   ".into())),
        Err(BoardError::InvalidInput)
    );
    let board = write(Change::Create("Test API".into())).unwrap();
    let first = board.tasks()[0].version();
    assert_eq!(
        write(Change::Append(first, Step::Approve)),
        Err(BoardError::Conflict)
    );
    let board = write(Change::Append(first, Step::Plan(output("Plan A")))).unwrap();
    let plan = board.tasks()[0].version();
    assert_eq!(write(Change::Delete(first)), Err(BoardError::Conflict));
    assert_eq!(
        write(Change::Append(plan, Step::Approve)),
        Err(BoardError::Conflict)
    );
    assert_eq!(store.load(&other).unwrap(), TaskBoard::default());
    store
        .update(&other, Change::Create("Separate task".into()))
        .unwrap();
    let board = write(Change::Append(plan, Step::Review(output("Add tests")))).unwrap();
    let decision = board.tasks()[0].version();
    assert_eq!(
        write(Change::Append(
            decision,
            Step::RequestChanges(String::new())
        )),
        Err(BoardError::InvalidInput)
    );
    let mut board = board;
    for step in [
        Step::RequestChanges("Cover errors".into()),
        Step::Plan(output("Plan B")),
        Step::Review(output("Ready")),
    ] {
        board = write(Change::Append(board.tasks()[0].version(), step)).unwrap();
    }
    assert_eq!(
        write(Change::Append(decision, Step::Approve)),
        Err(BoardError::Conflict)
    );
    let board = write(Change::Append(board.tasks()[0].version(), Step::Approve)).unwrap();
    let task = &board.tasks()[0];
    assert_eq!(task.stage(), Stage::Approved);
    assert_eq!(task.steps().len(), 6);
    assert_eq!(JsonTaskStore::new(path).load(&project).unwrap(), board);
    assert_eq!(
        write(Change::Append(task.version(), Step::Plan(output("Late")))),
        Err(BoardError::Conflict)
    );
    assert_eq!(write(Change::Delete(task.version())).unwrap().tasks(), []);
    let replacement = write(Change::Create("New".into())).unwrap();
    assert_ne!(first, replacement.tasks()[0].version());
    assert_eq!(
        store.load(&other).unwrap().tasks()[0].brief(),
        "Separate task"
    );
}

#[test]
fn project_tasks_never_replace_incompatible_or_invalid_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tasks.json");
    let store = JsonTaskStore::new(path.clone());
    for json in [
        r#"{"version":2,"projects":{}}"#,
        r#"{"version":1,"projects":{"/tmp":{"last_id":1,"tasks":[{"id":1,"brief":"brief","steps":["Approve"]}]}}}"#,
    ] {
        fs::write(&path, json).unwrap();
        assert_eq!(
            store.update(dir.path(), Change::Create("Plan".into())),
            Err(BoardError::InvalidData)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), json);
    }
}

#[test]
fn handoff_upgrades_legacy_ids_once_before_any_export() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tasks.json");
    let project = dir.path().join("old");
    fs::write(&path, serde_json::json!({
        "version": 1,
        "projects": {
            (project.to_str().unwrap()): {"last_id": 1, "tasks": [{"id": 1,"brief":"Resume","steps":[]}]}
        }
    }).to_string()).unwrap();
    let load = || JsonTaskStore::new(path.clone()).load(&project).unwrap();
    let first = load();
    let id = first.tasks()[0].portable_id();
    assert_eq!(id.len(), 32);
    assert!(fs::read_to_string(&path).unwrap().contains(id));
    assert_eq!(first, load());
}
