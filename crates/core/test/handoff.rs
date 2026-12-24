use super::*;
use crate::project_tasks::Change;

fn source(brief: &str) -> TaskBoard {
    let mut board = TaskBoard::default();
    board.apply(Change::Create(brief.to_owned())).unwrap();
    board
}

fn append(board: &mut TaskBoard, step: Step) {
    board
        .apply(Change::Append(board.tasks()[0].version(), step))
        .unwrap();
}

fn output(text: &str) -> Contribution {
    Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("private-provider"),
            ModelId::new("secret-model"),
            EffortLevel::High,
        ),
        text: text.to_owned(),
    }
}

fn packet(board: &TaskBoard) -> Packet {
    Packet::from_task(&board.tasks()[0]).unwrap()
}

#[test]
fn handoff_keeps_text_and_identity_but_requires_a_new_local_decision() {
    let mut sender = source("Make an API");
    append(&mut sender, Step::Plan(output("Add CRUD")));
    append(&mut sender, Step::Review(output("Check missing IDs")));
    let before = packet(&sender);
    append(&mut sender, Step::Approve);
    let text = packet(&sender).encode().unwrap();
    assert_eq!(Packet::parse(&text).unwrap(), before);
    for field in [
        "Approve",
        "private-provider",
        "secret-model",
        "queue",
        "High",
    ] {
        assert!(!text.contains(field));
    }
    let mut local = source("Unrelated");
    local.apply(Change::Import(None, before.clone())).unwrap();
    local.validate().unwrap();
    let task = &local.tasks()[1];
    assert_eq!(task.stage(), Stage::NeedsDecision);
    assert_eq!(task.id(), 2);
    assert_eq!(Packet::from_task(task).unwrap(), before);
    assert_eq!(before.preview(&local), Err(BoardError::RevisionConflict));
}

#[test]
fn handoff_appends_only_the_previewed_extension_of_a_matching_history() {
    let mut sender = source("API");
    let initial = packet(&sender);
    let mut local = TaskBoard::default();
    local.apply(Change::Import(None, initial.clone())).unwrap();
    append(&mut sender, Step::Plan(output("First")));
    let plan = packet(&sender);
    let expected = plan.preview(&local).unwrap();
    append(&mut sender, Step::Review(output("Second")));
    let next = packet(&sender);
    assert_ne!(next.revision_id(), plan.revision_id());
    assert_eq!(next.task_id(), initial.task_id());
    let mut fork = local.clone();
    append(&mut fork, Step::Plan(output("Other")));
    assert_eq!(next.preview(&fork), Err(BoardError::RevisionConflict));
    local.apply(Change::Import(expected, plan)).unwrap();
    assert_eq!(
        local.apply(Change::Import(expected, next.clone())),
        Err(BoardError::Conflict)
    );
    assert_eq!(local.tasks()[0].steps().len(), 1);
    local
        .apply(Change::Import(next.preview(&local).unwrap(), next))
        .unwrap();
    assert_eq!(packet(&local), packet(&sender));
    assert_eq!(initial.preview(&local), Err(BoardError::RevisionConflict));
    append(&mut local, Step::Approve);
    append(&mut sender, Step::RequestChanges("Retry".into()));
    append(&mut sender, Step::Plan(output("Revised")));
    assert_eq!(
        packet(&sender).preview(&local),
        Err(BoardError::RevisionConflict)
    );
}

#[test]
fn handoff_rejects_tampering_unknown_fields_and_invalid_history() {
    let packet = packet(&source("API"));
    let text = packet.encode().unwrap();
    for bad in [
        text.replace("API", "changed"),
        text.replacen('{', r#"{"permissions":"all","#, 1),
        " ".repeat(LIMIT + 1),
    ] {
        assert_eq!(Packet::parse(&bad), Err(BoardError::InvalidPacket));
    }
    let mut wire = packet.0;
    wire.entries.push(Entry::Review("no plan".into()));
    wire.revision_id = wire.revision().unwrap();
    assert_eq!(wire.checked(), Err(BoardError::InvalidPacket));
}

#[test]
fn handoff_blocks_common_local_paths_and_secrets_in_all_steps() {
    assert!(!sensitive(
        "Review task-dependencies in src/lib.rs and /api/tasks"
    ));
    for private in [
        "/home/user/file",
        "Open `/home/user/private.txt`",
        r#"{"path":"/workspace/internal/data"}"#,
        r#"{"api_key":"not-for-sharing"}"#,
        "sk-example-012345",
        r"C:\Users\alice\file",
        "token=not-for-sharing",
        "Bearer private",
        "file:///work",
        "https://user:pwd@example.com",
    ] {
        assert_eq!(
            Packet::from_task(&source(private).tasks()[0]),
            Err(BoardError::Sensitive)
        );
        let mut board = source("Check src/lib.rs and /api/tasks");
        append(&mut board, Step::Plan(output(private)));
        assert_eq!(
            Packet::from_task(&board.tasks()[0]),
            Err(BoardError::Sensitive)
        );
    }
}
