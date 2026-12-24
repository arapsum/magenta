use super::{Next, Queue, TestOutcome, delivery};
use magenta_core::{
    WorktreeCreation, WorktreeHead,
    task_queue::{Change, Claim, Definition, Review, TestResult},
};

fn item(prerequisites: &[u64]) -> Change {
    Change::Add(Definition {
        title: "Test the API".into(),
        instructions: "Check the error response".into(),
        prerequisites: prerequisites.iter().copied().collect(),
    })
}

#[test]
fn kanban_counts_only_waiting_dependencies_as_blocked() {
    let mut queue = Queue::default();
    queue.apply(item(&[])).unwrap();
    queue.apply(item(&[1])).unwrap();
    queue.apply(item(&[1, 2])).unwrap();
    assert_eq!(
        delivery(&queue),
        ("0 of 3 integrated".into(), Some(Next::Blocked(2)))
    );
}

#[test]
fn kanban_approval_and_passing_tests_are_distinct_from_verified_delivery() {
    let mut queue = Queue::default();
    assert_eq!(delivery(&queue), ("Plan approved".into(), None));
    queue.apply(item(&[])).unwrap();
    assert_eq!(delivery(&queue).1, Some(Next::Ready));
    let target = WorktreeHead {
        branch: Some("main".into()),
        oid: "a".repeat(40),
    };
    let claim = Claim {
        claimant: "Robin".into(),
        claimed_at_ms: 1,
        worktree: WorktreeCreation {
            root: std::env::temp_dir().join("project"),
            branch: "magenta/build".into(),
            destination: std::env::temp_dir().join("build"),
            head: target.clone(),
        },
    };
    let version = |q: &Queue| q.item(1).unwrap().version();
    queue.apply(Change::Claim(version(&queue), claim)).unwrap();
    assert_eq!(delivery(&queue).1, Some(Next::Provisioning));
    queue.apply(Change::WorktreeReady(version(&queue))).unwrap();
    assert_eq!(delivery(&queue).1, Some(Next::Building));
    queue
        .apply(Change::Submit(
            version(&queue),
            Review {
                tip: "b".repeat(40),
                paths: ["api.rs".into()].into(),
                test: None,
            },
        ))
        .unwrap();
    assert_eq!(delivery(&queue).1, Some(Next::Review));
    for (outcome, note) in [
        (TestOutcome::Failed, Next::TestsFailed),
        (TestOutcome::Passed, Next::Review),
    ] {
        queue
            .apply(Change::RecordTest(
                version(&queue),
                TestResult {
                    command: "cargo test".into(),
                    outcome,
                    notes: String::new(),
                },
            ))
            .unwrap();
        assert_eq!(delivery(&queue).1, Some(note));
    }
    queue
        .apply(Change::Approve(version(&queue), target))
        .unwrap();
    assert_eq!(
        delivery(&queue),
        ("0 of 1 integrated".into(), Some(Next::Verify))
    );
    queue
        .apply(Change::Integrate(version(&queue), "c".repeat(40)))
        .unwrap();
    assert_eq!(delivery(&queue), ("All integrated".into(), None));
    queue.apply(item(&[1])).unwrap();
    assert_eq!(
        delivery(&queue),
        ("1 of 2 integrated".into(), Some(Next::Ready))
    );
}
