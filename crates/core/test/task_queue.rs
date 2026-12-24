use super::*;

fn definition(title: &str, prerequisites: &[u64]) -> Definition {
    Definition {
        title: title.to_owned(),
        instructions: "Verify the acceptance checks.".into(),
        prerequisites: prerequisites.iter().copied().collect(),
    }
}

fn version(queue: &Queue, id: u64) -> ItemVersion {
    queue.item(id).unwrap().version()
}

fn claim(id: u64, claimant: &str) -> Claim {
    #[cfg(windows)]
    let prefix = "C:/test/";
    #[cfg(not(windows))]
    let prefix = "/test/";
    Claim {
        claimant: claimant.to_owned(),
        claimed_at_ms: 5,
        worktree: WorktreeCreation {
            root: format!("{prefix}project").into(),
            branch: format!("magenta/task-{id}"),
            destination: format!("{prefix}build-{id}").into(),
            head: WorktreeHead {
                branch: Some("main".into()),
                oid: "a".repeat(40),
            },
        },
    }
}

#[test]
fn task_queue_rejects_cycles_and_restores_the_previous_definition() {
    let mut queue = Queue::default();
    queue.apply(Change::Add(definition("API", &[]))).unwrap();
    queue.apply(Change::Add(definition("UI", &[1]))).unwrap();
    queue.apply(Change::Add(definition("Tests", &[2]))).unwrap();
    let previous = queue.clone();
    assert_eq!(
        queue.apply(Change::Edit(version(&queue, 1), definition("API", &[3]))),
        Err(QueueError::Cycle)
    );
    assert_eq!(queue, previous);
    assert_eq!(
        queue.apply(Change::Add(definition("Self", &[4]))),
        Err(QueueError::Cycle)
    );
    assert_eq!(
        queue.apply(Change::Edit(version(&queue, 2), definition("UI", &[123]))),
        Err(QueueError::MissingPrerequisite)
    );
    assert_eq!(
        queue.apply(Change::Remove(version(&queue, 1))),
        Err(QueueError::InUse)
    );
    assert_eq!(queue, previous);
    queue.validate().unwrap();
}

#[test]
fn task_queue_reclaim_invalidates_the_previous_claim() {
    let mut queue = Queue::default();
    queue.apply(Change::Add(definition("API", &[]))).unwrap();
    let initial = version(&queue, 1);
    queue
        .apply(Change::Claim(initial, claim(1, "Morgan")))
        .unwrap();
    assert_eq!(
        queue.apply(Change::Claim(initial, claim(2, "Billie"))),
        Err(QueueError::Conflict)
    );
    let first = version(&queue, 1);
    assert!(!queue.can_delete());
    queue.apply(Change::Reclaim(first)).unwrap();
    assert!(queue.can_delete());
    queue
        .apply(Change::Claim(version(&queue, 1), claim(2, "Billie")))
        .unwrap();
    assert_eq!(
        queue.apply(Change::WorktreeReady(first)),
        Err(QueueError::Conflict)
    );
    assert_eq!(
        queue.item(1).unwrap().state().claim().unwrap().claimant,
        "Billie"
    );
    let saved = serde_json::to_vec(&queue).unwrap();
    let reloaded: Queue = serde_json::from_slice(&saved).unwrap();
    reloaded.validate().unwrap();
    assert_eq!(queue, reloaded);
}

#[test]
fn task_queue_only_releases_dependencies_after_approved_passing_integration() {
    let mut queue = Queue::default();
    queue.apply(Change::Add(definition("API", &[]))).unwrap();
    queue.apply(Change::Add(definition("UI", &[1]))).unwrap();
    let blocked = Change::Claim(version(&queue, 2), claim(2, "Billie"));
    assert_eq!(queue.apply(blocked.clone()), Err(QueueError::Blocked));
    let work = claim(1, "Morgan");
    let target = work.worktree.head.clone();
    queue
        .apply(Change::Claim(version(&queue, 1), work))
        .unwrap();
    queue
        .apply(Change::WorktreeReady(version(&queue, 1)))
        .unwrap();
    queue
        .apply(Change::Submit(
            version(&queue, 1),
            Review {
                tip: "b".repeat(40),
                paths: BTreeSet::from([PathBuf::from("api.rs")]),
                test: None,
            },
        ))
        .unwrap();
    assert_eq!(
        queue.apply(Change::Integrate(version(&queue, 1), "d".repeat(40))),
        Err(QueueError::Conflict)
    );
    for outcome in [TestOutcome::Failed, TestOutcome::Passed] {
        assert_eq!(
            queue.apply(Change::Approve(version(&queue, 1), target.clone())),
            Err(QueueError::TestsRequired)
        );
        queue
            .apply(Change::RecordTest(
                version(&queue, 1),
                TestResult {
                    command: "cargo test".into(),
                    outcome,
                    notes: String::new(),
                },
            ))
            .unwrap();
    }
    queue
        .apply(Change::Approve(version(&queue, 1), target))
        .unwrap();
    assert_eq!(queue.apply(blocked.clone()), Err(QueueError::Blocked));
    queue
        .apply(Change::Integrate(version(&queue, 1), "d".repeat(40)))
        .unwrap();
    queue.apply(blocked).unwrap();
    queue.validate().unwrap();
}
