use std::{fs, path::Path, process::Command};

use magenta_core::{
    AgentProvider, AgentProviderStream, AgentRequest, AgentResumeRequest, ConversationStore as _,
    EffortLevel, GenerationConfig, ModelId, ProviderId, RepositoryBranchDiff, WorkspaceAccess as _,
    WorkspaceOperation, WorkspaceSessionAccess as _,
    project_tasks::{Contribution, Step},
    task_queue::{Definition, QueueError, TestOutcome, TestResult},
};
use magenta_storage::{JsonTaskStore, TursoAgentDatabase, TursoAppStore};
use magenta_workspace::{AgentFsWorkspace, LocalRepository, LocalWorkspace};

use super::*;

struct Fixture {
    directory: tempfile::TempDir,
    root: PathBuf,
    workflow: TaskQueue,
    store: Arc<JsonTaskStore>,
}

impl Fixture {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap().join("repository");
        fs::create_dir(&root).unwrap();
        git(&root, &["init", "--template=", "-q", "-b", "main"]);
        git(&root, &["config", "user.name", "Magenta Test"]);
        git(&root, &["config", "user.email", "magenta@example.invalid"]);
        fs::write(root.join("api.txt"), "initial API\n").unwrap();
        fs::write(root.join("docs.txt"), "initial docs\n").unwrap();
        git(&root, &["add", "api.txt", "docs.txt"]);
        git(
            &root,
            &[
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "Initial snapshot",
            ],
        );
        let projects = Arc::new(TursoAppStore::new(directory.path().join("app.db")));
        projects.initialize().await.unwrap();
        let catalog = ProjectCatalog::new(projects, Arc::new(LocalWorkspace));
        catalog.add_canonical(root.clone()).await.unwrap();

        let store = Arc::new(JsonTaskStore::new(directory.path().join("tasks.json")));
        let mut board = store
            .update(&root, BoardChange::Create("Improve the service".into()))
            .unwrap();
        let contribution = |text: &str| Contribution {
            generation: GenerationConfig::new(
                ProviderId::new("provider"),
                ModelId::new("model"),
                EffortLevel::Medium,
            ),
            text: text.into(),
        };
        for step in [
            Step::Plan(contribution("Update the API and documentation.")),
            Step::Review(contribution("Cover invalid requests.")),
            Step::Approve,
        ] {
            board = store
                .update(&root, BoardChange::Append(board.tasks()[0].version(), step))
                .unwrap();
        }
        let workflow = TaskQueue::new(
            root.clone(),
            &board.tasks()[0],
            store.clone(),
            Arc::new(LocalRepository),
            catalog,
            None,
        );
        Self {
            directory,
            root,
            workflow,
            store,
        }
    }

    async fn add(&self, title: &str, prerequisites: &[u64]) -> ItemVersion {
        let board = self
            .workflow
            .edit(Change::Add(Definition {
                title: title.to_owned(),
                instructions: "Check invalid requests.".into(),
                prerequisites: prerequisites.iter().copied().collect(),
            }))
            .await
            .unwrap();
        board.tasks()[0].queue().items().last().unwrap().version()
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn version(board: &TaskBoard, id: u64) -> ItemVersion {
    board.tasks()[0].queue().item(id).unwrap().version()
}

async fn record_pass(workflow: &TaskQueue, item: ItemVersion, command: String) -> ItemVersion {
    let board = workflow
        .edit(Change::RecordTest(
            item,
            TestResult {
                command,
                outcome: TestOutcome::Passed,
                notes: "Coverage verified".into(),
            },
        ))
        .await
        .unwrap();
    version(&board, item.id)
}

#[test]
fn task_queue_serializes_claims_and_reopens_the_winning_checkout() {
    smol::block_on(async {
        let fixture = Fixture::new().await;
        let workflow = &fixture.workflow;
        let item = fixture.add("Update API", &[]).await;
        let first = workflow
            .prepare_claim(item, "Jamie".into(), None)
            .await
            .unwrap();
        let second = workflow
            .prepare_claim(item, "Robin".into(), None)
            .await
            .unwrap();
        let (one, two) =
            futures_util::join!(workflow.claim(item, first), workflow.claim(item, second));
        assert_ne!(one.is_ok(), two.is_ok());
        let winning = one.or(two).unwrap();
        let durable = fixture.store.load(&fixture.root).unwrap();
        assert_eq!(durable, winning);
        let (project, draft) = workflow
            .open_build(version(&durable, item.id))
            .await
            .unwrap();
        assert_ne!(project.root, fixture.root);
        let claim_version = version(&durable, item.id);
        assert_eq!(
            workflow.check_build_checkout(claim_version).await.unwrap(),
            project.root
        );
        assert!(draft.contains("Update API") && draft.contains("Check invalid requests."));
        assert!(project.root.join("api.txt").is_file());
        assert_eq!(
            LocalRepository
                .worktrees(fixture.root.clone())
                .await
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            fixture.store.update(
                &fixture.root,
                BoardChange::Delete(durable.tasks()[0].version())
            ),
            Err(BoardError::Queue(QueueError::ActiveClaims))
        );
        workflow.edit(Change::Reclaim(claim_version)).await.unwrap();
        assert!(matches!(
            workflow.check_build_checkout(claim_version).await,
            Err(Error::Stale)
        ));
    });
}

#[test]
fn task_queue_integrates_reviewed_worktrees_and_releases_dependents() {
    smol::block_on(async {
        let fixture = Fixture::new().await;
        let workflow = &fixture.workflow;
        let api = fixture.add("Update API", &[]).await;
        let docs = fixture.add("Update docs", &[]).await;
        let tests = fixture
            .add("Exercise API and docs", &[api.id, docs.id])
            .await;
        assert!(matches!(
            workflow.prepare_claim(tests, "Jamie".into(), None).await,
            Err(Error::Board(BoardError::Queue(QueueError::Blocked)))
        ));

        let mut reviews = Vec::new();
        for (item, path, contents) in [
            (api, "api.txt", "reviewed API\n"),
            (docs, "docs.txt", "reviewed docs\n"),
        ] {
            let claim = workflow
                .prepare_claim(item, "Jamie".into(), None)
                .await
                .unwrap();
            let checkout = claim.worktree.destination.clone();
            let board = workflow.claim(item, claim).await.unwrap();
            let claim_version = version(&board, item.id);
            fs::write(checkout.join(path), contents).unwrap();
            assert!(workflow.submit(claim_version).await.is_err());
            git(&checkout, &["add", path]);
            git(
                &checkout,
                &["-c", "commit.gpgsign=false", "commit", "-qm", "Build"],
            );
            let submitted = workflow.submit(claim_version).await.unwrap();
            let submitted = version(&submitted, item.id);
            let change = workflow.review_files(submitted).await.unwrap();
            assert_eq!(change.files.len(), 1);
            assert!(matches!(
                workflow.review_diff(submitted, change.files[0].clone()).await.unwrap(),
                RepositoryBranchDiff::Text(patch) if patch.contains(contents.trim())
            ));
            let target = workflow.review_target(submitted).await.unwrap();
            assert!(matches!(
                workflow.approve_and_apply(submitted, target).await,
                Err(Error::Board(BoardError::Queue(QueueError::TestsRequired)))
            ));
            assert_ne!(
                fs::read_to_string(fixture.root.join(path)).unwrap(),
                contents
            );
            let tested = record_pass(workflow, submitted, format!("Check {path}")).await;
            reviews.push((tested, path, contents));
        }

        for (item, path, contents) in reviews {
            let target = workflow.review_target(item).await.unwrap();
            let approved = workflow.approve_and_apply(item, target).await.unwrap();
            assert_eq!(
                fs::read_to_string(fixture.root.join(path)).unwrap(),
                contents
            );
            assert!(
                workflow
                    .finish_integration(version(&approved, item.id))
                    .await
                    .is_err()
            );
            git(&fixture.root, &["add", path]);
            git(
                &fixture.root,
                &[
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-qm",
                    "Integrate review",
                ],
            );
            let integrated = workflow
                .finish_integration(version(&approved, item.id))
                .await
                .unwrap();
            assert!(
                integrated.tasks()[0]
                    .queue()
                    .item(item.id)
                    .unwrap()
                    .state()
                    .is_integrated()
            );
        }
        assert!(
            workflow
                .prepare_claim(tests, "Robin".into(), None)
                .await
                .is_ok()
        );
    });
}

struct NoProviderCalls;

impl AgentProvider for NoProviderCalls {
    fn start(&self, _: AgentRequest) -> AgentProviderStream {
        panic!("building the queue must not start a provider")
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        panic!("building the queue must not resume a provider")
    }
}

#[test]
fn task_queue_waits_for_agentfs_review_in_the_claimed_checkout() {
    smol::block_on(async {
        let mut fixture = Fixture::new().await;
        let profile = fixture.directory.path();
        let history = Arc::new(TursoAppStore::new(profile.join("history.db")));
        history.initialize().await.unwrap();
        let workspace = Arc::new(AgentFsWorkspace::new(profile.join("agentfs")).unwrap());
        let sessions = Arc::new(TursoAgentDatabase::new(profile.join("project-data")));
        fixture.workflow.agent = Some(
            RunWorkspaceAgent::new(Arc::new(NoProviderCalls), history, workspace.clone(), None)
                .with_workspace_sessions(workspace.clone(), sessions),
        );

        let item = fixture.add("Build endpoint", &[]).await;
        let workflow = &fixture.workflow;
        let target = fixture.root.with_file_name("separate build checkout");
        let claim = workflow
            .prepare_claim(item, "Agent".into(), Some(target.clone()))
            .await
            .unwrap();
        let checkout = claim.worktree.destination.clone();
        assert_eq!(checkout, target);
        let board = workflow.claim(item, claim).await.unwrap();
        let item = version(&board, item.id);
        let session_id = "queue-review".to_owned();
        workspace
            .start_session(checkout.clone(), session_id.clone())
            .await
            .unwrap();
        let preview = workspace
            .prepare(
                checkout.clone(),
                WorkspaceOperation::CreateFile {
                    path: "endpoint.txt".into(),
                    content: "reviewed agent edit\n".into(),
                },
                false,
            )
            .await
            .unwrap();
        workspace
            .commit(checkout.clone(), preview.mutation.unwrap())
            .await
            .unwrap();

        assert!(matches!(workflow.submit(item).await, Err(Error::Review)));
        assert!(!checkout.join("endpoint.txt").exists());
        assert!(!fixture.root.join("endpoint.txt").exists());
        workspace
            .apply_session(checkout.clone(), session_id)
            .await
            .unwrap();
        assert!(checkout.join("endpoint.txt").exists());
        assert!(!fixture.root.join("endpoint.txt").exists());

        git(&checkout, &["add", "endpoint.txt"]);
        git(
            &checkout,
            &[
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "AgentFS edits",
            ],
        );
        let board = workflow.submit(item).await.unwrap();
        let paths = &board.tasks()[0]
            .queue()
            .item(item.id)
            .unwrap()
            .state()
            .review()
            .unwrap()
            .paths;
        assert_eq!(paths, &BTreeSet::from([PathBuf::from("endpoint.txt")]));
    });
}

#[test]
fn task_queue_warns_about_overlap_and_conflicts_leave_other_files_intact() {
    smol::block_on(async {
        let fixture = Fixture::new().await;
        let workflow = &fixture.workflow;
        let first = fixture.add("First edit", &[]).await;
        let second = fixture.add("Conflicting edit", &[]).await;
        let mut ready = Vec::new();

        for (item, text) in [(first, "first edit\n"), (second, "conflicting edit\n")] {
            let claim = workflow
                .prepare_claim(item, "Jamie".into(), None)
                .await
                .unwrap();
            let checkout = claim.worktree.destination.clone();
            let board = workflow.claim(item, claim).await.unwrap();
            fs::write(checkout.join("api.txt"), text).unwrap();
            if item == second {
                fs::write(checkout.join("docs.txt"), "independent edit\n").unwrap();
            }
            git(&checkout, &["add", "api.txt", "docs.txt"]);
            git(
                &checkout,
                &["-c", "commit.gpgsign=false", "commit", "-qm", "Build"],
            );
            let board = workflow.submit(version(&board, item.id)).await.unwrap();
            ready.push(
                record_pass(
                    workflow,
                    version(&board, item.id),
                    "Run acceptance checks".into(),
                )
                .await,
            );
        }

        let board = workflow.load().await.unwrap();
        let review = board.tasks()[0]
            .queue()
            .item(second.id)
            .unwrap()
            .state()
            .review()
            .unwrap();
        let overlap = overlaps(&board, workflow.task_id(), second.id, review);
        assert_eq!(overlap.len(), 1);
        assert_eq!(overlap[0].item_id, first.id);
        assert_eq!(overlap[0].paths, BTreeSet::from([PathBuf::from("api.txt")]));

        let target = workflow.review_target(ready[0]).await.unwrap();
        workflow.approve_and_apply(ready[0], target).await.unwrap();
        let target = workflow.review_target(ready[1]).await.unwrap();
        assert!(matches!(
            workflow.approve_and_apply(ready[1], target).await,
            Err(Error::Git(_))
        ));
        assert_eq!(
            fs::read_to_string(fixture.root.join("api.txt")).unwrap(),
            "first edit\n"
        );
        assert_eq!(
            fs::read_to_string(fixture.root.join("docs.txt")).unwrap(),
            "initial docs\n"
        );
    });
}
