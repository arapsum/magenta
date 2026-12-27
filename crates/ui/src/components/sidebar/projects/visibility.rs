use std::sync::Arc;

use super::*;

impl SidebarView {
    pub(super) fn project_lists(
        &self,
        projects: &[Project],
        activities: &HashMap<&Path, ProjectActivity>,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let focused = self.focused_project_group();
        let mut shown = Vec::new();
        let mut hidden = Vec::new();
        let mut active_elsewhere = Vec::new();
        for project in projects {
            let root = project.root.as_path();
            let parked = self.project_is_hidden(root);
            let outside_group =
                focused.is_some_and(|group| self.project_group(root) != Some(group.name.as_str()));
            if parked {
                hidden.push(project);
            }
            if parked || outside_group {
                let in_progress = activities
                    .get(root)
                    .is_some_and(|activity| activity.in_progress());
                let current_project = self.active_project.as_deref() == Some(root);
                if in_progress || (current_project && !outside_group) {
                    active_elsewhere.push(project);
                }
            } else {
                shown.push(project);
            }
        }
        let peers = matching_folders(projects);
        let mut lists = v_flex().w_full().gap(px(3.));
        if focused.is_some() {
            lists = lists
                .children(
                    shown
                        .iter()
                        .map(|project| self.project_tree(project, &peers, activities, view, cx)),
                )
                .when(shown.is_empty(), |list| {
                    list.child(
                        div()
                            .px(px(7.))
                            .py(px(4.))
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child("No visible projects."),
                    )
                });
        } else {
            lists = lists.children(
                shown
                    .iter()
                    .filter(|project| self.project_is_pinned(&project.root))
                    .map(|project| self.project_tree(project, &peers, activities, view, cx)),
            );
            for group in &self.project_sidebar.organization.groups {
                lists = lists
                    .child(self.project_group_tree(group, &shown, &peers, activities, view, cx));
            }
            lists = lists.children(
                shown
                    .iter()
                    .filter(|project| {
                        !self.project_is_pinned(&project.root)
                            && self.project_group(&project.root).is_none()
                    })
                    .map(|project| self.project_tree(project, &peers, activities, view, cx)),
            );
        }
        lists
            .when(!active_elsewhere.is_empty(), |lists| {
                lists.child(
                    v_flex()
                        .pt(px(3.))
                        .child(
                            div()
                                .debug_selector(|| "active-projects-heading".into())
                                .px(px(7.))
                                .py(px(4.))
                                .text_size(px(11.))
                                .font_medium()
                                .text_color(cx.theme().muted_foreground)
                                .child(if focused.is_some() {
                                    "Active elsewhere"
                                } else {
                                    "Active hidden projects"
                                }),
                        )
                        .children(active_elsewhere.iter().map(|project| {
                            self.project_tree(project, &peers, activities, view, cx)
                        })),
                )
            })
            .when(focused.is_none() && !hidden.is_empty(), |lists| {
                lists.child(self.hidden_projects(&hidden, &peers, view, cx))
            })
            .into_any_element()
    }

    pub(super) fn project_focus_bar(
        &self,
        group: &ProjectGroup,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let exit = view.clone();
        h_flex()
            .mx(px(3.))
            .min_w_0()
            .h(SECTION_LABEL_HEIGHT)
            .pl(px(6.))
            .items_center()
            .gap(px(4.))
            .rounded(ROW_RADIUS)
            .bg(cx.theme().sidebar_accent)
            .text_color(cx.theme().sidebar_accent_foreground)
            .child(Icon::new(Glyph::Focus).size(px(13.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.))
                    .font_medium()
                    .child(group.name.clone()),
            )
            .child(self.project_group_menu(group, view, cx))
            .child(
                Button::new("leave-project-focus")
                    .debug_selector(|| "leave-project-focus".into())
                    .ghost()
                    .xsmall()
                    .label("All projects")
                    .tooltip(format!("Exit focus on {}", group.name))
                    .accessibility_label("Exit group focus and show all projects")
                    .on_click(move |_, _, cx| {
                        exit.update(cx, |sidebar, cx| sidebar.focus_project_group(None, cx));
                    }),
            )
            .into_any_element()
    }

    fn hidden_projects(
        &self,
        projects: &[&Project],
        peers: &HashMap<&str, Vec<&Path>>,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let toggle = view.clone();
        let expanded = self.project_sidebar.hidden_expanded;
        let count = projects.len();
        v_flex()
            .id("hidden-projects")
            .pt(px(3.))
            .child(
                Button::new("hidden-projects-toggle")
                    .debug_selector(|| "hidden-projects-toggle".into())
                    .ghost()
                    .w_full()
                    .h(SECTION_LABEL_HEIGHT)
                    .px(px(6.))
                    .rounded(ROW_RADIUS)
                    .text_color(cx.theme().muted_foreground)
                    .accessibility_label(format!(
                        "{} hidden projects ({count})",
                        if expanded { "Collapse" } else { "Expand" }
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Icon::new(if expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .xsmall(),
                            )
                            .child(Icon::new(Glyph::EyeOff).size(px(13.)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .font_medium()
                                    .child("Hidden projects"),
                            )
                            .child(div().text_size(px(10.)).child(count.to_string())),
                    )
                    .on_click(move |_, _, cx| {
                        toggle.update(cx, |sidebar, cx| {
                            sidebar.project_sidebar.hidden_expanded = !expanded;
                            cx.notify();
                        });
                    }),
            )
            .when(expanded, |list| {
                list.children(projects.iter().map(|project| {
                    self.hidden_project_row(project, Self::row_name(project, peers), view, cx)
                }))
            })
            .into_any_element()
    }

    fn hidden_project_row(
        &self,
        project: &Project,
        name: String,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let root = project.root.clone();
        let debug_root = root.clone();
        let restore = format!("Restore {name} to Projects");
        let view = view.clone();
        h_flex()
            .id(Arc::<Path>::from(project.root.as_path()))
            .min_w_0()
            .h(SECTION_LABEL_HEIGHT)
            .ml(px(12.))
            .pl(px(8.))
            .border_l_1()
            .border_color(cx.theme().sidebar_border.opacity(0.72))
            .items_center()
            .gap(px(6.))
            .child(
                Icon::new(IconName::Folder)
                    .size(px(13.))
                    .text_color(cx.theme().muted_foreground),
            )
            .when_some(self.project_color(&project.root), |row, color| {
                row.child(div().flex_none().size(px(6.)).rounded_full().bg(color))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.))
                    .text_color(cx.theme().sidebar_foreground)
                    .child(name),
            )
            .child(
                Button::new("restore-hidden-project")
                    .debug_selector(move || {
                        format!("restore-hidden-project-{}", debug_root.display())
                    })
                    .ghost()
                    .xsmall()
                    .label("Restore")
                    .disabled(!self.project_sidebar.can_edit() || self.rename_is_open())
                    .tooltip(format!("Restore {} to Projects", project.root.display()))
                    .accessibility_label(restore)
                    .on_click(move |_, window, cx| {
                        view.update(cx, |sidebar, cx| {
                            sidebar.organize_project(
                                ProjectOrganizationChange::SetHidden {
                                    root: root.clone(),
                                    hidden: false,
                                },
                                window,
                                cx,
                            );
                        });
                    }),
            )
            .into_any_element()
    }
}
