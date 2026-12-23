use std::path::{Path, PathBuf};

use gpui_kit::{VisualTestContext, Window};

use super::{reuse_prompt::click, worktrees, *};

const HEAD: &str = "4f6de2b298f4489569c673d371829ee1d9f1f0aa";
const PARENT: &str = "a216bd7389ddcc66130ab7a76147c8af614d95b0";
const INITIAL: &str = "bf601f85419ee02b4459931d5997a3a6853c2a1e";
pub(super) const FILE: &str = "app/search/query.ts";
const PATCH: &str = concat!(
    "diff --git a/app/search/query.ts b/app/search/query.ts\n",
    "--- a/app/search/query.ts\n",
    "+++ b/app/search/query.ts\n",
    "@@ -8,7 +8,9 @@\n",
    " import { splitWords } from './words';\n",
    " \n",
    " export function searchTerms(query: string) {\n",
    "-  const value = query.toLowerCase();\n",
    "-  return value.split(' ');\n",
    "+  const normalized = query.normalize('NFKC');\n",
    "+  const terms = splitWords(normalized.trim());\n",
    "+\n",
    "+  return terms.map((term) => term.toLowerCase());\n",
    " }\n",
    " \n",
);

#[derive(Default)]
pub(super) struct TestCommits {
    base: TestPorts,
    scopes: Mutex<Vec<Option<PathBuf>>>,
    opened: Mutex<Vec<String>>,
    patches: Mutex<Vec<(String, PathBuf)>>,
}

fn summaries() -> Vec<RepositoryCommitSummary> {
    [
        (HEAD, "Normalize terms before matching", "Maya Chen", "Reuse the tokenization rules in the file finder so accents and whitespace are handled consistently."),
        (PARENT, "Keep the keyboard selection in view", "Noah James", "Scroll the current result into view as the selection moves."),
        ("52b906de6ce04eb44dcf7ae4cd74a527bb135628", "Organize keyboard shortcuts in Settings", "Maya Chen", "Group actions by where they are available."),
        ("06cf9dbeef89616db0c4e588b69a3171ec547d30", "Improve contrast in search highlights", "Elena Torres", "Align highlighted terms with the active theme."),
        ("9f1c5aa5f6c64eb0a596191116baca709efabd26", "Move query parsing into the search module", "Noah James", "Keep parsing and matching in one place."),
        ("ea51b541fdc9c781d98bc99136aa00f67d030d25", "Handle keyboard focus in the project picker", "Elena Torres", "Restore focus after navigating with the picker."),
        (INITIAL, "Add the search query module", "Maya Chen", "Initial project search implementation."),
    ]
    .into_iter()
    .zip([0_i64, 1, 2, 2, 3, 5, 8])
    .map(|((oid, summary, author, body), days)| RepositoryCommitSummary {
        oid: oid.into(),
        author: author.into(),
        author_email: format!("{}@example.invalid", author.to_lowercase().replace(' ', ".")),
        authored_at: Timestamp(1_798_010_000_000 - days * 86_400_000),
        summary: summary.into(),
        message: format!("{summary}\n\n{body}"),
    })
    .collect()
}

fn changed_file(path: &str, kind: RepositoryChangeKind) -> RepositoryBranchFile {
    RepositoryBranchFile {
        path: path.into(),
        original_path: None,
        kind,
    }
}

impl RepositoryAccess for TestCommits {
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

    fn commit_history(
        &self,
        root: PathBuf,
        path: Option<PathBuf>,
    ) -> RepositoryFuture<RepositoryCommitHistory> {
        assert_eq!(root, Path::new(worktrees::ROOT));
        self.scopes.lock().push(path.clone());
        Box::pin(async move {
            let mut commits = summaries();
            if path.is_some() {
                commits.retain(|commit| {
                    matches!(commit.oid.as_str(), HEAD | INITIAL)
                        || commit.summary.starts_with("Move query")
                });
            }
            Ok(RepositoryCommitHistory {
                head_oid: Some(HEAD.into()),
                commits,
                has_more: false,
            })
        })
    }

    fn commit_changes(
        &self,
        root: PathBuf,
        oid: String,
    ) -> RepositoryFuture<RepositoryCommitChanges> {
        assert_eq!(root, Path::new(worktrees::ROOT));
        self.opened.lock().push(oid.clone());
        Box::pin(async move {
            use RepositoryChangeKind::{Added, Deleted, Modified, Renamed};

            let files = if oid == INITIAL {
                vec![changed_file(FILE, Added)]
            } else {
                vec![
                    changed_file("app/search/palette.css", Modified),
                    changed_file(FILE, Modified),
                    changed_file("app/search/query.spec.ts", Added),
                    RepositoryBranchFile {
                        original_path: Some("docs/search-notes.md".into()),
                        ..changed_file("docs/search.md", Renamed)
                    },
                    changed_file("scripts/old-index.ts", Deleted),
                ]
            };
            Ok(RepositoryCommitChanges {
                parent_oid: (oid != INITIAL).then(|| PARENT.to_owned()),
                commit: summaries()
                    .into_iter()
                    .find(|commit| commit.oid == oid)
                    .unwrap(),
                files,
            })
        })
    }

    fn commit_diff(
        &self,
        root: PathBuf,
        oid: String,
        file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        assert_eq!(root, Path::new(worktrees::ROOT));
        self.patches.lock().push((oid, file.path));
        Box::pin(async { Ok(RepositoryBranchDiff::Text(PATCH.into())) })
    }
}

pub(super) fn open(
    main: &mut MainView,
    repository: Arc<TestCommits>,
    path: Option<&str>,
    window: &mut Window,
    cx: &mut gpui_kit::Context<'_, MainView>,
) {
    main.tabs.repository = Some(repository);
    main.sidebar.update(cx, |sidebar, cx| {
        sidebar.set_projects(vec![worktrees::project()], cx);
    });
    main.set_project(Some(worktrees::project()), window, cx);
    main.open_project_commits(path.map(str::to_owned), window, cx);
}

fn setup_commits(
    cx: &mut TestAppContext,
    width: f32,
    scope: Option<&str>,
) -> (WindowHandle<Root>, Entity<MainView>, Arc<TestCommits>) {
    let ports = Arc::new(TestPorts::default());
    ports.projects.lock().push(worktrees::project());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_with_projects_at(cx, ports, size(px(width), px(700.)));
    cx.run_until_parked();
    let repository = Arc::new(TestCommits::default());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt("Keep this draft", window, cx);
                });
                open(main, repository.clone(), scope, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    (window, view, repository)
}

#[gpui_kit::test]
fn commit_search_matches_message_author_and_sha_and_opens_details(cx: &mut TestAppContext) {
    let (window, view, repository) = setup_commits(cx, 1000., None);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("commit-entry-0").is_some());
    visual.simulate_input("MAYA");
    visual.run_until_parked();
    assert!(visual.debug_bounds("commit-entry-2").is_some());
    assert!(visual.debug_bounds("commit-entry-3").is_none());
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert_eq!(
        *repository.opened.lock(),
        ["52b906de6ce04eb44dcf7ae4cd74a527bb135628"]
    );
    assert!(visual.debug_bounds("commit-details").is_some());

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    visual.simulate_keystrokes(select_all);
    visual.simulate_input("whitespace 4F6DE2B");
    visual.run_until_parked();
    assert!(visual.debug_bounds("commit-entry-0").is_some());
    assert!(visual.debug_bounds("commit-entry-1").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(repository.opened.lock().last().unwrap(), HEAD);
    click(&mut visual, "commit-file-1");
    assert!(visual.debug_bounds("commit-file-diff").is_some());
    assert_eq!(
        *repository.patches.lock(),
        [(HEAD.into(), PathBuf::from(FILE))]
    );

    click(&mut visual, "close-commits");
    assert!(visual.debug_bounds("project-commits").is_none());
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Keep this draft"
        );
    });
}

#[gpui_kit::test]
fn compact_file_timeline_keeps_its_scope_on_back_and_refresh(cx: &mut TestAppContext) {
    let (window, _, repository) = setup_commits(cx, 420., Some(FILE));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    assert_eq!(*repository.scopes.lock(), [Some(PathBuf::from(FILE))]);
    assert!(visual.debug_bounds("commit-entry-2").is_some());
    assert!(visual.debug_bounds("commit-entry-3").is_none());
    visual.simulate_keystrokes("up enter");
    visual.run_until_parked();
    assert_eq!(*repository.opened.lock(), [INITIAL]);
    assert!(visual.debug_bounds("commit-first-parent").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        *repository.patches.lock(),
        [(INITIAL.into(), PathBuf::from(FILE))]
    );
    assert!(visual.debug_bounds("commit-patch").is_some());

    visual.simulate_keystrokes("escape escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("commit-search").is_some());
    click(&mut visual, "refresh-commits");
    assert_eq!(
        *repository.scopes.lock(),
        [Some(PathBuf::from(FILE)), Some(PathBuf::from(FILE))]
    );
}
