use super::*;
use crate::{app::finder::FinderAction, components::sidebar::ConversationActivity};

struct PreviewPreferences(ProjectOrganization);

impl ProjectOrganizationStore for PreviewPreferences {
    fn project_organization(&self) -> StorageFuture<ProjectOrganization> {
        let snapshot = self.0.clone();
        Box::pin(async move { Ok(snapshot) })
    }

    fn update_project_organization(
        &self,
        _: ProjectOrganizationChange,
    ) -> StorageFuture<ProjectOrganization> {
        panic!("A project preview must not write preferences")
    }
}

fn folders() -> (Vec<Project>, ProjectOrganization) {
    let mut organization = ProjectOrganization {
        groups: vec![
            ProjectGroup {
                name: "Studio".into(),
                collapsed: false,
            },
            ProjectGroup {
                name: "Experiments".into(),
                collapsed: true,
            },
        ],
        ..ProjectOrganization::default()
    };
    let mut projects = Vec::new();
    for (folder, name, group) in [
        ("magenta", "Magenta", None),
        ("studio/web", "Atlas web", Some("Studio")),
        ("studio/atlas-ios", "Atlas iOS", Some("Studio")),
        ("labs/web", "City guide", Some("Experiments")),
        ("labs/reader", "Pocket reader", Some("Experiments")),
    ] {
        let root = PathBuf::from("/home/alex/projects").join(folder);
        organization.preferences.insert(
            root.clone(),
            ProjectPreferences {
                display_name: Some(name.to_owned()),
                group: group.map(str::to_owned),
                pinned: group.is_none(),
                ..ProjectPreferences::default()
            },
        );
        projects.push(Project {
            name: root.file_name().unwrap().to_string_lossy().into_owned(),
            root,
            added_at: Timestamp(1),
            last_opened_at: Timestamp(1),
        });
    }
    (projects, organization)
}

#[test]
#[ignore = "Renders project navigation with an in-memory catalog"]
fn export_project_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1280., 850.)),
        (AppearanceMode::Light, "light", (1280., 850.)),
        (AppearanceMode::Dark, "compact", (344., 456.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        cx.update_window(handle.into(), |_, window, cx| {
            let (projects, organization) = folders();
            let active = projects[0].clone();
            let now = chrono::Utc::now().timestamp_millis();
            let history = [
                (1, "Responsive layout for the editor", 18, Some(0)),
                (2, "Split view and reading width", 79, Some(0)),
                (3, "Designing the notes panel", 164, Some(0)),
                (4, "Search suggestions", 22, Some(1)),
                (5, "Onboarding flow", 30, Some(2)),
                (6, "Offline maps", 90, Some(3)),
                (7, "Understanding async Rust", 92, None),
                (8, "A plan for the week", 124, None),
            ]
            .into_iter()
            .map(|(id, title, minutes, index): (_, _, _, Option<usize>)| {
                let mut chat = summary(id, title);
                chat.workspace_root = index.map(|i| projects[i].root.clone());
                if chat.workspace_root.is_some() {
                    chat.mode = ConversationMode::Agent;
                }
                chat.updated_at = Timestamp(now - minutes * 60_000);
                chat.created_at = chat.updated_at;
                chat
            })
            .collect();
            view.update(cx, |main, cx| {
                main.sidebar.update(cx, |sidebar, cx| {
                    let ports = Arc::new(TestPorts::default());
                    let catalog = ProjectCatalog::new(ports.clone(), ports)
                        .with_organization(Arc::new(PreviewPreferences(organization.clone())));
                    sidebar.set_project_catalog(Some(catalog), cx);
                    sidebar.set_projects(projects, cx);
                    sidebar.seed_project_organization(organization, cx);
                    sidebar.set_history(history, cx);
                    for (id, activity) in [
                        (4, ConversationActivity::AwaitingApproval),
                        (6, ConversationActivity::NewReply),
                    ] {
                        sidebar.set_run_indicator(ConversationId(id), Some(activity), cx);
                    }
                });
                main.set_project(Some(active), window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-projects"));
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.on_finder_action(&FinderAction::Projects, window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-switcher"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(("finder-project-history", 0_usize), cx);
            view.update(cx, |main, cx| {
                main.finder_input
                    .update(cx, |input, cx| input.set_value("layout", window, cx));
                main.schedule_finder_search(window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-history"));
    }
}

#[test]
fn project_actions_have_embedded_icons() {
    use gpui_kit::assets::IconName as Glyph;
    for glyph in [
        Glyph::Folder,
        Glyph::FolderMinus,
        Glyph::FolderPlus,
        Glyph::FolderOpen,
        Glyph::Folders,
        Glyph::Pin,
        Glyph::PinOff,
        Glyph::Search,
        Glyph::MessageSquarePlus,
        Glyph::RotateCcw,
        Glyph::CircleAlert,
        Glyph::GitBranch,
        Glyph::GitFork,
        Glyph::Pencil,
        Glyph::Trash,
    ] {
        let path = glyph.path();
        assert!(
            PreviewAssets.load(&path).unwrap().is_some(),
            "missing {path}"
        );
    }
}
