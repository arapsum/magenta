use magenta_core::ProjectColor;

use super::*;
use crate::components::sidebar::ConversationActivity;

struct SpacePreferences(ProjectOrganization);

#[test]
#[ignore = "Exports the native pending send with a sample project"]
fn export_project_send_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1540., 870.)),
        (AppearanceMode::Light, "compact", (390., 600.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let project =
                    main.project_for_history(PathBuf::from("/home/alex/projects/hono-crud"), cx);
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.set_projects(vec![project.clone()], cx);
                });
                main.set_project(Some(project), window, cx);
                main.tab.workbench_open = name == "dark";
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt(
                        "Create a Hono backend that demonstrates CRUD.",
                        window,
                        cx,
                    );
                });
                main.operation = Operation::Preparing;
                main.update_composer_availability(cx);
                cx.notify();
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-send"));
    }
}

impl ProjectOrganizationStore for SpacePreferences {
    fn project_organization(&self) -> StorageFuture<ProjectOrganization> {
        let organization = self.0.clone();
        Box::pin(async move { Ok(organization) })
    }

    fn update_project_organization(
        &self,
        _: ProjectOrganizationChange,
    ) -> StorageFuture<ProjectOrganization> {
        panic!("A project preview must not write preferences")
    }
}

fn spaces() -> (Vec<Project>, ProjectOrganization) {
    let mut organization = ProjectOrganization {
        groups: vec![
            ProjectGroup {
                name: "Studio".into(),
                collapsed: false,
            },
            ProjectGroup {
                name: "Fieldwork".into(),
                collapsed: false,
            },
        ],
        ..ProjectOrganization::default()
    };
    let projects = [
        ("magenta", "Magenta", Some("Studio"), ProjectColor::Blue),
        ("studio/web", "Web", Some("Studio"), ProjectColor::Violet),
        (
            "fieldwork/web",
            "Web",
            Some("Fieldwork"),
            ProjectColor::Teal,
        ),
        (
            "offline-maps",
            "Offline maps",
            Some("Fieldwork"),
            ProjectColor::Amber,
        ),
        (
            "old-importer",
            "Legacy importer",
            Some("Fieldwork"),
            ProjectColor::Rose,
        ),
        ("design-kit", "Design kit", None, ProjectColor::Green),
        ("first/api", "api", None, ProjectColor::Blue),
        ("second/api", "api", None, ProjectColor::Teal),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (folder, display_name, group, color))| {
        let root = PathBuf::from("/home/alex/projects").join(folder);
        organization.preferences.insert(
            root.clone(),
            ProjectPreferences {
                display_name: Some(display_name.into()),
                group: group.map(str::to_owned),
                color: Some(color),
                pinned: index == 0 || index == 4,
                hidden: matches!(index, 4 | 6 | 7),
            },
        );
        Project {
            name: root.file_name().unwrap().to_string_lossy().into_owned(),
            root,
            added_at: Timestamp(1),
            last_opened_at: Timestamp(1),
        }
    })
    .collect();
    (projects, organization)
}

#[test]
fn project_spaces_have_required_icons() {
    use gpui_kit::assets::IconName as Glyph;

    for glyph in [
        Glyph::Circle,
        Glyph::CircleDot,
        Glyph::Eye,
        Glyph::EyeOff,
        Glyph::Focus,
        Glyph::Palette,
    ] {
        assert!(PreviewAssets.load(&glyph.path()).unwrap().is_some());
    }
}

#[test]
#[ignore = "Renders focused and hidden project navigation with local sample data"]
fn export_project_spaces_previews() {
    for (appearance, name) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, handle, view) = preview(appearance, (1120., 790.), false);
        cx.update_window(handle.into(), |_, window, cx| {
            let (projects, organization) = spaces();
            let mut active = projects[0].clone();
            active.name = "Magenta".into();
            let now = chrono::Utc::now().timestamp_millis();
            let history = [
                (1, "Workspace layout", 0, 11),
                (2, "Migration checklist", 0, 75),
                (3, "Onboarding screens", 1, 26),
                (4, "Update map annotations", 2, 15),
                (5, "Review offline data changes", 3, 34),
                (6, "Import a sample collection", 4, 130),
            ]
            .into_iter()
            .map(|(id, title, index, minutes)| {
                let mut chat = summary(id, title);
                chat.workspace_root = Some(projects[index].root.clone());
                chat.mode = ConversationMode::Agent;
                chat.updated_at = Timestamp(now - minutes * 60_000);
                chat.created_at = chat.updated_at;
                chat
            })
            .collect();
            view.update(cx, |main, cx| {
                main.sidebar.update(cx, |sidebar, cx| {
                    let ports = Arc::new(TestPorts::default());
                    let catalog = ProjectCatalog::new(ports.clone(), ports)
                        .with_organization(Arc::new(SpacePreferences(organization.clone())));
                    sidebar.set_project_catalog(Some(catalog), cx);
                    sidebar.set_projects(projects, cx);
                    sidebar.seed_project_organization(organization, cx);
                    sidebar.set_history(history, cx);
                    for (id, activity) in [
                        (4, ConversationActivity::Running),
                        (5, ConversationActivity::AwaitingApproval),
                    ] {
                        sidebar.set_run_indicator(ConversationId(id), Some(activity), cx);
                    }
                });
                main.set_project(Some(active), window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("hidden-projects-toggle", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-spaces"));
        cx.update_window(handle.into(), |_, window, cx| {
            window
                .within("project-group-Studio")
                .click("project-group-actions", cx);
            window.within("popup-menu").click(0_usize, cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-focused-projects"));
        cx.update_window(handle.into(), |_, window, cx| {
            use gpui_kit::test::TestQueryExt as _;

            window.press("tab", cx);
            for _ in 0..64 {
                if window
                    .find_by_label("Project actions for Web · studio/web")
                    .focused()
                    == Some(true)
                {
                    return;
                }
                window.focus_next(cx);
                window.render_frame(cx);
            }
            panic!("keyboard focus on the inactive Web project actions");
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-actions-focus"));
    }
}
