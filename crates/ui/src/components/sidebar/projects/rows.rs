use crate::components::visual;
use std::sync::Arc;

use super::{colors::color_style, state::ProjectEdit, *};

impl SidebarView {
    pub(super) fn project_tree(
        &self,
        project: &Project,
        activities: &HashMap<&Path, ProjectActivity>,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let conversations = self.project_conversations(&project.root);
        let active = self.active_project.as_ref() == Some(&project.root);
        let expanded = self.expanded_projects.contains(&project.root);
        let activity = activities
            .get(project.root.as_path())
            .copied()
            .unwrap_or_default();
        let row = self
            .project_sidebar
            .edit
            .as_ref()
            .filter(|edit| matches!(&edit.target, ProjectEditTarget::DisplayName(root) if *root == project.root))
            .map_or_else(
                || self.project_row(project, activity, !conversations.is_empty(), view, cx),
                |edit| div().pl(px(22.)).child(self.project_editor(edit, view, cx)).into_any_element(),
            );
        v_flex()
            .id(Arc::<Path>::from(project.root.as_path()))
            .w_full()
            .min_w_0()
            .child(row)
            .when_some(
                self.project_sidebar.git_label.as_ref().filter(|_| active),
                |tree, label| tree.child(Self::project_git_button(label, view, cx)),
            )
            .when(expanded, |tree| {
                tree.children(conversations.into_iter().map(|conversation| {
                    div().pl(px(24.)).child(self.conversation_row(
                        conversation,
                        false,
                        view.clone(),
                        cx,
                    ))
                }))
            })
            .into_any_element()
    }

    fn row_name(&self, project: &Project) -> String {
        let colliding = self.projects.iter().filter(|other| {
            let name = self
                .project_preferences(&other.root)
                .and_then(|prefs| prefs.display_name.as_ref())
                .unwrap_or(&other.name);
            *name == project.name && other.root != project.root
        });
        if colliding.clone().next().is_none() {
            return project.name.clone();
        }
        let suffix = project_suffix(&project.root, &colliding.map(|other| other.root.as_path()));
        if project
            .root
            .file_name()
            .is_some_and(|name| name == project.name.as_str())
        {
            suffix.display().to_string()
        } else {
            format!("{} · {}", project.name, suffix.display())
        }
    }

    fn project_row(
        &self,
        project: &Project,
        activity: ProjectActivity,
        has_conversations: bool,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let expanded = self.expanded_projects.contains(&project.root);
        let active = self.active_project.as_ref() == Some(&project.root);
        let emphasized = active && self.active_conversation.is_none();
        #[allow(
            clippy::unnecessary_debug_formatting,
            reason = "escaped path bytes distinguish non-UTF-8 project rows"
        )]
        let group_name: SharedString = format!("project-row-{:?}", project.root.as_os_str()).into();
        let debug_root = project.root.clone();
        let name = self.row_name(project);
        let active_background = cx.theme().sidebar_accent;
        let hover_background = visual::row_hover(emphasized, cx);

        h_flex()
            .debug_selector(move || format!("project-row-{}", debug_root.display()))
            .relative()
            .group(group_name.clone())
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .rounded(ROW_RADIUS)
            .when(emphasized, |row| {
                row.bg(active_background).child(visual::selection_mark(cx))
            })
            .hover(move |row| row.bg(hover_background))
            .child(Self::project_disclosure(
                project,
                &name,
                expanded,
                has_conversations,
                view,
                cx,
            ))
            .child(self.project_button(project, name, has_conversations, activity, view, cx))
            .child(self.project_actions(project, active, activity, group_name, view, cx))
            .into_any_element()
    }

    fn project_disclosure(
        project: &Project,
        name: &str,
        expanded: bool,
        has_conversations: bool,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        if !has_conversations {
            return div().flex_none().size(px(22.)).into_any_element();
        }
        let root = project.root.clone();
        let debug_root = root.clone();
        let tooltip = if expanded {
            "Collapse project chats"
        } else {
            "Expand project chats"
        };
        let view = view.clone();
        Button::new("project-disclosure")
            .debug_selector(move || format!("project-disclosure-{}", debug_root.display()))
            .ghost()
            .xsmall()
            .size(px(22.))
            .p_0()
            .rounded(ROW_RADIUS)
            .icon(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .text_color(cx.theme().muted_foreground)
            .accessibility_label(format!("{tooltip} for {name}"))
            .tooltip(tooltip)
            .on_click(move |_, _, cx| {
                view.update(cx, |sidebar, cx| {
                    sidebar.toggle_project_expanded(root.clone(), cx);
                });
            })
            .into_any_element()
    }

    fn project_labels(
        &self,
        project: &Project,
        name: &str,
        has_conversations: bool,
        pinned: bool,
        activity: ProjectActivity,
    ) -> (String, String) {
        let action = if !has_conversations {
            "New chat in"
        } else if self.expanded_projects.contains(&project.root) {
            "Collapse chats in"
        } else {
            "Expand chats in"
        };
        let mut tooltip = format!("{action} {}", project.root.display());
        let mut accessible = format!("{action} {name}");
        if pinned {
            accessible.push_str(" · Pinned");
        }
        let color = self
            .project_preferences(&project.root)
            .and_then(|prefs| prefs.color);
        if let Some(color) = color {
            use std::fmt::Write as _;

            let label = color_style(color).0;
            _ = write!(&mut tooltip, " · {label} marker");
            _ = write!(&mut accessible, " · {label} marker");
        }
        if let Some(status) = activity.description() {
            use std::fmt::Write as _;

            _ = write!(&mut tooltip, " · {status}");
            _ = write!(&mut accessible, " · {status}");
        }
        (tooltip, accessible)
    }

    fn project_button(
        &self,
        project: &Project,
        name: String,
        has_conversations: bool,
        activity: ProjectActivity,
        view: &Entity<Self>,
        cx: &App,
    ) -> Button {
        let project_for_click = project.clone();
        let active = self.active_project.as_ref() == Some(&project.root);
        let pinned = self.project_is_pinned(&project.root);
        let view = view.clone();
        let (tooltip, accessible) =
            self.project_labels(project, &name, has_conversations, pinned, activity);
        let debug_root = project.root.clone();
        let marker_root = project.root.clone();

        Button::new("project-activate")
            .tooltip(tooltip)
            .accessibility_label(accessible)
            .ghost()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(3.))
            .rounded(ROW_RADIUS)
            .text_color(if active {
                cx.theme().sidebar_accent_foreground
            } else {
                cx.theme().sidebar_foreground
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        (if pinned {
                            Icon::new(Glyph::Pin)
                        } else if has_conversations
                            && self.expanded_projects.contains(&project.root)
                        {
                            Icon::new(IconName::FolderOpen)
                        } else {
                            Icon::new(IconName::Folder)
                        })
                        .size(px(14.))
                        .text_color(if active || pinned {
                            cx.theme().magenta
                        } else {
                            cx.theme().muted_foreground
                        }),
                    )
                    .when_some(self.project_color(&project.root), |row, color| {
                        row.child(
                            div()
                                .debug_selector(move || {
                                    format!("project-color-{}", marker_root.display())
                                })
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(color),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_medium()
                            .when(active, gpui_kit::component::StyledExt::font_semibold)
                            .child(name),
                    )
                    .when_some(activity.render(cx), |row, activity| {
                        row.child(
                            div()
                                .debug_selector(move || {
                                    format!("project-status-{}", debug_root.display())
                                })
                                .flex_none()
                                .child(activity),
                        )
                    }),
            )
            .on_click(move |_, _, cx| {
                view.update(cx, |sidebar, cx| {
                    if has_conversations {
                        sidebar.toggle_project_expanded(project_for_click.root.clone(), cx);
                    } else {
                        cx.emit(SidebarEvent::NewProjectChat(project_for_click.clone()));
                    }
                });
            })
    }

    fn project_git_button(label: &str, view: &Entity<Self>, cx: &App) -> AnyElement {
        let view = view.clone();
        div()
            .pl(px(22.))
            .pr(px(4.))
            .child(
                Button::new("project-git-changes")
                    .debug_selector(|| "project-git-changes".into())
                    .ghost()
                    .w_full()
                    .h(px(23.))
                    .px(px(4.))
                    .rounded(ROW_RADIUS)
                    .text_color(cx.theme().muted_foreground)
                    .tooltip(format!("Open changes · {label}"))
                    .accessibility_label(format!("Open project changes · {label}"))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .items_center()
                            .gap(px(6.))
                            .child(Icon::new(Glyph::GitBranch).size(px(12.)))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(10.5))
                                    .child(label.to_owned()),
                            ),
                    )
                    .on_click(move |_, _, cx| {
                        view.update(cx, |_, cx| cx.emit(SidebarEvent::ProjectChanges));
                    }),
            )
            .into_any_element()
    }

    pub(super) fn project_editor(
        &self,
        edit: &ProjectEdit,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let keys_view = view.clone();
        let save_view = view.clone();
        let cancel_view = view.clone();
        let can_save = self.project_sidebar.can_edit();
        v_flex()
            .id("project-editor")
            .debug_selector(|| "project-editor".into())
            .key_context("ProjectEdit")
            .on_action(move |_: &CancelProjectEdit, _, cx| {
                keys_view.update(cx, Self::cancel_project_edit);
            })
            .min_w_0()
            .gap(px(2.))
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap(px(2.))
                    .items_center()
                    .child(
                        Input::new(&edit.input)
                            .appearance(false)
                            .bordered(false)
                            .flex_1()
                            .min_w_0()
                            .h(px(28.))
                            .px(px(6.))
                            .rounded(ROW_RADIUS)
                            .border_1()
                            .border_color(if edit.error.is_some() {
                                cx.theme().danger
                            } else {
                                cx.theme().ring
                            })
                            .bg(cx.theme().background)
                            .text_size(px(12.))
                            .accessibility_id("project-name-editor")
                            .aria_label(edit.target.label()),
                    )
                    .child(
                        Button::new("save-project-name")
                            .ghost()
                            .xsmall()
                            .size(px(22.))
                            .p_0()
                            .icon(IconName::Check)
                            .tooltip("Save name")
                            .accessibility_label("Save name")
                            .disabled(!can_save)
                            .on_click(move |_, window, cx| {
                                save_view.update(cx, |sidebar, cx| {
                                    sidebar.commit_project_edit(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("cancel-project-name")
                            .ghost()
                            .xsmall()
                            .size(px(22.))
                            .p_0()
                            .icon(IconName::Close)
                            .tooltip("Cancel edit")
                            .accessibility_label("Cancel edit")
                            .on_click(move |_, _, cx| {
                                cancel_view.update(cx, Self::cancel_project_edit);
                            }),
                    ),
            )
            .when_some(edit.error, |editor, error| {
                editor.child(
                    div()
                        .pl(px(4.))
                        .pb(px(3.))
                        .text_size(px(11.))
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .into_any_element()
    }
}
