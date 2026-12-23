use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, Context, MouseButton, Pixels, Role, Size,
    component::{
        ActiveTheme as _, Disableable as _, FocusTrapElement as _, Icon, Sizable as _,
        StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use magenta_core::{RepositoryWorktree, WorktreeAvailability, WorktreeCreation};

use super::{Form, LeaveWorktrees, MainView, Screen, WorktreePanel, display_path};
use crate::components::{tabbable_button, visual::floating_shadow};

impl MainView {
    pub(in crate::app) fn render_worktrees(
        &self,
        viewport: Size<Pixels>,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        self.worktrees
            .as_ref()
            .map(|panel| panel.render(viewport.width < px(460.), cx))
    }
}

impl WorktreePanel {
    fn render(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let spacing = px(if compact { 12. } else { 20. });
        let dialog = v_flex()
            .id("worktrees-dialog")
            .debug_selector(|| "worktrees-dialog".into())
            .key_context("ProjectWorktrees")
            .track_focus(&self.focus)
            .focus_trap("project-worktrees-focus", &self.focus)
            .on_action(
                cx.listener(|main, _: &LeaveWorktrees, window, cx| main.back_worktrees(window, cx)),
            )
            .role(Role::Dialog)
            .aria_label(self.title())
            .w_full()
            .h_full()
            .max_w(px(650.))
            .max_h(px(542.))
            .min_h_0()
            .min_w_0()
            .rounded(px(14.))
            .shadow(floating_shadow(cx))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .overflow_hidden()
            .text_size(px(13.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.header(spacing, cx))
            .when_some(self.error, |panel, error| {
                panel.child(
                    h_flex()
                        .id("worktree-error")
                        .debug_selector(|| "worktree-error".into())
                        .role(Role::Alert)
                        .flex_none()
                        .items_start()
                        .gap(px(8.))
                        .px(spacing)
                        .py(px(9.))
                        .bg(theme.danger.opacity(0.08))
                        .text_color(theme.danger)
                        .child(Icon::new(IconName::CircleAlert).xsmall().flex_none())
                        .child(div().min_w_0().child(error)),
                )
            })
            .child(
                div()
                    .id("worktrees-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .p(spacing)
                            .child(match &self.screen {
                                Screen::Browse => self.list(compact, cx),
                                Screen::Form => self.form.as_ref().map_or_else(
                                    || div().into_any_element(),
                                    |form| self.form(form, cx),
                                ),
                                Screen::Review(review) => Self::review(review, cx),
                                Screen::Created(entry) => Self::created(entry, cx),
                            }),
                    ),
            )
            .when_some(self.pending.as_ref(), |dialog, pending| {
                dialog.child(
                    div()
                        .id("worktrees-progress")
                        .debug_selector(|| "worktrees-progress".into())
                        .role(Role::Status)
                        .flex_none()
                        .px(spacing)
                        .py(px(7.))
                        .border_t_1()
                        .border_color(theme.border)
                        .bg(theme.accent.opacity(0.33))
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(pending.activity.label()),
                )
            })
            .child(self.footer(spacing, cx));
        Self::overlay(dialog, cx)
    }

    fn overlay(dialog: impl IntoElement, cx: &Context<'_, MainView>) -> AnyElement {
        div()
            .id("worktrees-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .occlude()
            .bg(cx.theme().background.opacity(0.72))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|main, _, window, cx| main.dismiss_worktrees(window, cx)),
            )
            .child(dialog)
            .into_any_element()
    }

    const fn title(&self) -> &'static str {
        match self.screen {
            Screen::Browse => "Git worktrees",
            Screen::Form => "New worktree",
            Screen::Review(_) => "Review new worktree",
            Screen::Created(_) => "Worktree created",
        }
    }

    fn header(&self, spacing: Pixels, cx: &Context<'_, MainView>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(11.))
            .px(spacing)
            .py(px(12.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .size(px(36.))
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(theme.magenta.opacity(0.12))
                    .child(
                        Icon::new(IconName::GitBranch)
                            .small()
                            .text_color(theme.magenta),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(px(16.)).font_semibold().child(self.title()))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(self.services.source.name.clone()),
                    ),
            )
            .child(tabbable_button(
                Button::new("close-worktrees")
                    .debug_selector(|| "close-worktrees".into())
                    .accessibility_id("close-worktrees")
                    .accessibility_label("Close worktrees")
                    .ghost()
                    .small()
                    .icon(IconName::X)
                    .tooltip("Close worktrees")
                    .disabled(self.busy())
                    .on_click(
                        cx.listener(|main, _, window, cx| main.dismiss_worktrees(window, cx)),
                    ),
                !self.busy(),
            ))
    }

    fn list(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let Some(entries) = &self.entries else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        v_flex()
            .gap(px(12.))
            .when(entries.is_empty(), |body| {
                body.child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child("No local worktrees found."),
                )
            })
            .when(!entries.is_empty(), |body| {
                body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child("Open a worktree to add it to Projects and start a fresh chat."),
                )
                .child(
                    v_flex()
                        .id("worktree-list")
                        .role(Role::List)
                        .min_w_0()
                        .gap(px(7.))
                        .children(
                            entries
                                .iter()
                                .enumerate()
                                .map(|(index, entry)| self.row(index, entry, compact, cx)),
                        ),
                )
            })
            .into_any_element()
    }

    fn row(
        &self,
        index: usize,
        entry: &RepositoryWorktree,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let branch = entry.branch.clone().unwrap_or_else(|| {
            if entry.availability == WorktreeAvailability::Bare {
                "Bare repository".into()
            } else if let Some(head) = &entry.head {
                format!(
                    "Detached HEAD · {}",
                    head.chars().take(10).collect::<String>()
                )
            } else {
                "No checkout".into()
            }
        });
        let enabled = entry.is_available() && self.pending.is_none();
        let open = entry.clone();
        let path = display_path(&entry.path);
        h_flex()
            .id(("worktree-row", index))
            .role(Role::ListItem)
            .items_center()
            .min_w_0()
            .gap(px(if compact { 8. } else { 12. }))
            .px(px(11.))
            .py(px(9.))
            .rounded(px(9.))
            .border_1()
            .border_color(if entry.current {
                theme.magenta.opacity(0.37)
            } else {
                theme.border
            })
            .bg(if entry.current {
                theme.magenta.opacity(0.055)
            } else {
                theme.background.opacity(0.39)
            })
            .when(!compact, |row| {
                row.child(
                    Icon::new(IconName::GitBranch)
                        .small()
                        .flex_none()
                        .text_color(if entry.current {
                            theme.magenta
                        } else {
                            theme.muted_foreground
                        }),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .min_w_0()
                            .gap(px(6.))
                            .items_center()
                            .child(div().min_w_0().font_medium().child(branch.clone()))
                            .when(entry.current, |row| {
                                row.child(status_tag("Current", theme.magenta))
                            })
                            .when(entry.locked, |row| {
                                row.child(status_tag("Locked", theme.muted_foreground))
                            })
                            .when(!entry.is_available(), |row| {
                                row.child(status_tag("Unavailable", theme.muted_foreground))
                            }),
                    )
                    .child(mono(path.clone(), cx).text_color(theme.muted_foreground)),
            )
            .child(tabbable_button(
                Button::new(("worktree-open", index))
                    .debug_selector(move || format!("worktree-open-{index}"))
                    .accessibility_id(format!("worktree-open-{index}"))
                    .accessibility_label(format!("Open chat in {branch}, {path}"))
                    .label("Open chat")
                    .small()
                    .outline()
                    .disabled(!enabled)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.open_worktree_entry(open.clone(), window, cx);
                    })),
                enabled,
            ))
    }

    fn form(&self, form: &Form, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let disabled = self.pending.is_some();
        v_flex().gap(px(18.))
            .child(v_flex().gap(px(6.))
                .child(div().font_medium().child("New branch"))
                .child(div().id("worktree-branch").debug_selector(|| "worktree-branch".into())
                    .child(Input::new(&form.branch).w_full().disabled(disabled).aria_label("New branch"))))
            .child(v_flex().gap(px(6.))
                .child(div().font_medium().child("Destination folder"))
                .child(div().id("worktree-destination").debug_selector(|| "worktree-destination".into())
                    .child(Input::new(&form.destination).w_full().disabled(disabled).aria_label("Destination folder")))
                .child(div().text_size(px(12.)).text_color(theme.muted_foreground)
                    .child("Leave blank to use the suggested folder, or enter a new absolute path.")))
            .into_any_element()
    }

    fn review(review: &WorktreeCreation, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        v_flex().gap(px(14.))
            .child(div().text_color(theme.muted_foreground)
                .child("Git will check out this commit in a separate folder, add it to Projects, and open a fresh chat."))
            .child(v_flex().w_full().gap(px(14.)).p(px(14.)).rounded(px(9.)).border_1().border_color(theme.border).bg(theme.background.opacity(0.56))
                .child(review_value("worktree-review-branch", "New branch", review.branch.clone(), cx))
                .child(review_value("worktree-review-head", "From HEAD", format!("{} · {}", review.head.branch.as_deref().unwrap_or("Detached HEAD"), review.head.oid), cx))
                .child(review_value("worktree-review-path", "Destination folder", display_path(&review.destination), cx)))
            .into_any_element()
    }

    fn created(entry: &RepositoryWorktree, cx: &Context<'_, MainView>) -> AnyElement {
        v_flex()
            .gap(px(14.))
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child("The checkout is ready. Open its folder in Projects to start a chat."),
            )
            .child(review_value(
                "created-worktree-path",
                "Destination folder",
                display_path(&entry.path),
                cx,
            ))
            .into_any_element()
    }

    fn footer(&self, spacing: Pixels, cx: &Context<'_, MainView>) -> impl IntoElement {
        let idle = self.pending.is_none();
        let row = h_flex()
            .flex_none()
            .justify_between()
            .items_center()
            .gap(px(8.))
            .px(spacing)
            .py(px(10.))
            .border_t_1()
            .border_color(cx.theme().border);
        let back = || {
            tabbable_button(
                button("worktree-back", "Back")
                    .ghost()
                    .disabled(!idle)
                    .on_click(cx.listener(|main, _, window, cx| main.back_worktrees(window, cx))),
                idle,
            )
        };
        match &self.screen {
            Screen::Browse => {
                let can_create = idle
                    && self.entries.as_ref().is_some_and(|entries| {
                        entries
                            .iter()
                            .any(|entry| entry.current && entry.is_available())
                    });
                row.child(tabbable_button(
                    button("worktree-refresh", "Refresh")
                        .outline()
                        .disabled(!idle)
                        .on_click(
                            cx.listener(|main, _, window, cx| main.reload_worktrees(window, cx)),
                        ),
                    idle,
                ))
                .child(tabbable_button(
                    button("worktree-new", "New worktree")
                        .primary()
                        .disabled(!can_create)
                        .on_click(
                            cx.listener(|main, _, window, cx| main.start_worktree_form(window, cx)),
                        ),
                    can_create,
                ))
            }
            Screen::Form => row.child(back()).child(tabbable_button(
                button("worktree-review", "Review worktree")
                    .primary()
                    .disabled(!idle)
                    .on_click(cx.listener(|main, _, window, cx| main.review_worktree(window, cx))),
                idle,
            )),
            Screen::Review(_) => row.child(back()).child(tabbable_button(
                button("worktree-create", "Create and open chat")
                    .primary()
                    .disabled(!idle)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.create_reviewed_worktree(window, cx);
                    })),
                idle,
            )),
            Screen::Created(entry) => {
                let entry = entry.clone();
                row.child(back()).child(tabbable_button(
                    button("worktree-retry-open", "Open project chat")
                        .primary()
                        .disabled(!idle)
                        .on_click(cx.listener(move |main, _, window, cx| {
                            main.open_worktree_entry(entry.clone(), window, cx);
                        })),
                    idle,
                ))
            }
        }
    }
}

fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .label(label)
        .small()
        .debug_selector(move || id.into())
        .accessibility_id(id)
        .accessibility_label(label)
}

fn status_tag(label: &'static str, color: gpui_kit::Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(color.opacity(0.10))
        .text_color(color)
        .text_size(px(11.))
        .child(label)
}

fn mono(value: String, cx: &Context<'_, MainView>) -> gpui_kit::Div {
    div()
        .min_w_0()
        .whitespace_normal()
        .font_family(cx.theme().mono_font_family.clone())
        .line_height(px(17.))
        .text_size(px(12.))
        .child(value)
}

fn review_value(
    id: &'static str,
    label: &'static str,
    value: String,
    cx: &Context<'_, MainView>,
) -> impl IntoElement {
    v_flex()
        .id(id)
        .debug_selector(move || id.into())
        .min_w_0()
        .gap(px(4.))
        .child(div().font_medium().child(label))
        .child(mono(value, cx))
}
