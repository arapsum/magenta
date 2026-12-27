use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    AppContext as _, Modifiers, TestAppContext, VisualTestContext,
    component::Root,
    px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use magenta_application::ProjectCatalog;
use magenta_core::{
    ConversationId, ConversationMode, ConversationSummary, Project, ProjectGroup,
    ProjectOrganization, ProjectOrganizationChange, ProjectOrganizationStore, ProjectPreferences,
    ProjectStore, ProviderId, StorageFuture, Timestamp, WorkspaceBrowser, WorkspaceDocument,
    WorkspaceEntry, WorkspaceFuture,
};
use parking_lot::Mutex;

use super::super::{ConversationActivity, SidebarView};

#[path = "spaces.rs"]
mod spaces;

fn project(root: &str, name: &str) -> Project {
    Project {
        root: root.into(),
        name: name.into(),
        added_at: Timestamp(0),
        last_opened_at: Timestamp(1),
    }
}

fn conversation(root: &str, id: u64) -> ConversationSummary {
    ConversationSummary {
        id: ConversationId(id),
        title: "Inspect changes".into(),
        title_pending: false,
        preview: String::new(),
        pinned: false,
        mode: ConversationMode::Agent,
        workspace_root: Some(root.into()),
        provider: ProviderId::new("openai"),
        created_at: Timestamp(0),
        updated_at: Timestamp(0),
    }
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

fn click_menu_item(visual: &mut VisualTestContext, label: &str) {
    let target = visual.update(|window, _| {
        window
            .within("popup-menu")
            .find_by_label(label)
            .bounds()
            .center()
    });
    visual.simulate_click(target, Modifiers::default());
    visual.run_until_parked();
}

fn click_site_action(visual: &mut VisualTestContext, label: &str) {
    click(visual, "project-more-/work/site");
    click_menu_item(visual, label);
}

#[test]
fn only_matching_project_names_need_suffixes() {
    for count in [100, 500] {
        let mut projects: Vec<_> = (0..count)
            .map(|n| project(&format!("/work/{n}"), &format!("Folder {n}")))
            .collect();
        assert!(super::super::projects::matching_folders(&projects).is_empty());
        projects.extend([
            project("/work/first/api", "Service"),
            project("/work/second/api", "Service"),
            project("/work/third/api", "Service"),
        ]);
        let peers = super::super::projects::matching_folders(&projects);
        assert_eq!(peers.len(), 1);
        assert_eq!(peers["Service"].len(), 3);
    }
}

#[gpui_kit::test]
fn matching_project_names_keep_each_disclosure_on_its_own_folder(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (sidebar, visual) = cx.add_window_view(SidebarView::new);
    visual.update(|window, cx| {
        sidebar.update(cx, |sidebar, cx| {
            sidebar.set_projects(
                vec![
                    project("/work/first/api", "api"),
                    project("/work/second/api", "api"),
                    project("/work/web", "Docs"),
                ],
                cx,
            );
            sidebar.set_history(
                vec![
                    conversation("/work/first/api", 1),
                    conversation("/work/second/api", 2),
                ],
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });
    let second = visual.update(|window, _| {
        let first = window.find_by_label("Expand chats in first/api").bounds();
        let second = window.find_by_label("Expand chats in second/api").bounds();
        assert_ne!(first, second);
        window.find_by_label("New chat in Docs");
        second.center()
    });
    visual.simulate_click(second, Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("sidebar-conversation-1").is_none());
    assert!(visual.debug_bounds("sidebar-conversation-2").is_some());
    visual.update(|window, _| {
        window.find_by_label("Expand chats in first/api");
        window.find_by_label("Collapse chats in second/api");
    });
}

#[gpui_kit::test]
fn pinned_projects_and_review_indicators_survive_collapsed_chats(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (sidebar, visual) = cx.add_window_view(SidebarView::new);
    visual.update(|window, cx| {
        sidebar.update(cx, |sidebar, cx| {
            sidebar.set_projects(
                vec![
                    project("/work/files", "files"),
                    project("/work/notes", "notes"),
                    project("/work/website", "website"),
                ],
                cx,
            );
            sidebar.seed_project_organization(
                ProjectOrganization {
                    preferences: [
                        (
                            PathBuf::from("/work/notes"),
                            ProjectPreferences {
                                pinned: true,
                                display_name: Some("Studio".into()),
                                ..ProjectPreferences::default()
                            },
                        ),
                        (
                            PathBuf::from("/work/website"),
                            ProjectPreferences {
                                group: Some("Personal".into()),
                                ..ProjectPreferences::default()
                            },
                        ),
                    ]
                    .into(),
                    groups: vec![ProjectGroup {
                        name: "Personal".into(),
                        collapsed: true,
                    }],
                },
                cx,
            );
            sidebar.set_history(vec![conversation("/work/files", 42)], cx);
            sidebar.set_run_indicator(
                ConversationId(42),
                Some(ConversationActivity::AwaitingApproval),
                cx,
            );
            sidebar.set_active_project(Some("/work/notes".into()), cx);
            sidebar.set_project_git("/work/notes".into(), Some("main · 2 changed".into()), cx);
            let projects = sidebar.registered_projects();
            assert_eq!(projects[0].root, Path::new("/work/notes"));
            assert_eq!(projects[0].name, "Studio");
            assert_eq!(
                sidebar
                    .project_for_root(Path::new("/work/notes"))
                    .unwrap()
                    .name,
                "Studio"
            );
            assert_eq!(
                sidebar.project_group(Path::new("/work/website")),
                Some("Personal")
            );
        });
        window.draw(cx).clear(cx);
    });

    let pinned = visual.debug_bounds("project-row-/work/notes").unwrap();
    let unpinned = visual.debug_bounds("project-row-/work/files").unwrap();
    assert!(pinned.origin.y < unpinned.origin.y);
    assert!(visual.debug_bounds("project-group-Personal").is_some());
    assert!(visual.debug_bounds("project-row-/work/website").is_none());
    assert!(visual.debug_bounds("project-status-/work/files").is_some());
    assert!(visual.debug_bounds("project-git-changes").is_some());
    assert!(visual.debug_bounds("sidebar-conversation-42").is_none());

    click(visual, "project-disclosure-/work/files");
    assert!(visual.debug_bounds("sidebar-conversation-42").is_some());
    visual.update(|window, cx| {
        sidebar.update(cx, |sidebar, cx| {
            sidebar.set_run_indicator(ConversationId(42), None, cx);
            sidebar.set_active_project(Some("/work/files".into()), cx);
            sidebar.set_project_git("/work/notes".into(), Some("stale".into()), cx);
        });
        window.draw(cx).clear(cx);
    });
    assert!(visual.debug_bounds("project-status-/work/files").is_none());
    assert!(visual.debug_bounds("project-git-changes").is_none());
}

#[derive(Default)]
struct OrganizationFixture(Arc<Mutex<ProjectOrganization>>);

impl ProjectOrganizationStore for OrganizationFixture {
    fn project_organization(&self) -> StorageFuture<ProjectOrganization> {
        let state = self.0.lock().clone();
        Box::pin(async move { Ok(state) })
    }

    fn update_project_organization(
        &self,
        change: ProjectOrganizationChange,
    ) -> StorageFuture<ProjectOrganization> {
        let state = self.0.clone();
        Box::pin(async move {
            let mut state = state.lock();
            match change {
                ProjectOrganizationChange::SetDisplayName { root, name } => {
                    state.preferences.entry(root).or_default().display_name = name;
                }
                ProjectOrganizationChange::SetPinned { root, pinned } => {
                    state.preferences.entry(root).or_default().pinned = pinned;
                }
                ProjectOrganizationChange::SetColor { root, color } => {
                    state.preferences.entry(root).or_default().color = color;
                }
                ProjectOrganizationChange::SetHidden { root, hidden } => {
                    state.preferences.entry(root).or_default().hidden = hidden;
                }
                ProjectOrganizationChange::SetGroupCollapsed { name, collapsed } => {
                    state
                        .groups
                        .iter_mut()
                        .find(|group| group.name == name)
                        .unwrap()
                        .collapsed = collapsed;
                }
                _ => panic!("unexpected project organization action {change:?}"),
            }
            Ok(state.clone())
        })
    }
}

impl ProjectStore for OrganizationFixture {
    fn projects(&self) -> StorageFuture<Vec<Project>> {
        unreachable!()
    }

    fn upsert_project(&self, _: Project) -> StorageFuture<()> {
        unreachable!()
    }

    fn remove_project(&self, _: PathBuf) -> StorageFuture<()> {
        unreachable!()
    }
}

impl WorkspaceBrowser for OrganizationFixture {
    fn canonicalize_root(&self, _: PathBuf) -> WorkspaceFuture<PathBuf> {
        unreachable!()
    }

    fn list_directory(&self, _: PathBuf, _: String) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        unreachable!()
    }

    fn read_document(&self, _: PathBuf, _: String) -> WorkspaceFuture<WorkspaceDocument> {
        unreachable!()
    }
}

#[gpui_kit::test]
fn project_menu_edits_display_name_without_changing_the_folder(cx: &mut TestAppContext) {
    const SELECT_ALL: &str = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    cx.update(gpui_kit::init);
    let fixture = Arc::new(OrganizationFixture::default());
    {
        let mut state = fixture.0.lock();
        state.groups.push(ProjectGroup {
            name: "Client work".into(),
            collapsed: false,
        });
        state.preferences.insert(
            "/work/site".into(),
            ProjectPreferences {
                group: Some("Client work".into()),
                ..ProjectPreferences::default()
            },
        );
    }
    let catalog =
        ProjectCatalog::new(fixture.clone(), fixture.clone()).with_organization(fixture.clone());
    let sidebar_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = sidebar_slot.clone();
    let window = cx.open_window(size(px(680.), px(520.)), move |window, cx| {
        let sidebar = cx.new(|cx| {
            let mut sidebar = SidebarView::new(window, cx);
            sidebar.set_project_catalog(Some(catalog), cx);
            sidebar.set_projects(vec![project("/work/site", "site")], cx);
            sidebar.set_active_project(Some("/work/site".into()), cx);
            sidebar.set_history(Vec::new(), cx);
            sidebar
        });
        slot.replace(Some(sidebar.clone()));
        Root::new(sidebar, window, cx)
    });
    let sidebar = sidebar_slot.take().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click_site_action(&mut visual, "Rename display name…");
    assert!(visual.debug_bounds("project-editor").is_some());
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("  Web store  ");
    visual.simulate_keystrokes("enter");
    assert!(visual.debug_bounds("project-editor").is_none());
    sidebar.read_with(cx, |sidebar, _| {
        let project = sidebar.project_for_root(Path::new("/work/site")).unwrap();
        assert_eq!(project.root, Path::new("/work/site"));
        assert_eq!(project.name, "Web store");
    });
    assert_eq!(
        fixture.0.lock().preferences[Path::new("/work/site")]
            .display_name
            .as_deref(),
        Some("Web store")
    );

    click_site_action(&mut visual, "Pin project");
    assert!(fixture.0.lock().preferences[Path::new("/work/site")].pinned);

    click(&mut visual, "project-group-Client work");
    assert!(visual.debug_bounds("project-row-/work/site").is_some());
    assert!(fixture.0.lock().groups[0].collapsed);

    click_site_action(&mut visual, "Reset display name");
    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(
            sidebar
                .project_for_root(Path::new("/work/site"))
                .unwrap()
                .name,
            "site"
        );
    });
}
