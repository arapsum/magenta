use std::path::PathBuf;

use gpui_kit::VisualTestContext;
use magenta_core::{
    RepositoryError, RepositoryErrorKind, RepositoryWorktree, WorktreeAvailability,
    WorktreeCreateRequest, WorktreeCreation, WorktreeHead,
};

use super::{reuse_prompt::click, *};

pub(super) const ROOT: &str = "/home/alex/projects/atlas";
const LINKED: &str = "/home/alex/projects/atlas-worktree-refresh-typography";
const HEAD: &str = "4fc834b1159f6810524aef752de0a3692f22ad91";

pub(super) fn project() -> Project {
    Project {
        root: ROOT.into(),
        name: "atlas".into(),
        added_at: Timestamp(0),
        last_opened_at: Timestamp(0),
    }
}

pub(super) struct TestWorktrees {
    base: TestPorts,
    pub(super) entries: Vec<RepositoryWorktree>,
    prepared: Mutex<Vec<WorktreeCreateRequest>>,
    created: Mutex<Vec<WorktreeCreation>>,
    resolved: Mutex<Vec<PathBuf>>,
    create_error: Mutex<Option<RepositoryErrorKind>>,
}

impl Default for TestWorktrees {
    fn default() -> Self {
        Self {
            base: TestPorts::default(),
            entries: vec![
                RepositoryWorktree {
                    path: ROOT.into(),
                    branch: Some("main".into()),
                    head: Some(HEAD.into()),
                    current: true,
                    availability: WorktreeAvailability::Available,
                    locked: false,
                },
                RepositoryWorktree {
                    path: LINKED.into(),
                    branch: Some("refresh/typography".into()),
                    head: Some(HEAD.into()),
                    current: false,
                    availability: WorktreeAvailability::Available,
                    locked: true,
                },
                RepositoryWorktree {
                    path: "/media/backup/atlas-concurrency".into(),
                    branch: Some("fix/concurrency".into()),
                    head: Some(HEAD.into()),
                    current: false,
                    availability: WorktreeAvailability::Unavailable,
                    locked: false,
                },
            ],
            prepared: Mutex::default(),
            created: Mutex::default(),
            resolved: Mutex::default(),
            create_error: Mutex::default(),
        }
    }
}

impl RepositoryAccess for TestWorktrees {
    fn status(&self, root: PathBuf) -> RepositoryFuture<RepositoryStatus> {
        self.base.status(root)
    }

    fn diff(
        &self,
        root: PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        self.base.diff(root, path, area)
    }

    fn stage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()> {
        self.base.stage(root, paths)
    }

    fn unstage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()> {
        self.base.unstage(root, paths)
    }

    fn commit(&self, root: PathBuf, message: String) -> RepositoryFuture<RepositoryCommit> {
        self.base.commit(root, message)
    }

    fn worktrees(&self, root: PathBuf) -> RepositoryFuture<Vec<RepositoryWorktree>> {
        assert_eq!(root, PathBuf::from(ROOT));
        let entries = self.entries.clone();
        Box::pin(async move { Ok(entries) })
    }

    fn resolve_worktree(
        &self,
        root: PathBuf,
        worktree: RepositoryWorktree,
    ) -> RepositoryFuture<PathBuf> {
        assert_eq!(root, PathBuf::from(ROOT));
        assert!(worktree.is_available());
        self.resolved.lock().push(worktree.path.clone());
        Box::pin(async move { Ok(worktree.path) })
    }

    fn prepare_worktree(
        &self,
        root: PathBuf,
        request: WorktreeCreateRequest,
    ) -> RepositoryFuture<WorktreeCreation> {
        assert_eq!(root, PathBuf::from(ROOT));
        self.prepared.lock().push(request.clone());
        Box::pin(async move {
            Ok(WorktreeCreation {
                root,
                branch: request.branch,
                destination: request.destination,
                head: WorktreeHead {
                    branch: Some("main".into()),
                    oid: HEAD.into(),
                },
            })
        })
    }

    fn create_worktree(&self, creation: WorktreeCreation) -> RepositoryFuture<PathBuf> {
        let error = self.create_error.lock().take();
        self.created.lock().push(creation.clone());
        Box::pin(async move {
            if let Some(error) = error {
                Err(RepositoryError::new(
                    error,
                    std::io::Error::other("Worktree changed in fixture"),
                ))
            } else {
                Ok(creation.destination)
            }
        })
    }
}

fn setup_worktrees(
    cx: &mut TestAppContext,
    compact: bool,
) -> (
    WindowHandle<Root>,
    Entity<MainView>,
    Arc<TestPorts>,
    Arc<TestWorktrees>,
    u64,
) {
    let ports = Arc::new(TestPorts::default());
    let project = project();
    ports.projects.lock().push(project.clone());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let width = if compact { 420. } else { 1000. };
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(width), px(700.)));
    cx.run_until_parked();
    let repository = Arc::new(TestWorktrees::default());
    let source = window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tabs.repository = Some(repository.clone());
                main.set_project(Some(project.clone()), window, cx);
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt("Keep the original draft", window, cx);
                });
                main.open_worktrees(project, window, cx);
                main.tab.key()
            })
        })
        .unwrap();
    cx.run_until_parked();
    (window, view, ports, repository, source)
}

#[gpui_kit::test]
fn worktree_discovery_does_not_register_and_open_preserves_the_source_draft(
    cx: &mut TestAppContext,
) {
    let (window, view, ports, repository, source) = setup_worktrees(cx, false);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    assert_eq!(ports.projects.lock().len(), 1);
    assert!(repository.resolved.lock().is_empty());
    click(&mut visual, "worktree-open-2");
    assert!(repository.resolved.lock().is_empty());
    click(&mut visual, "worktree-open-1");
    assert!(visual.debug_bounds("worktrees-dialog").is_none());
    assert_eq!(*repository.resolved.lock(), [PathBuf::from(LINKED)]);
    assert!(
        ports
            .projects
            .lock()
            .iter()
            .any(|project| project.root == std::path::Path::new(LINKED))
    );
    view.read_with(cx, |main, cx| {
        assert_ne!(main.tab.key(), source);
        assert_eq!(main.tab.id, None);
        assert_eq!(
            main.tab.composer.read(cx).workspace_root(),
            Some(PathBuf::from(LINKED))
        );
        let old = main.open_tabs().find(|tab| tab.key() == source).unwrap();
        assert_eq!(
            old.composer.read(cx).prompt_text(cx),
            "Keep the original draft"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn worktree_create_requires_review_and_handles_stale_head_in_compact_layout(
    cx: &mut TestAppContext,
) {
    let (window, view, ports, repository, _) = setup_worktrees(cx, true);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "worktree-new");
    click(&mut visual, "worktree-branch");
    visual.simulate_input("feature/new-layout");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("worktree-review-head").is_some());
    assert!(visual.debug_bounds("worktree-review-path").is_some());
    let destination = PathBuf::from("/home/alex/projects/atlas-worktree-feature-new-layout");
    assert_eq!(repository.prepared.lock()[0].destination, destination);
    assert!(repository.created.lock().is_empty());
    assert_eq!(ports.projects.lock().len(), 1);

    *repository.create_error.lock() = Some(RepositoryErrorKind::HeadChanged);
    click(&mut visual, "worktree-create");
    assert!(visual.debug_bounds("worktree-error").is_some());
    assert_eq!(ports.projects.lock().len(), 1);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("worktree-branch").is_some());
    click(&mut visual, "worktree-review");
    click(&mut visual, "worktree-create");
    assert!(visual.debug_bounds("worktrees-dialog").is_none());
    assert_eq!(repository.created.lock()[1].destination, destination);
    assert_eq!(repository.created.lock()[1].head.oid, HEAD);
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, None);
        assert_eq!(
            main.tab.composer.read(cx).workspace_root(),
            Some(destination)
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn forgotten_source_prevents_worktree_registration(cx: &mut TestAppContext) {
    let (window, _, ports, repository, _) = setup_worktrees(cx, false);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    ports.projects.lock().clear();
    click(&mut visual, "worktree-open-1");
    assert!(visual.debug_bounds("worktree-error").is_some());
    assert!(ports.projects.lock().is_empty());
    assert!(repository.resolved.lock().is_empty());
}
