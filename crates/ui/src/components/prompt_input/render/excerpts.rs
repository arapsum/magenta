use gpui_kit::component::scroll::ScrollableElement as _;
use magenta_application::ProjectExcerpt;

use super::*;

impl PromptComposer {
    pub(super) fn project_excerpt_strip(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if self.project_excerpts.is_empty() && self.project_excerpt_task.is_none() {
            return None;
        }
        let pending = self.project_excerpt_task.is_some();
        let theme = cx.theme();
        let total_tokens: u64 = self
            .project_excerpts
            .iter()
            .map(ProjectExcerpt::estimated_tokens)
            .sum();
        let budget = self
            .active_persisted_generation()
            .map(|config| config.limits)
            .or_else(|| self.model.as_ref().map(|model| model.limits));
        let estimate = budget.map_or_else(
            || format!("≈{total_tokens} tokens"),
            |limits| {
                format!(
                    "≈{total_tokens} of {} input tokens",
                    limits.input_budget_tokens()
                )
            },
        );

        Some(
            v_flex()
                .id("prompt-project-excerpts")
                .debug_selector(|| "prompt-project-excerpts".into())
                .w_full()
                .min_w_0()
                .gap(px(6.))
                .child(
                    h_flex().gap(px(6.)).flex_wrap().children(
                        self.project_excerpts
                            .iter()
                            .enumerate()
                            .map(|(index, excerpt)| self.render_excerpt_chip(index, excerpt, cx)),
                    ),
                )
                .when(pending, |this| {
                    this.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child("Checking project file…"),
                    )
                })
                .when(!self.project_excerpts.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .gap(px(6.))
                            .flex_wrap()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child("Attached project data")
                            .child(estimate),
                    )
                })
                .when_some(
                    self.project_excerpt_preview
                        .and_then(|index| self.project_excerpts.get(index)),
                    |this, excerpt| this.child(self.render_excerpt_preview(excerpt, cx)),
                )
                .into_any_element(),
        )
    }

    fn render_excerpt_chip(
        &self,
        index: usize,
        excerpt: &ProjectExcerpt,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = excerpt.label();
        let previewed = self.project_excerpt_preview == Some(index);
        let theme = cx.theme();
        h_flex()
            .max_w_full()
            .min_w_0()
            .rounded(px(7.))
            .border_1()
            .border_color(if previewed {
                theme.ring.opacity(0.6)
            } else {
                theme.border
            })
            .bg(theme.secondary)
            .child(
                Button::new(("preview-project-excerpt", index))
                    .debug_selector(|| "preview-project-excerpt".into())
                    .ghost()
                    .xsmall()
                    .compact()
                    .min_w_0()
                    .icon(IconName::FileText)
                    .accessibility_label(if previewed {
                        format!("Hide preview for {label}")
                    } else {
                        format!("Preview {label}")
                    })
                    .tooltip(label.clone())
                    .child(div().truncate().text_size(px(11.)).child(label.clone()))
                    .on_click(cx.listener(move |composer, _, _, cx| {
                        composer.toggle_project_excerpt_preview(index, cx);
                    })),
            )
            .child(
                Button::new(("remove-project-excerpt", index))
                    .debug_selector(|| "remove-project-excerpt".into())
                    .ghost()
                    .xsmall()
                    .compact()
                    .flex_none()
                    .icon(IconName::Close)
                    .disabled(!self.can_change_project())
                    .accessibility_label(format!("Remove {label}"))
                    .tooltip("Remove excerpt")
                    .on_click(cx.listener(move |composer, _, _, cx| {
                        composer.remove_project_excerpt(index, cx);
                    })),
            )
            .into_any_element()
    }

    fn render_excerpt_preview(
        &self,
        excerpt: &ProjectExcerpt,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        v_flex()
            .w_full()
            .min_w_0()
            .gap(px(6.))
            .child(div()
                .id("project-excerpt-preview")
                .debug_selector(|| "project-excerpt-preview".into())
                .w_full()
                .max_h(px(120.))
                .overflow_y_scrollbar()
                .p(px(8.))
                .rounded(px(7.))
                .bg(theme.background.opacity(0.65))
                .font_family(theme.mono_font_family.clone())
                .text_size(px(11.))
                .child(excerpt.content().to_owned()))
            .child(self.excerpt_questions(excerpt, cx))
            .child(div()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child("Excerpts are sent as data for this message only. Magenta may also retrieve project data automatically."))
            .into_any_element()
    }

    fn excerpt_questions(&self, excerpt: &ProjectExcerpt, cx: &Context<'_, Self>) -> AnyElement {
        let source = excerpt.label().replace(['\n', '\r', '\t'], " ");
        let actions = [
            (
                "excerpt-explain",
                "Explain",
                format!("Explain how the attached code in “{source}” works."),
            ),
            (
                "excerpt-review",
                "Review",
                format!(
                    "Review “{source}” for bugs and suggest fixes. Explain the impact of each issue."
                ),
            ),
            (
                "excerpt-tests",
                "Suggest tests",
                format!("Suggest tests for “{source}”, including edge cases and expected results."),
            ),
        ];
        let enabled = self.can_change_project()
            && !self.is_model_retry()
            && self.project_excerpt_task.is_none();
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .children(actions.into_iter().map(|(id, title, question)| {
                let original = excerpt.clone();
                Button::new(id)
                    .debug_selector(move || id.into())
                    .xsmall()
                    .outline()
                    .compact()
                    .label(title)
                    .accessibility_label(format!("Add to draft. {question}"))
                    .tooltip(question.clone())
                    .disabled(!enabled)
                    .on_click(cx.listener(move |composer, _, window, cx| {
                        if composer.can_change_project()
                            && !composer.is_model_retry()
                            && composer.project_excerpt_task.is_none()
                            && composer
                                .project_excerpt_preview
                                .and_then(|i| composer.project_excerpts.get(i))
                                == Some(&original)
                        {
                            composer.append_follow_up(&question, window, cx);
                        }
                    }))
            }))
            .into_any_element()
    }
}
