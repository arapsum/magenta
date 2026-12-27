use gpui_kit::component::menu::PopupMenu;

use super::colors::{PROJECT_COLORS, color_style};
use super::*;

#[derive(Clone)]
struct ProjectMenuSettings {
    enabled: bool,
    pinned: bool,
    display_name: bool,
    color: Option<ProjectColor>,
    toggle_hidden: Option<bool>,
    group: Option<String>,
    groups: Vec<String>,
}

impl SidebarView {
    fn project_menu_settings(
        &self,
        project: &Project,
        active: bool,
        activity: ProjectActivity,
    ) -> Option<ProjectMenuSettings> {
        let prefs = self.project_preferences(&project.root);
        self.project_sidebar.loaded.then(|| ProjectMenuSettings {
            enabled: self.project_sidebar.can_edit() && !self.rename_is_open(),
            pinned: prefs.is_some_and(|prefs| prefs.pinned),
            display_name: prefs.is_some_and(|prefs| prefs.display_name.is_some()),
            color: prefs.and_then(|prefs| prefs.color),
            toggle_hidden: if self.project_is_hidden(&project.root) {
                Some(false)
            } else {
                (!active && !activity.in_progress()).then_some(true)
            },
            group: prefs.and_then(|prefs| prefs.group.clone()),
            groups: self
                .project_sidebar
                .organization
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect(),
        })
    }

    pub(super) fn project_actions(
        &self,
        project: &Project,
        name: &str,
        activity: ProjectActivity,
        row_name: SharedString,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let active = self.active_project.as_ref() == Some(&project.root);
        let project = project.clone();
        let view = view.clone();
        let debug_root = project.root.clone();
        let settings = self.project_menu_settings(&project, active, activity);
        let can_chat = crate::settings::active_backend(cx).supports_projects();
        let color = cx.theme().muted_foreground;
        div()
            .flex_none()
            .size(px(27.))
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
                    .accessibility_label(format!("Project actions for {name}"))
                    .when(!active, |button| {
                        button
                            .opacity(0.)
                            .group_hover(row_name, |style| style.opacity(1.))
                            .focus_visible(|style| style.opacity(1.))
                    })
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
                            .item(
                                event_item(
                                    "Attach to current chat",
                                    Glyph::FolderPlus,
                                    SidebarEvent::AttachProject(project.clone()),
                                    &view,
                                    window,
                                )
                                .disabled(!can_chat || active),
                            )
                            .item(event_item(
                                "Search project chats",
                                Glyph::Search,
                                SidebarEvent::SearchProject(project.clone()),
                                &view,
                                window,
                            ))
                            .item(event_item(
                                "Coding agents…",
                                Glyph::Bot,
                                SidebarEvent::ProjectAgents(project.clone()),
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
        let debug_name = name.clone();
        let focused = self.focused_project_group() == Some(group);
        let enabled = self.project_sidebar.can_edit() && !self.rename_is_open();
        Button::new("project-group-actions")
            .debug_selector(move || format!("project-group-actions-{debug_name}"))
            .ghost()
            .xsmall()
            .size(px(27.))
            .p_0()
            .icon(IconName::Ellipsis)
            .text_color(cx.theme().muted_foreground)
            .tooltip("Group actions")
            .accessibility_label(format!("Actions for {name}"))
            .dropdown_menu(move |menu, window, _| {
                menu.when(!focused, |menu| {
                    let group = name.clone();
                    menu.item(
                        PopupMenuItem::new("Focus group")
                            .icon(Icon::new(Glyph::Focus))
                            .on_click(window.listener_for(&view, move |sidebar, _, _, cx| {
                                sidebar.focus_project_group(Some(group.clone()), cx);
                            })),
                    )
                    .separator()
                })
                .item(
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

    let hidden = settings.toggle_hidden.unwrap_or(true);
    let (label, icon) = if hidden {
        ("Hide from sidebar", Glyph::EyeOff)
    } else {
        ("Restore to sidebar", Glyph::Eye)
    };
    let visibility = preference_item(
        label,
        icon,
        Change::SetHidden {
            root: root.clone(),
            hidden,
        },
        view,
        window,
    )
    .disabled(!settings.enabled || settings.toggle_hidden.is_none());

    let color_root = root.clone();
    let color_view = view.clone();
    let selected_color = settings.color;
    let enabled = settings.enabled;
    let settings = settings.clone();
    let view = view.clone();
    menu.submenu_with_icon(
        Some(Icon::new(Glyph::Palette)),
        "Project color",
        window,
        cx,
        move |menu, window, _| {
            color_menu(
                menu,
                &color_root,
                selected_color,
                enabled,
                &color_view,
                window,
            )
        },
    )
    .submenu_with_icon(
        Some(Icon::new(Glyph::Folders)),
        "Move to group",
        window,
        cx,
        move |menu, window, _| group_menu(menu, &root, &settings, &view, window),
    )
    .item(visibility)
}

fn color_menu(
    menu: PopupMenu,
    root: &Path,
    selection: Option<ProjectColor>,
    enabled: bool,
    view: &Entity<SidebarView>,
    window: &Window,
) -> PopupMenu {
    let mut menu = menu.check_side(gpui_kit::component::Side::Right);
    for color in std::iter::once(None).chain(PROJECT_COLORS.map(Some)) {
        let (label, icon) = color.map_or_else(
            || ("No color", Icon::new(Glyph::Circle)),
            |color| {
                let (label, swatch) = color_style(color);
                (label, Icon::new(Glyph::CircleDot).text_color(swatch))
            },
        );
        let change = ProjectOrganizationChange::SetColor {
            root: root.to_path_buf(),
            color,
        };
        menu = menu.item(
            PopupMenuItem::new(label)
                .icon(icon)
                .checked(color == selection)
                .disabled(!enabled || color == selection)
                .on_click(window.listener_for(view, move |sidebar, _, window, cx| {
                    sidebar.organize_project(change.clone(), window, cx);
                })),
        );
    }
    menu
}

fn group_menu(
    menu: PopupMenu,
    root: &Path,
    settings: &ProjectMenuSettings,
    view: &Entity<SidebarView>,
    window: &Window,
) -> PopupMenu {
    let mut menu = menu.max_w(px(260.)).scrollable(true);
    for name in &settings.groups {
        let current = settings.group.as_deref() == Some(name);
        menu = menu.item(
            PopupMenuItem::new(name.clone())
                .checked(current)
                .disabled(!settings.enabled || current)
                .on_click(window.listener_for(view, {
                    let change = ProjectOrganizationChange::SetProjectGroup {
                        root: root.to_path_buf(),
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
                ProjectOrganizationChange::SetProjectGroup {
                    root: root.to_path_buf(),
                    group: None,
                },
                view,
                window,
            )
            .disabled(!settings.enabled),
        );
    }
    menu.separator().item(
        edit_item(
            "New group…",
            Glyph::FolderPlus,
            ProjectEditTarget::CreateGroup(Some(root.to_path_buf())),
            view,
            window,
        )
        .disabled(!settings.enabled),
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
