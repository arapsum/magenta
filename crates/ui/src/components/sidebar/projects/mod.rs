mod activity;
mod menus;
mod rows;
mod state;

use std::collections::HashMap;

use gpui_kit::assets::IconName as Glyph;
use magenta_core::{Project, ProjectGroup, ProjectOrganizationChange};

pub(super) use activity::activity_icon;
pub(super) use state::{CancelProjectEdit, ProjectSidebarState};

use activity::ProjectActivity;
use state::ProjectEditTarget;

use super::*;

impl SidebarView {
    pub(super) fn render_projects(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        let can_add = crate::settings::active_backend(cx).supports_projects();
        let groups = &self.project_sidebar.organization.groups;
        if !can_add && self.projects.is_empty() && groups.is_empty() {
            return div().into_any_element();
        }

        let expanded = self.projects_disclosure.is_expanded();
        let projects = self.registered_projects();
        let activities = self.project_activities();
        let collapsed_activity = (!expanded).then(|| {
            ProjectActivity::combined(
                projects
                    .iter()
                    .filter_map(|project| activities.get(project.root.as_path())),
            )
        });
        let mut section = v_flex()
            .w_full()
            .gap(px(3.))
            .pt(px(7.))
            .child(self.projects_header(view, can_add, expanded, collapsed_activity, cx));
        if !expanded {
            return section.into_any_element();
        }

        if let Some(error) = self.project_sidebar.error {
            let retry_view = view.clone();
            section = section.child(
                v_flex()
                    .px(px(7.))
                    .items_start()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(error)
                    .when(!self.project_sidebar.loaded, |notice| {
                        notice.child(
                            Button::new("retry-project-preferences")
                                .ghost()
                                .xsmall()
                                .label("Retry")
                                .on_click(move |_, _, cx| {
                                    retry_view.update(cx, Self::load_project_organization);
                                }),
                        )
                    }),
            );
        }
        if let Some(edit) = &self.project_sidebar.edit
            && matches!(edit.target, ProjectEditTarget::CreateGroup(_))
        {
            section = section.child(self.project_editor(edit, view, cx));
        }
        if projects.is_empty() && groups.is_empty() {
            return section
                .when(can_add, |section| {
                    section.child(
                        div()
                            .px(px(8.))
                            .pb(px(4.))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Add a project to work with files."),
                    )
                })
                .into_any_element();
        }

        section = section.children(
            projects
                .iter()
                .filter(|project| self.project_is_pinned(&project.root))
                .map(|project| self.project_tree(project, &activities, view, cx)),
        );
        for group in groups {
            section =
                section.child(self.project_group_tree(group, &projects, &activities, view, cx));
        }
        section
            .children(
                projects
                    .iter()
                    .filter(|project| {
                        !self.project_is_pinned(&project.root)
                            && self.project_group(&project.root).is_none()
                    })
                    .map(|project| self.project_tree(project, &activities, view, cx)),
            )
            .into_any_element()
    }

    fn projects_header(
        &self,
        view: &Entity<Self>,
        can_add: bool,
        expanded: bool,
        collapsed_activity: Option<ProjectActivity>,
        cx: &App,
    ) -> AnyElement {
        let toggle_view = view.clone();
        let switch_view = view.clone();
        let group_view = view.clone();
        let add_view = view.clone();
        let title = if expanded {
            "Collapse projects"
        } else {
            "Expand projects"
        };
        let tooltip = collapsed_activity
            .and_then(ProjectActivity::description)
            .map_or_else(|| title.to_owned(), |status| format!("{title} · {status}"));

        h_flex()
            .w_full()
            .h(SECTION_LABEL_HEIGHT)
            .items_center()
            .child(
                Button::new("projects-section-toggle")
                    .debug_selector(|| "projects-section-toggle".into())
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .h(SECTION_LABEL_HEIGHT)
                    .px(px(7.))
                    .rounded(ROW_RADIUS)
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(7.))
                            .child(Icon::new(IconName::Folder).xsmall())
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .child("Projects"),
                            )
                            .children(collapsed_activity.and_then(|status| status.render(cx))),
                    )
                    .tooltip(tooltip.clone())
                    .accessibility_label(tooltip)
                    .on_click(move |_, _, cx| {
                        toggle_view.update(cx, Self::toggle_projects_expanded);
                    }),
            )
            .when(!self.projects.is_empty(), |header| {
                header.child(
                    Button::new("switch-project")
                        .debug_selector(|| "switch-project".into())
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronsUpDown)
                        .tooltip("Switch project")
                        .accessibility_id("switch-project")
                        .accessibility_label("Switch project")
                        .on_click(move |_, _, cx| {
                            switch_view
                                .update(cx, |_, cx| cx.emit(SidebarEvent::OpenProjectSwitcher));
                        }),
                )
            })
            .when(expanded && self.project_sidebar.can_edit(), |header| {
                header.child(
                    Button::new("create-project-group")
                        .debug_selector(|| "create-project-group".into())
                        .ghost()
                        .xsmall()
                        .icon(Glyph::FolderPlus)
                        .tooltip("Create project group")
                        .accessibility_id("create-project-group")
                        .accessibility_label("Create project group")
                        .on_click(move |_, window, cx| {
                            group_view.update(cx, |sidebar, cx| {
                                sidebar.start_project_edit(
                                    ProjectEditTarget::CreateGroup(None),
                                    window,
                                    cx,
                                );
                            });
                        }),
                )
            })
            .when(can_add, |header| {
                header.child(
                    Button::new("add-project")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip("Add project")
                        .accessibility_id("add-project")
                        .accessibility_label("Add project")
                        .on_click(move |_, _, cx| {
                            add_view.update(cx, |_, cx| cx.emit(SidebarEvent::AddProject));
                        }),
                )
            })
            .into_any_element()
    }

    fn project_group_tree(
        &self,
        group: &ProjectGroup,
        projects: &[Project],
        activities: &HashMap<&Path, ProjectActivity>,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let members: Vec<_> = projects
            .iter()
            .filter(|project| {
                !self.project_is_pinned(&project.root)
                    && self.project_group(&project.root) == Some(group.name.as_str())
            })
            .collect();
        let header = self
            .project_sidebar
            .edit
            .as_ref()
            .filter(|edit| matches!(&edit.target, ProjectEditTarget::RenameGroup(name) if *name == group.name))
            .map_or_else(
                || {
                    let activity = ProjectActivity::combined(
                        members.iter().filter_map(|project| activities.get(project.root.as_path())),
                    );
                    self.project_group_header(group, members.len(), activity, view, cx)
                },
                |edit| self.project_editor(edit, view, cx),
            );
        v_flex()
            .min_w_0()
            .gap(px(1.))
            .child(header)
            .when(!group.collapsed && !members.is_empty(), |tree| {
                tree.child(
                    v_flex()
                        .min_w_0()
                        .ml(px(11.))
                        .pl(px(6.))
                        .border_l_1()
                        .border_color(cx.theme().sidebar_border.opacity(0.72))
                        .children(
                            members
                                .into_iter()
                                .map(|project| self.project_tree(project, activities, view, cx)),
                        ),
                )
            })
            .into_any_element()
    }

    fn project_group_header(
        &self,
        group: &ProjectGroup,
        count: usize,
        activity: ProjectActivity,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let debug_name = group.name.clone();
        let name = group.name.clone();
        let collapsed = group.collapsed;
        let change = ProjectOrganizationChange::SetGroupCollapsed {
            name: name.clone(),
            collapsed: !collapsed,
        };
        let toggle_view = view.clone();
        let tooltip = format!("{} {name}", if collapsed { "Expand" } else { "Collapse" });
        let tooltip = if let Some(status) = activity.description().filter(|_| collapsed) {
            format!("{tooltip} · {status}")
        } else {
            tooltip
        };
        h_flex()
            .id(format!("project-group-{name}"))
            .w_full()
            .min_w_0()
            .h(SECTION_LABEL_HEIGHT)
            .items_center()
            .child(
                Button::new("project-group-toggle")
                    .debug_selector(move || format!("project-group-{debug_name}"))
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(px(6.))
                    .rounded(ROW_RADIUS)
                    .text_color(cx.theme().muted_foreground)
                    .tooltip(tooltip.clone())
                    .accessibility_label(tooltip)
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Icon::new(if collapsed {
                                    IconName::ChevronRight
                                } else {
                                    IconName::ChevronDown
                                })
                                .xsmall(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.))
                                    .font_medium()
                                    .child(name),
                            )
                            .when(collapsed && count > 0, |row| {
                                row.child(div().text_size(px(10.)).child(count.to_string()))
                            })
                            .when(collapsed, |row| row.children(activity.render(cx))),
                    )
                    .on_click(move |_, window, cx| {
                        toggle_view.update(cx, |sidebar, cx| {
                            sidebar.cancel_project_edit(cx);
                            sidebar.organize_project(change.clone(), window, cx);
                        });
                    }),
            )
            .child(self.project_group_menu(group, view, cx))
            .into_any_element()
    }
}
