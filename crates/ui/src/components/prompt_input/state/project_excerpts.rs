use magenta_application::{MAX_PROJECT_EXCERPTS, ProjectCatalog, ProjectExcerptError};

use crate::{components::agent_workbench::WorkbenchExcerpt, error::project_excerpt_presentation};

use super::{Context, PromptComposer};

impl PromptComposer {
    pub(crate) fn attach_project_excerpt(
        &mut self,
        catalog: ProjectCatalog,
        excerpt: WorkbenchExcerpt,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.workspace_root.as_ref() != Some(&excerpt.root)
            || !self.can_change_project()
            || self.is_model_retry()
            || self.project_excerpt_task.is_some()
        {
            return false;
        }
        if self.project_excerpts.len() >= MAX_PROJECT_EXCERPTS {
            self.set_inline_error(
                project_excerpt_presentation(&ProjectExcerptError::TooMany),
                cx,
            );
            return true;
        }

        self.inline_error = None;
        self.project_excerpt_task = Some(cx.spawn(async move |composer, cx| {
            let result = catalog
                .preview_excerpt(
                    excerpt.root,
                    excerpt.path,
                    excerpt.lines,
                    &excerpt.displayed,
                )
                .await;
            _ = composer.update(cx, |composer, cx| {
                composer.project_excerpt_task = None;
                match result {
                    Ok(excerpt) if composer.workspace_root.as_deref() == Some(excerpt.root()) => {
                        let index = composer
                            .project_excerpts
                            .iter()
                            .position(|previous| previous == &excerpt)
                            .unwrap_or_else(|| {
                                let index = composer.project_excerpts.len();
                                composer.project_excerpts.push(excerpt);
                                index
                            });
                        composer.project_excerpt_preview = Some(index);
                    }
                    Ok(_) => {}
                    Err(error) => {
                        composer.set_inline_error(project_excerpt_presentation(&error), cx);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
        true
    }

    pub(in crate::components::prompt_input) fn toggle_project_excerpt_preview(
        &mut self,
        index: usize,
        cx: &mut Context<'_, Self>,
    ) {
        self.project_excerpt_preview =
            (self.project_excerpt_preview != Some(index)).then_some(index);
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn remove_project_excerpt(
        &mut self,
        index: usize,
        cx: &mut Context<'_, Self>,
    ) {
        if index >= self.project_excerpts.len() || !self.can_change_project() {
            return;
        }
        self.project_excerpts.remove(index);
        self.project_excerpt_preview =
            self.project_excerpt_preview
                .and_then(|preview| match preview.cmp(&index) {
                    std::cmp::Ordering::Less => Some(preview),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(preview - 1),
                });
        self.inline_error = None;
        cx.notify();
    }

    pub(super) fn clear_project_excerpts(&mut self) {
        self.project_excerpt_task.take();
        self.project_excerpt_preview = None;
        self.project_excerpts.clear();
    }
}
