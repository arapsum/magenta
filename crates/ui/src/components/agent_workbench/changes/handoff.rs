use std::fmt::Write as _;

use magenta_core::{RepositoryBranchChanges, RepositoryCommit};

use super::{filters::kind_label, *};
use crate::components::premium_markdown::MessageMarkdown;

pub(super) enum HandoffPreview {
    Loading,
    Ready {
        markdown: MessageMarkdown,
        source: Arc<str>,
    },
    Failed(String),
}

impl AgentWorkbench {
    pub(super) fn open_handoff(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(project), Some(snapshot)) = (&self.project, &self.branch_review.changes) else {
            return;
        };
        let root = project.root.clone();
        let snapshot = Arc::clone(snapshot);
        let repository = Arc::clone(&self.repository);
        self.branch_review.close_preview();
        self.branch_review.handoff = Some(HandoffPreview::Loading);
        if window.viewport_size().width < COMPACT_WIDTH {
            self.explorer_open = false;
            self.panel_focus.focus(window, cx);
        }
        self.branch_review.handoff_task = Some(cx.spawn(async move |view, cx| {
            let result = repository
                .branch_commit_summaries(root, snapshot.comparison.clone())
                .await;
            _ = view.update(cx, |workbench, cx| {
                workbench.branch_review.handoff_task = None;
                if !workbench
                    .branch_review
                    .changes
                    .as_ref()
                    .is_some_and(|current| current.comparison == snapshot.comparison)
                {
                    return;
                }
                workbench.branch_review.handoff = Some(match result {
                    Ok(commits) => {
                        let source = Arc::<str>::from(handoff_markdown(&snapshot, &commits));
                        HandoffPreview::Ready {
                            markdown: MessageMarkdown::new(&source, cx),
                            source,
                        }
                    }
                    Err(error) => HandoffPreview::Failed(repository_error_message(&error)),
                });
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn render_handoff(&self, view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        let handoff = self.branch_review.handoff.as_ref()?;
        let source = match handoff {
            HandoffPreview::Ready { source, .. } => Some(Arc::clone(source)),
            HandoffPreview::Loading | HandoffPreview::Failed(_) => None,
        };
        let close = view.clone();
        let body = match handoff {
            HandoffPreview::Loading => Self::render_loading_lines(cx, 8),
            HandoffPreview::Ready { markdown, .. } => v_flex()
                .id("pr-handoff-content")
                .size_full()
                .min_h_0()
                .overflow_y_scrollbar()
                .p(px(14.))
                .child(markdown.render(cx))
                .into_any_element(),
            HandoffPreview::Failed(error) => Self::changes_message(error, cx),
        };
        Some(
            v_flex()
                .debug_selector(|| "pr-handoff-preview".into())
                .size_full()
                .min_h_0()
                .child(
                    h_flex()
                        .flex_none()
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .flex_1()
                                .font_medium()
                                .text_size(px(12.))
                                .child("Pull request handoff"),
                        )
                        .when_some(source, |bar, source| {
                            bar.child(
                                Button::new("copy-pr-handoff")
                                    .debug_selector(|| "copy-pr-handoff".into())
                                    .outline()
                                    .xsmall()
                                    .label("Copy Markdown")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                            source.to_string(),
                                        ));
                                    })
                                    .map(|button| tabbable_button(button, true)),
                            )
                        })
                        .child(
                            Button::new("close-pr-handoff")
                                .debug_selector(|| "close-pr-handoff".into())
                                .ghost()
                                .xsmall()
                                .compact()
                                .icon(IconName::Close)
                                .accessibility_label("Close handoff")
                                .on_click(move |_, window, cx| {
                                    close.update(cx, |workbench, cx| {
                                        workbench.close_branch_preview(window, cx);
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        ),
                )
                .child(div().flex_1().min_h_0().child(body))
                .into_any_element(),
        )
    }
}

fn handoff_markdown(snapshot: &RepositoryBranchChanges, commits: &[RepositoryCommit]) -> String {
    let comparison = &snapshot.comparison;
    let base = markdown_text(&comparison.base);
    let head = markdown_text(&comparison.head_oid);
    let merge_base = markdown_text(&comparison.merge_base_oid);
    let mut source = format!(
        "## Summary\n\nChanges on HEAD `{head}` since merge base `{merge_base}` with {base}.\n\n"
    );
    if commits.is_empty() {
        source.push_str("No commits in this range.\n");
    } else {
        for commit in commits.iter().take(40) {
            let oid = commit.oid.get(..8).unwrap_or(&commit.oid);
            let subject = markdown_text(&commit.summary);
            let _ = writeln!(source, "- `{}` {subject}", markdown_text(oid));
        }
        if commits.len() > 40 {
            source.push_str("- Older commits omitted.\n");
        }
    }
    source.push_str("\n## Changed files\n\n");
    if snapshot.files.is_empty() {
        source.push_str("No committed file changes.\n");
    } else {
        for file in snapshot.files.iter().take(100) {
            let path = markdown_text(&file.path.to_string_lossy());
            let kind = kind_label(file.kind);
            if let Some(original) = &file.original_path {
                let original = markdown_text(&original.to_string_lossy());
                let _ = writeln!(source, "- {kind} {original} → {path}");
            } else {
                let _ = writeln!(source, "- {kind} {path}");
            }
        }
        if snapshot.files.len() > 100 {
            let _ = writeln!(
                source,
                "- {} more changed files.",
                snapshot.files.len() - 100
            );
        }
    }
    source.push_str("\n## Testing\n\n- Add the commands run and their results.\n");
    source
}

fn markdown_text(text: &str) -> String {
    let mut escaped = String::new();
    for character in text.chars().take(256) {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(if character.is_control() {
            ' '
        } else {
            character
        });
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use magenta_core::{RepositoryBranchComparison, RepositoryBranchFile, RepositoryChangeKind};

    #[test]
    fn renders_committed_range_testing_and_escaped_repository_metadata() {
        let snapshot = RepositoryBranchChanges {
            comparison: RepositoryBranchComparison {
                base: "main".into(),
                base_oid: "a".repeat(40),
                head_oid: "b".repeat(40),
                merge_base_oid: "c".repeat(40),
            },
            files: vec![RepositoryBranchFile {
                path: "visible [file]".into(),
                original_path: Some("old".into()),
                kind: RepositoryChangeKind::Renamed,
            }],
        };
        let commit = RepositoryCommit {
            oid: "d".repeat(40),
            summary: "Subject\n## Injected".into(),
        };
        let markdown = handoff_markdown(&snapshot, &[commit]);
        assert!(markdown.contains("Renamed old → visible \\[file\\]"));
        assert!(markdown.contains("Subject \\#\\# Injected"));
        assert!(markdown.contains("## Testing"));
        assert!(!markdown.contains(&snapshot.comparison.base_oid));
    }
}
