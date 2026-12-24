use std::fmt::Write as _;

use futures_util::{StreamExt as _, stream};
use gpui_kit::Focusable as _;
use magenta_core::{RepositoryChange, RepositoryDiff};

use super::*;

#[derive(Default)]
pub(in crate::components::agent_workbench) struct GitReview {
    pub(super) load_task: Option<Task<()>>,
    pub(super) action_error: Option<String>,
    pub(super) comments: Vec<ReviewComment>,
    pub(super) pending: Option<PendingComment>,
    pub(super) show_comments: bool,
    marks: [HashMap<String, Arc<RepositoryDiff>>; 2],
    review_task: Option<Task<()>>,
}

pub(super) struct PendingComment {
    pub(super) location: String,
    pub(super) input: Entity<InputState>,
    pub(super) error: Option<&'static str>,
}

pub(super) struct ReviewComment {
    pub(super) location: String,
    pub(super) text: String,
}

pub(super) const fn area_name(area: RepositoryDiffArea) -> &'static str {
    match area {
        RepositoryDiffArea::Staged => "Staged",
        RepositoryDiffArea::Unstaged => "Working tree",
    }
}

const fn area_index(area: RepositoryDiffArea) -> usize {
    match area {
        RepositoryDiffArea::Staged => 0,
        RepositoryDiffArea::Unstaged => 1,
    }
}

impl GitReview {
    pub(in crate::components::agent_workbench) fn stop_preview_load(&mut self) {
        self.load_task.take();
    }

    pub(super) fn area_reviewed(&self, path: &str, area: RepositoryDiffArea) -> bool {
        self.marks[area_index(area)].contains_key(path)
    }

    pub(super) fn file_reviewed(&self, change: &RepositoryChange) -> bool {
        (change.staged.is_none() || self.area_reviewed(&change.path, RepositoryDiffArea::Staged))
            && (change.unstaged.is_none()
                || self.area_reviewed(&change.path, RepositoryDiffArea::Unstaged))
    }

    pub(super) fn is_reviewed(&self, snapshot: &RepositoryDiff) -> bool {
        self.marks[area_index(snapshot.area)]
            .get(&snapshot.path)
            .is_some_and(|marked| **marked == *snapshot)
    }

    pub(super) fn invalidate_diff(&mut self, snapshot: &RepositoryDiff) {
        if !self.is_reviewed(snapshot) {
            self.marks[area_index(snapshot.area)].remove(&snapshot.path);
        }
    }

    fn retain_paths(&mut self, status: Option<&RepositoryStatus>) {
        for (index, marks) in self.marks.iter_mut().enumerate() {
            marks.retain(|path, _| {
                status.is_some_and(|status| {
                    status.changes.iter().any(|change| {
                        change.path == *path
                            && if index == 0 {
                                change.staged.is_some()
                            } else {
                                change.unstaged.is_some()
                            }
                    })
                })
            });
        }
    }
}

impl AgentWorkbench {
    pub(super) fn refresh_reviewed_diffs(&mut self, cx: &mut Context<'_, Self>) {
        self.git_review
            .retain_paths(self.repository_status.as_ref());
        let Some(root) = self.project.as_ref().map(|project| project.root.clone()) else {
            return;
        };
        if self.git_review.review_task.is_some()
            || self.git_review.marks.iter().all(HashMap::is_empty)
            || self.section != WorkbenchSection::Changes
        {
            return;
        }
        let reviewed = self
            .git_review
            .marks
            .iter()
            .flat_map(HashMap::values)
            .cloned()
            .collect::<Vec<_>>();
        let repository = Arc::clone(&self.repository);
        self.git_review.review_task = Some(cx.spawn(async move |view, cx| {
            let invalid = stream::iter(reviewed)
                .map(|reviewed| {
                    let root = root.clone();
                    let repository = Arc::clone(&repository);
                    async move {
                        let current = repository
                            .diff(root, reviewed.path.clone(), reviewed.area)
                            .await;
                        (current.as_ref().ok() != Some(reviewed.as_ref())).then_some(reviewed)
                    }
                })
                .buffer_unordered(3)
                .filter_map(std::future::ready)
                .collect::<Vec<_>>()
                .await;
            _ = view.update(cx, |workbench, cx| {
                workbench.git_review.review_task = None;
                for review in invalid {
                    let marked = &mut workbench.git_review.marks[area_index(review.area)];
                    if marked
                        .get(&review.path)
                        .is_some_and(|current| Arc::ptr_eq(current, &review))
                    {
                        marked.remove(&review.path);
                        cx.notify();
                    }
                }
            });
        }));
    }

    pub(super) fn toggle_worktree_review(
        &mut self,
        snapshot: Arc<RepositoryDiff>,
        cx: &mut Context<'_, Self>,
    ) {
        let marks = &mut self.git_review.marks[area_index(snapshot.area)];
        if marks
            .get(&snapshot.path)
            .is_some_and(|marked| **marked == *snapshot)
        {
            marks.remove(&snapshot.path);
        } else {
            marks.insert(snapshot.path.clone(), snapshot);
            self.refresh_reviewed_diffs(cx);
        }
        cx.notify();
    }

    pub(super) fn start_review_comment(
        &mut self,
        location: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.git_review.pending.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Review feedback"));
            input.focus_handle(cx).focus(window, cx);
            self.git_review.pending = Some(PendingComment {
                location,
                input,
                error: None,
            });
            cx.notify();
        }
    }

    pub(super) fn add_review_comment(&mut self, cx: &mut Context<'_, Self>) {
        let Some(pending) = self.git_review.pending.as_mut() else {
            return;
        };
        let text = pending.input.read(cx).value().trim().to_owned();
        if text.is_empty() || text.len() > 4_096 {
            pending.error = Some("Enter a comment of up to 4 KiB.");
        } else {
            self.git_review.comments.push(ReviewComment {
                location: pending.location.clone(),
                text,
            });
            self.git_review.pending = None;
        }
        cx.notify();
    }

    pub(super) fn prepare_review_draft(&self, cx: &mut Context<'_, Self>) {
        if self.git_review.comments.is_empty() || self.git_review.pending.is_some() {
            return;
        }
        let Some(root) = self.project.as_ref().map(|project| project.root.clone()) else {
            return;
        };
        let prompt = review_prompt(&self.git_review.comments);
        cx.emit(AgentWorkbenchEvent::PrepareDraft { root, prompt });
    }
}

fn review_prompt(comments: &[ReviewComment]) -> String {
    let mut prompt = String::from("Please address these Git review comments.\n");
    for comment in comments {
        let _ = writeln!(prompt, "\n- {}", comment.location);
        for line in comment.text.lines() {
            let _ = writeln!(prompt, "  {line}");
        }
    }
    prompt
}

pub(super) fn comment_location(path: &str, source: &str, header: Option<&str>) -> Option<String> {
    if path.chars().any(char::is_control)
        || magenta_application::protected_text_path(Path::new(path))
    {
        return None;
    }
    let lines = header
        .and_then(|header| header.strip_prefix("@@ "))
        .and_then(|header| header.split_once(" @@"))
        .map(|(ranges, _)| ranges);
    Some(lines.map_or_else(
        || format!("{path} ({source})"),
        |lines| format!("{path} ({source}, {lines})"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_collects_multiple_locations_without_including_diff_content() {
        let location = comment_location(
            "src/main.rs",
            "Working tree",
            Some("@@ -4,4 +4,5 @@ fn launch()"),
        )
        .unwrap();
        let comments = vec![
            ReviewComment {
                location,
                text: "Check initialization.".into(),
            },
            ReviewComment {
                location: "docs/plan.md (Staged)".into(),
                text: "Update the examples.\nKeep both languages.".into(),
            },
        ];
        let prompt = review_prompt(&comments);
        assert!(prompt.contains("src/main.rs (Working tree, -4,4 +4,5)"));
        assert!(prompt.contains("docs/plan.md (Staged)"));
        assert!(prompt.contains("Update the examples.\n  Keep both languages."));
        assert!(!prompt.contains("fn launch"));
    }
}
