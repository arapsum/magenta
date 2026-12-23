use gpui_kit::component::menu::PopupMenu;

use super::*;

#[derive(Clone)]
struct ProjectMenuSettings {
    enabled: bool,
    pinned: bool,
    display_name: bool,
    group: Option<String>,
    groups: Vec<String>,
}

impl SidebarView {
    pub(super) fn project_actions(
        &self,
        project: &Project,
        active: bool,
        row_name: SharedString,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let project = project.clone();
        let view = view.clone();
        let debug_root = project.root.clone();
        let prefs = self.project_preferences(&project.root);
        let settings = self.project_sidebar.loaded.then(|| ProjectMenuSettings {
            enabled: self.project_sidebar.can_edit() && !self.rename_is_open(),
            pinned: prefs.is_some_and(|prefs| prefs.pinned),
            display_name: prefs.is_some_and(|prefs| prefs.display_name.is_some()),
            group: prefs.and_then(|prefs| prefs.group.clone()),
            groups: self
                .project_sidebar
                .organization
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect(),
        });
        let can_chat = crate::settings::active_backend(cx).supports_projects();
        let color = cx.theme().muted_foreground;
        div()
            .flex_none()
            .size(px(27.))
            .when(!active, |row| {
                row.invisible()
                    .group_hover(row_name, gpui_kit::Styled::visible)
            })
            .child(
                Button::new("project-actions")
                    .debug_selector(move || format!("project-more-{}", debug_root.display()))
                    .ghost()
                    .xsmall()
                    .size(px(27.))
                    .p_0()
                    .icon(IconName::Ellipsis)
                    .text_color(color)
                    .tooltip("Project actions")
                    .accessibility_label("Project actions")
                    .dropdown_menu(move |menu, window, cx| {
                        let mut menu = menu
                            .min_w(px(191.))
                            .scrollable(true)
                            .item(
                                event_item(
                                    "New chat in project",
                                    Glyph::MessageSquarePlus,
                                    SidebarEvent::NewProjectChat(project.clone()),
                                    &view,
                                    window,
                                )
                                .disabled(!can_chat),
                            )
                            .item(event_item(
                                "Search project chats",
                                Glyph::Search,
                                SidebarEvent::SearchProject(project.clone()),
                                &view,
                                window,
                            ))
                            .item(event_item(
                                "Linked worktrees…",
                                Glyph::GitFork,
                                SidebarEvent::ProjectWorktrees(project.clone()),
                                &view,
                                window,
                            ));
                        if let Some(settings) = &settings {
                            menu = project_settings_menu(
                                menu.separator(),
                                &project,
                                settings,
                                &view,
                                window,
                                cx,
                            );
                        }
                        menu.separator().item(event_item(
                            "Forget project",
                            Glyph::FolderMinus,
                            SidebarEvent::ForgetProject(project.root.clone()),
                            &view,
                            window,
                        ))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn project_group_menu(
        &self,
        group: &ProjectGroup,
        view: &Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let view = view.clone();
        let name = group.name.clone();
        let enabled = self.project_sidebar.can_edit() && !self.rename_is_open();
        Button::new("project-group-actions")
            .ghost()
            .xsmall()
            .size(px(27.))
            .p_0()
            .icon(IconName::Ellipsis)
            .text_color(cx.theme().muted_foreground)
            .tooltip("Group actions")
            .accessibility_label(format!("Actions for {name}"))
            .dropdown_menu(move |menu, window, _| {
                menu.item(
                    edit_item(
                        "Rename group…",
                        Glyph::Pencil,
                        ProjectEditTarget::RenameGroup(name.clone()),
                        &view,
                        window,
                    )
                    .disabled(!enabled),
                )
                .item(
                    preference_item(
                        "Delete group",
                        Glyph::Trash,
                        ProjectOrganizationChange::DeleteGroup { name: name.clone() },
                        &view,
                        window,
                    )
                    .disabled(!enabled),
                )
            })
    }
}

fn project_settings_menu(
    mut menu: PopupMenu,
    project: &Project,
    settings: &ProjectMenuSettings,
    view: &Entity<SidebarView>,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    use ProjectOrganizationChange as Change;

    let root = project.root.clone();
    let (label, icon) = if settings.pinned {
        ("Unpin project", Glyph::PinOff)
    } else {
        ("Pin project", Glyph::Pin)
    };
    menu = menu
        .item(
            preference_item(
                label,
                icon,
                Change::SetPinned {
                    root: root.clone(),
                    pinned: !settings.pinned,
                },
                view,
                window,
            )
            .disabled(!settings.enabled),
        )
        .item(
            edit_item(
                "Rename display name…",
                Glyph::Pencil,
                ProjectEditTarget::DisplayName(root.clone()),
                view,
                window,
            )
            .disabled(!settings.enabled),
        );
    if settings.display_name {
        menu = menu.item(
            preference_item(
                "Reset display name",
                Glyph::RotateCcw,
                Change::SetDisplayName {
                    root: root.clone(),
                    name: None,
                },
                view,
                window,
            )
            .disabled(!settings.enabled),
        );
    }

    let settings = settings.clone();
    let view = view.clone();
    menu.submenu_with_icon(
        Some(Icon::new(Glyph::Folders)),
        "Move to group",
        window,
        cx,
        move |menu, window, _| {
            let mut menu = menu.max_w(px(260.)).scrollable(true);
            for name in &settings.groups {
                let current = settings.group.as_deref() == Some(name);
                menu = menu.item(
                    PopupMenuItem::new(name.clone())
                        .checked(current)
                        .disabled(!settings.enabled || current)
                        .on_click(window.listener_for(&view, {
                            let change = Change::SetProjectGroup {
                                root: root.clone(),
                                group: Some(name.clone()),
                            };
                            move |sidebar, _, window, cx| {
                                sidebar.organize_project(change.clone(), window, cx);
                            }
                        })),
                );
            }
            if settings.group.is_some() {
                menu = menu.item(
                    preference_item(
                        "Remove from group",
                        Glyph::FolderMinus,
                        Change::SetProjectGroup {
                            root: root.clone(),
                            group: None,
                        },
                        &view,
                        window,
                    )
                    .disabled(!settings.enabled),
                );
            }
            menu.separator().item(
                edit_item(
                    "New group…",
                    Glyph::FolderPlus,
                    ProjectEditTarget::CreateGroup(Some(root.clone())),
                    &view,
                    window,
                )
                .disabled(!settings.enabled),
            )
        },
    )
}

fn preference_item(
    label: &'static str,
    icon: Glyph,
    change: ProjectOrganizationChange,
    view: &Entity<SidebarView>,
    window: &Window,
) -> PopupMenuItem {
    PopupMenuItem::new(label)
        .icon(Icon::new(icon))
        .on_click(window.listener_for(view, move |sidebar, _, window, cx| {
            sidebar.organize_project(change.clone(), window, cx);
        }))
}

fn edit_item(
    label: &'static str,
    icon: Glyph,
    target: ProjectEditTarget,
    view: &Entity<SidebarView>,
    window: &Window,
) -> PopupMenuItem {
    PopupMenuItem::new(label)
        .icon(Icon::new(icon))
        .on_click(window.listener_for(view, move |sidebar, _, window, cx| {
            sidebar.start_project_edit(target.clone(), window, cx);
        }))
}

fn event_item(
    label: &'static str,
    icon: Glyph,
    event: SidebarEvent,
    view: &Entity<SidebarView>,
    window: &Window,
) -> PopupMenuItem {
    PopupMenuItem::new(label)
        .icon(Icon::new(icon))
        .on_click(window.listener_for(view, move |_, _, _, cx| cx.emit(event.clone())))
}
