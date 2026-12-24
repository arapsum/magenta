use super::*;
use magenta_core::{
    EffortLevel, GenerationConfig, ModelId, ProviderId,
    project_tasks::{Change, TaskBoard},
};

fn output(text: &str) -> Contribution {
    Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("private-provider"),
            ModelId::new("private-model"),
            EffortLevel::Medium,
        ),
        text: text.into(),
    }
}

#[test]
fn project_tasks_only_forward_material_for_the_current_assignment() {
    let mut board = TaskBoard::default();
    board
        .apply(Change::Create("A \"quoted\" brief".into()))
        .unwrap();
    let next = |board: &TaskBoard| {
        let input = assignment(&board.tasks()[0]).unwrap();
        assert!(!input.contains("private-"));
        serde_json::from_str::<serde_json::Value>(input.lines().last().unwrap()).unwrap()
    };
    let append = |board: &mut TaskBoard, step| {
        board
            .apply(Change::Append(board.tasks()[0].version(), step))
            .unwrap();
    };
    assert_eq!(
        next(&board),
        serde_json::json!({"brief":"A \"quoted\" brief"})
    );
    append(&mut board, Step::Plan(output("Version 1")));
    assert_eq!(next(&board)["plan"], "Version 1");
    append(&mut board, Step::Review(output("Critique 1")));
    assert!(assignment(&board.tasks()[0]).is_none());
    assert!(implementation_draft(&board.tasks()[0]).is_none());
    append(&mut board, Step::RequestChanges("More tests".into()));
    assert_eq!(next(&board)["previous_review"], "Critique 1");
    append(&mut board, Step::Plan(output("Version 2")));
    assert_eq!(next(&board)["owner_feedback"][0], "More tests");
    assert!(!handoff_markdown(&board.tasks()[0]).contains("Critique 1"));
    assert_eq!(next(&board)["plan"], "Version 2");
    assert!(next(&board).get("previous_review").is_none());
    append(&mut board, Step::Review(output("Critique 2")));
    append(&mut board, Step::Approve);
    assert!(assignment(&board.tasks()[0]).is_none());
    let draft = implementation_draft(&board.tasks()[0]).unwrap();
    assert!(draft.contains("Version 2") && draft.contains("More tests"));
    assert!(!draft.contains("Version 1") && !draft.contains("Critique"));
    let packet = handoff_markdown(&board.tasks()[0]);
    assert!(packet.contains("Critique 2") && packet.contains("Approved by owner"));
}
