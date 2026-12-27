use gpui_kit::Entity;
use magenta_core::ProjectColor;

use super::*;

fn setup(
    cx: &mut TestAppContext,
    fixture: &Arc<OrganizationFixture>,
    projects: Vec<Project>,
    history: Vec<ConversationSummary>,
) -> (Entity<SidebarView>, VisualTestContext) {
    cx.update(gpui_kit::init);
    let catalog =
        ProjectCatalog::new(fixture.clone(), fixture.clone()).with_organization(fixture.clone());
    let sidebar_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = sidebar_slot.clone();
    let window = cx.open_window(size(px(760.), px(740.)), move |window, cx| {
        let sidebar = cx.new(|cx| {
            let mut sidebar = SidebarView::new(window, cx);
            sidebar.set_project_catalog(Some(catalog), cx);
            sidebar.set_projects(projects, cx);
            sidebar.set_history(history, cx);
            sidebar
        });
        slot.replace(Some(sidebar.clone()));
        Root::new(sidebar, window, cx)
    });
    let sidebar = sidebar_slot.take().unwrap();
    let visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    (sidebar, visual)
}

#[gpui_kit::test]
fn focus_temporarily_opens_group_and_surfaces_work_elsewhere(cx: &mut TestAppContext) {
    let fixture = Arc::new(OrganizationFixture::default());
    {
        let mut state = fixture.0.lock();
        state
            .groups
            .extend(["Studio", "Fieldwork"].map(|name| ProjectGroup {
                name: name.into(),
                collapsed: true,
            }));
        for (root, group, pinned, hidden) in [
            ("/work/site", "Studio", true, false),
            ("/work/mobile", "Studio", false, false),
            ("/work/maps", "Fieldwork", false, false),
            ("/work/importer", "Fieldwork", false, true),
        ] {
            state.preferences.insert(
                root.into(),
                ProjectPreferences {
                    group: Some(group.into()),
                    pinned,
                    hidden,
                    ..ProjectPreferences::default()
                },
            );
        }
    }
    let (sidebar, mut visual) = setup(
        cx,
        &fixture,
        vec![
            project("/work/site", "Site"),
            project("/work/mobile", "Mobile"),
            project("/work/maps", "Maps"),
            project("/work/importer", "Importer"),
            project("/work/idle", "Idle"),
        ],
        vec![
            conversation("/work/maps", 41),
            conversation("/work/importer", 42),
        ],
    );
    visual.update(|_, cx| {
        sidebar.update(cx, |sidebar, cx| {
            sidebar.set_run_indicator(ConversationId(41), Some(ConversationActivity::Running), cx);
            sidebar.set_run_indicator(
                ConversationId(42),
                Some(ConversationActivity::AwaitingApproval),
                cx,
            );
        });
    });

    assert!(visual.debug_bounds("project-row-/work/mobile").is_none());
    click(&mut visual, "project-group-actions-Studio");
    visual.update(|window, cx| window.within("popup-menu").click(0_usize, cx));
    assert!(visual.debug_bounds("leave-project-focus").is_some());
    assert!(visual.debug_bounds("project-row-/work/site").is_some());
    assert!(visual.debug_bounds("project-row-/work/mobile").is_some());
    assert!(visual.debug_bounds("project-row-/work/idle").is_none());
    assert!(visual.debug_bounds("project-group-Fieldwork").is_none());
    assert!(visual.debug_bounds("project-status-/work/maps").is_some());
    assert!(
        visual
            .debug_bounds("project-status-/work/importer")
            .is_some()
    );
    click(&mut visual, "project-disclosure-/work/importer");
    assert!(visual.debug_bounds("sidebar-conversation-42").is_some());
    assert!(fixture.0.lock().groups[0].collapsed);

    click(&mut visual, "projects-section-toggle");
    assert!(visual.debug_bounds("leave-project-focus").is_some());
    click(&mut visual, "leave-project-focus");
    click(&mut visual, "projects-section-toggle");
    assert!(visual.debug_bounds("leave-project-focus").is_none());
    assert!(visual.debug_bounds("project-row-/work/idle").is_some());
    assert!(visual.debug_bounds("project-row-/work/mobile").is_none());
    assert!(visual.debug_bounds("project-group-Fieldwork").is_some());
}

fn open_site_menu(visual: &mut VisualTestContext) {
    let row = visual
        .debug_bounds("project-row-/work/site")
        .unwrap()
        .center();
    visual.simulate_mouse_move(row, None, Modifiers::default());
    visual.run_until_parked();
    click(visual, "project-more-/work/site");
}

fn choose_color(visual: &mut VisualTestContext, label: &str) {
    open_site_menu(visual);
    let target = visual.update(|window, _| {
        window
            .within("popup-menu")
            .find_by_label("Project color")
            .bounds()
            .center()
    });
    visual.simulate_mouse_move(target, None, Modifiers::default());
    visual.run_until_parked();
    let swatch = visual.update(|window, _| {
        window
            .within("submenu")
            .find_by_label(label)
            .bounds()
            .center()
    });
    visual.simulate_click(swatch, Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn keyboard_opens_each_matching_project_menu(cx: &mut TestAppContext) {
    let fixture = Arc::new(OrganizationFixture::default());
    let (_sidebar, mut visual) = setup(
        cx,
        &fixture,
        vec![
            project("/work/first/api", "api"),
            project("/work/second/api", "api"),
        ],
        vec![],
    );
    visual.update(|w, cx| {
        w.activate_window();
        w.focus_next(cx);
    });
    visual.run_until_parked();
    for name in ["first/api", "second/api"] {
        let label = format!("Project actions for {name}");
        let reached = (0..32).any(|_| {
            visual.simulate_keystrokes("tab");
            visual.run_until_parked();
            visual.update(|w, _| w.find_by_label(&label).focused() == Some(true))
        });
        assert!(reached, "missing keyboard stop for {name}");
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|w, _| {
            w.within("popup-menu").find_by_label("New chat in project");
        });
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(visual.update(|w, _| w.try_find("popup-menu").is_none()));
    }
}

#[gpui_kit::test]
fn restoring_one_of_two_hidden_projects_identifies_its_folder(cx: &mut TestAppContext) {
    let fixture = Arc::new(OrganizationFixture::default());
    let projects = ["/work/first/api", "/work/second/api"].map(|root| {
        fixture.0.lock().preferences.insert(
            root.into(),
            ProjectPreferences {
                hidden: true,
                ..ProjectPreferences::default()
            },
        );
        project(root, "api")
    });
    let (_sidebar, mut visual) = setup(cx, &fixture, projects.into(), vec![]);
    click(&mut visual, "hidden-projects-toggle");
    visual.update(|w, _| {
        w.find_by_label("Restore first/api to Projects");
        w.find_by_label("Restore second/api to Projects");
    });
    click(&mut visual, "restore-hidden-project-/work/second/api");
    let state = fixture.0.lock();
    assert!(state.preferences[Path::new("/work/first/api")].hidden);
    assert!(!state.preferences[Path::new("/work/second/api")].hidden);
    drop(state);
}

#[gpui_kit::test]
fn hiding_and_restoring_a_project_preserves_its_color_pin_group_and_chats(cx: &mut TestAppContext) {
    let fixture = Arc::new(OrganizationFixture::default());
    {
        let mut state = fixture.0.lock();
        state.groups.push(ProjectGroup {
            name: "Studio".into(),
            collapsed: false,
        });
        state.preferences.insert(
            "/work/site".into(),
            ProjectPreferences {
                group: Some("Studio".into()),
                pinned: true,
                ..ProjectPreferences::default()
            },
        );
    }
    let (sidebar, mut visual) = setup(
        cx,
        &fixture,
        vec![project("/work/site", "Site")],
        vec![conversation("/work/site", 42)],
    );
    let root = Path::new("/work/site");
    choose_color(&mut visual, "Blue");
    assert_eq!(
        fixture.0.lock().preferences[root].color,
        Some(ProjectColor::Blue)
    );
    assert!(visual.debug_bounds("project-color-/work/site").is_some());

    open_site_menu(&mut visual);
    click_menu_item(&mut visual, "Hide from sidebar");
    assert!(visual.debug_bounds("project-row-/work/site").is_none());
    assert!(fixture.0.lock().preferences[root].hidden);
    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.registered_projects()[0].root, root);
        assert_eq!(sidebar.project_group(root), Some("Studio"));
        assert_eq!(sidebar.recent_chats(Some(root))[0].id, ConversationId(42));
    });

    click(&mut visual, "hidden-projects-toggle");
    click(&mut visual, "restore-hidden-project-/work/site");
    assert!(visual.debug_bounds("project-color-/work/site").is_some());
    assert!(visual.debug_bounds("hidden-projects-toggle").is_none());
    let prefs = fixture.0.lock().preferences[root].clone();
    assert_eq!(prefs.color, Some(ProjectColor::Blue));
    assert!(prefs.pinned);
    assert!(!prefs.hidden);
    click(&mut visual, "project-disclosure-/work/site");
    assert!(visual.debug_bounds("sidebar-conversation-42").is_some());

    choose_color(&mut visual, "No color");
    assert_eq!(fixture.0.lock().preferences[root].color, None);
    assert!(visual.debug_bounds("project-color-/work/site").is_none());
}
