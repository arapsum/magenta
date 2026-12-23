mod browse;
mod details;

use std::path::Path;

use gpui_kit::{
    AnyElement, App, Context, MouseButton, Pixels, Role, Size,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, FocusTrapElement as _, Icon, Sizable as _,
        StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div,
    prelude::*,
    px,
};
use magenta_core::{RepositoryCommitSummary, Timestamp};

use super::{CommitAction, CommitPanel, Load, MainView};
use crate::components::{tabbable_button, visual::floating_shadow};

impl MainView {
    pub(in crate::app) fn render_project_commits(
        &self,
        viewport: Size<Pixels>,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        self.commits
            .as_ref()
            .map(|panel| panel.render(viewport.width < px(540.), cx))
    }
}

impl CommitPanel {
    fn render(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let padding = px(if compact { 12. } else { 20. });
        let (title, glyph) = match (&self.details, &self.path) {
            (Some(details), _) if details.diff.is_some() => {
                ("Commit diff", IconName::GitCommitHorizontal)
            }
            (Some(_), _) => ("Commit details", IconName::GitCommitHorizontal),
            (None, Some(_)) => ("File history", IconName::Clock),
            (None, None) => ("Git commits", IconName::GitCommitHorizontal),
        };
        let dialog = v_flex()
            .id("project-commits")
            .debug_selector(|| "project-commits".into())
            .key_context("ProjectCommits")
            .track_focus(&self.focus)
            .focus_trap("project-commits-focus", &self.focus)
            .on_action(cx.listener(|main, action: &CommitAction, window, cx| {
                main.on_commit_action(*action, window, cx);
            }))
            .role(Role::Dialog)
            .aria_label(title)
            .w_full()
            .max_w(px(758.))
            .h_full()
            .max_h(px(610.))
            .min_h_0()
            .min_w_0()
            .rounded(px(14.))
            .shadow(floating_shadow(cx))
            .overflow_hidden()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_size(px(13.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.header(title, glyph, padding, cx))
            .child(self.details.as_ref().map_or_else(
                || self.browse(padding, compact, cx),
                |details| details.render(padding, cx),
            ));
        div()
            .id("commit-history-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .occlude()
            .bg(theme.background.opacity(0.72))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|main, _, window, cx| {
                    main.dismiss_commits(window, cx);
                }),
            )
            .child(dialog)
            .into_any_element()
    }

    fn header(
        &self,
        title: &'static str,
        glyph: IconName,
        padding: Pixels,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(padding)
            .py(px(12.))
            .border_b_1()
            .border_color(theme.border)
            .when(self.details.is_some(), |header| {
                header.child(tabbable_button(
                    icon_button("commit-back", "Back", IconName::ChevronLeft, cx)
                        .on_click(cx.listener(|main, _, window, cx| main.back_commits(window, cx))),
                    true,
                ))
            })
            .when(self.details.is_none(), |header| {
                header.child(
                    h_flex()
                        .size(px(36.))
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(9.))
                        .bg(theme.magenta.opacity(0.13))
                        .child(Icon::new(glyph).size(px(18.)).text_color(theme.magenta)),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(px(17.)).font_semibold().child(title))
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(div().min_w_0().truncate().child(self.project.name.clone()))
                            .when_some(self.path.as_deref(), |row, path| {
                                row.child(div().flex_none().child("·"))
                                    .child(mono(display_path(path), cx).min_w_0().truncate())
                            }),
                    ),
            )
            .when(self.details.is_none(), |header| {
                let pending = matches!(self.history, Load::Pending);
                header.child(tabbable_button(
                    icon_button(
                        "refresh-commits",
                        "Refresh commit history",
                        IconName::RefreshCw,
                        cx,
                    )
                    .disabled(pending)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.load_commit_history(window, cx);
                    })),
                    !pending,
                ))
            })
            .child(tabbable_button(
                icon_button("close-commits", "Close Git history", IconName::X, cx)
                    .on_click(cx.listener(|main, _, window, cx| main.dismiss_commits(window, cx))),
                true,
            ))
    }
}

fn icon_button(id: &'static str, label: &'static str, icon: IconName, cx: &App) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .tooltip(label)
        .ghost()
        .small()
        .size(px(30.))
        .p_0()
        .flex_none()
        .text_color(cx.theme().muted_foreground)
        .icon(Icon::new(icon).size(px(15.)))
}

pub(super) fn notice(id: &'static str, message: &str, error: bool, cx: &App) -> impl IntoElement {
    let color = if error {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    v_flex()
        .id(id)
        .debug_selector(move || id.into())
        .role(if error { Role::Alert } else { Role::Status })
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(16.))
        .text_color(color)
        .text_center()
        .when(error, |notice| {
            notice.child(Icon::new(IconName::CircleAlert).size(px(20.)))
        })
        .child(message.to_owned())
}

fn short_oid(oid: &str) -> &str {
    oid.get(..8).unwrap_or(oid)
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn subject(commit: &RepositoryCommitSummary) -> &str {
    if commit.summary.is_empty() {
        "(No commit message)"
    } else {
        &commit.summary
    }
}

fn author(commit: &RepositoryCommitSummary) -> &str {
    if commit.author.is_empty() {
        &commit.author_email
    } else {
        &commit.author
    }
}

fn date(timestamp: Timestamp) -> String {
    chrono::DateTime::from_timestamp_millis(timestamp.0)
        .map(|datetime| {
            datetime
                .with_timezone(&chrono::Local)
                .format("%-d %b %Y")
                .to_string()
        })
        .unwrap_or_default()
}

fn mono(text: impl Into<gpui_kit::SharedString>, cx: &App) -> gpui_kit::Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(12.))
        .child(text.into())
}
