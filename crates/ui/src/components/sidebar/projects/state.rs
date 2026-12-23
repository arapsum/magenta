use magenta_application::ProjectCatalog;
use magenta_core::{
    Project, ProjectOrganization, ProjectOrganizationChange, ProjectPreferences, StorageErrorKind,
};

use super::*;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub(in crate::components::sidebar) struct CancelProjectEdit;

#[derive(Default)]
pub(in crate::components::sidebar) struct ProjectSidebarState {
    catalog: Option<ProjectCatalog>,
    pub(super) organization: ProjectOrganization,
    pub(in crate::components::sidebar) loaded: bool,
    task: Option<gpui_kit::Task<()>>,
    reload_after_save: bool,
    pub(super) error: Option<&'static str>,
    pub(super) edit: Option<ProjectEdit>,
    pub(in crate::components::sidebar) git_label: Option<String>,
    focused_group: Option<String>,
    pub(super) hidden_expanded: bool,
}

impl ProjectSidebarState {
    pub(in crate::components::sidebar) const fn is_editing(&self) -> bool {
        self.edit.is_some()
    }

    pub(super) const fn can_edit(&self) -> bool {
        self.catalog.is_some() && self.loaded && self.task.is_none()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum ProjectEditTarget {
    DisplayName(PathBuf),
    CreateGroup(Option<PathBuf>),
    RenameGroup(String),
}

impl ProjectEditTarget {
    pub(super) const fn label(&self) -> &'static str {
        match self {
            Self::DisplayName(_) => "Project display name",
            Self::CreateGroup(_) | Self::RenameGroup(_) => "Group name",
        }
    }

    fn change(&self, name: String) -> ProjectOrganizationChange {
        match self {
            Self::DisplayName(root) => ProjectOrganizationChange::SetDisplayName {
                root: root.clone(),
                name: Some(name),
            },
            Self::CreateGroup(project) => ProjectOrganizationChange::CreateGroup {
                name,
                project: project.clone(),
            },
            Self::RenameGroup(group) => ProjectOrganizationChange::RenameGroup {
                name: group.clone(),
                new_name: name,
            },
        }
    }
}

pub(super) struct ProjectEdit {
    pub(super) target: ProjectEditTarget,
    original: String,
    pub(super) input: Entity<InputState>,
    pub(super) error: Option<&'static str>,
    _subscription: Subscription,
}

impl SidebarView {
    pub(crate) fn set_project_catalog(
        &mut self,
        catalog: Option<ProjectCatalog>,
        cx: &mut Context<'_, Self>,
    ) {
        self.project_sidebar = ProjectSidebarState {
            catalog: catalog.filter(ProjectCatalog::supports_organization),
            ..ProjectSidebarState::default()
        };
        if !self.projects.is_empty() {
            self.load_project_organization(cx);
        }
        cx.notify();
    }

    pub(crate) fn registered_projects(&self) -> Vec<Project> {
        let mut projects: Vec<_> = self
            .projects
            .iter()
            .map(|project| self.project_with_display_name(project))
            .collect();
        projects.sort_by_key(|project| !self.project_is_pinned(&project.root));
        projects
    }

    pub(crate) fn project_group(&self, root: &Path) -> Option<&str> {
        self.project_preferences(root)?.group.as_deref()
    }

    pub(crate) fn set_project_git(
        &mut self,
        root: PathBuf,
        label: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.active_project == Some(root) && self.project_sidebar.git_label != label {
            self.project_sidebar.git_label = label;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(crate) fn seed_project_organization(
        &mut self,
        organization: ProjectOrganization,
        cx: &mut Context<'_, Self>,
    ) {
        self.project_sidebar.organization = organization;
        self.project_sidebar.loaded = true;
        cx.notify();
    }

    pub(in crate::components::sidebar) fn project_with_display_name(
        &self,
        project: &Project,
    ) -> Project {
        let mut project = project.clone();
        if let Some(name) = self
            .project_preferences(&project.root)
            .and_then(|preferences| preferences.display_name.as_ref())
        {
            project.name.clone_from(name);
        }
        project
    }

    pub(super) fn project_preferences(&self, root: &Path) -> Option<&ProjectPreferences> {
        self.project_sidebar.organization.preferences.get(root)
    }

    pub(super) fn project_is_pinned(&self, root: &Path) -> bool {
        self.project_preferences(root)
            .is_some_and(|preferences| preferences.pinned)
    }

    pub(super) fn project_is_hidden(&self, root: &Path) -> bool {
        self.project_preferences(root)
            .is_some_and(|preferences| preferences.hidden)
    }

    pub(super) fn focused_project_group(&self) -> Option<&ProjectGroup> {
        let name = self.project_sidebar.focused_group.as_deref()?;
        self.project_sidebar
            .organization
            .groups
            .iter()
            .find(|group| group.name == name)
    }

    pub(super) fn focus_project_group(
        &mut self,
        group: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.cancel_project_edit(cx);
        self.project_sidebar.focused_group = group;
        cx.notify();
    }

    pub(in crate::components::sidebar) fn prune_project_organization(&mut self) {
        self.project_sidebar
            .organization
            .preferences
            .retain(|root, _| self.projects.iter().any(|project| project.root == *root));
        self.expanded_projects.retain(|root| {
            self.projects.iter().any(|project| project.root == *root)
                || self.active_project.as_ref() == Some(root)
        });
        if self.project_sidebar.edit.as_ref().is_some_and(|edit| {
            matches!(&edit.target, ProjectEditTarget::DisplayName(root)
                if !self.projects.iter().any(|project| project.root == *root))
        }) {
            self.project_sidebar.edit = None;
        }
        if self.focused_project_group().is_none() {
            self.project_sidebar.focused_group = None;
        }
        self.project_sidebar.hidden_expanded &= self
            .project_sidebar
            .organization
            .preferences
            .values()
            .any(|preferences| preferences.hidden);
    }

    pub(in crate::components::sidebar) fn load_project_organization(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(catalog) = self.project_sidebar.catalog.clone() else {
            return;
        };
        if self.project_sidebar.task.is_some() {
            self.project_sidebar.reload_after_save = true;
            return;
        }
        self.project_sidebar.error = None;
        self.project_sidebar.task = Some(cx.spawn(async move |view, cx| {
            let result = catalog.project_organization().await;
            _ = view.update(cx, |sidebar, cx| {
                match result {
                    Ok(organization) => {
                        sidebar.project_sidebar.organization = organization;
                        sidebar.project_sidebar.loaded = true;
                        sidebar.prune_project_organization();
                    }
                    Err(source) => {
                        tracing::warn!(
                            operation = "project.organization.load",
                            kind = ?source.kind,
                            "could not load project organization"
                        );
                        sidebar.project_sidebar.error = Some("Could not load project preferences.");
                    }
                }
                sidebar.finish_project_task(cx);
            });
        }));
        cx.notify();
    }

    fn finish_project_task(&mut self, cx: &mut Context<'_, Self>) {
        self.project_sidebar.task = None;
        if std::mem::take(&mut self.project_sidebar.reload_after_save) {
            self.load_project_organization(cx);
        }
        cx.notify();
    }

    pub(super) fn start_project_edit(
        &mut self,
        target: ProjectEditTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.project_sidebar.can_edit() || self.rename_is_open() {
            return;
        }
        let original = match &target {
            ProjectEditTarget::DisplayName(root) => {
                let Some(project) = self.project_for_root(root) else {
                    return;
                };
                project.name
            }
            ProjectEditTarget::CreateGroup(_) => String::new(),
            ProjectEditTarget::RenameGroup(name) => name.clone(),
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(target.label()));
        input.update(cx, |input, cx| {
            input.set_value(original.clone(), window, cx);
            input.set_selected_range(0..original.len(), cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |sidebar, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if let Some(edit) = &mut sidebar.project_sidebar.edit
                        && edit.error.take().is_some()
                    {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { shift: false, .. } => {
                    sidebar.commit_project_edit(window, cx);
                }
                _ => {}
            },
        );
        self.project_sidebar.edit = Some(ProjectEdit {
            target,
            original,
            input: input.clone(),
            error: None,
            _subscription: subscription,
        });
        self.project_sidebar.error = None;
        input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn commit_project_edit(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(edit) = &mut self.project_sidebar.edit else {
            return;
        };
        let name = edit.input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            edit.error = Some("Enter a name.");
            cx.notify();
        } else if name == edit.original {
            self.cancel_project_edit(cx);
        } else {
            let change = edit.target.change(name);
            self.organize_project(change, window, cx);
        }
    }

    pub(in crate::components::sidebar) fn cancel_project_edit(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_sidebar.edit.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn organize_project(
        &mut self,
        change: ProjectOrganizationChange,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.project_sidebar.can_edit() {
            return;
        }
        if let ProjectOrganizationChange::SetHidden { root, hidden: true } = &change
            && (self.active_project.as_ref() == Some(root)
                || self
                    .project_activities()
                    .get(root.as_path())
                    .is_some_and(|activity| activity.in_progress()))
        {
            self.project_sidebar.error =
                Some("Hide projects after switching away and finishing work.");
            cx.notify();
            return;
        }
        let Some(catalog) = self.project_sidebar.catalog.clone() else {
            return;
        };
        self.project_sidebar.error = None;
        let group_renamed = match &change {
            ProjectOrganizationChange::RenameGroup { name, new_name } => {
                Some((name.clone(), new_name.clone()))
            }
            _ => None,
        };
        let editor_change = matches!(
            &change,
            ProjectOrganizationChange::SetDisplayName { name: Some(_), .. }
                | ProjectOrganizationChange::CreateGroup { .. }
                | ProjectOrganizationChange::RenameGroup { .. }
        );
        if editor_change && let Some(edit) = &self.project_sidebar.edit {
            edit.input
                .update(cx, |input, cx| input.set_disabled(true, cx));
        }
        self.project_sidebar.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = catalog.update_project_organization(change).await;
            _ = view.update_in(window, |sidebar, window, cx| {
                match result {
                    Ok(organization) => {
                        sidebar.project_sidebar.organization = organization;
                        if let Some((name, new_name)) = group_renamed
                            && sidebar.project_sidebar.focused_group.as_ref() == Some(&name)
                        {
                            sidebar.project_sidebar.focused_group = Some(new_name);
                        }
                        sidebar.prune_project_organization();
                        if editor_change {
                            sidebar.cancel_project_edit(cx);
                        }
                    }
                    Err(source) => {
                        tracing::warn!(
                            operation = "project.organization.save",
                            kind = ?source.kind,
                            "could not save project organization"
                        );
                        let message = match source.kind {
                            StorageErrorKind::Conflict => {
                                Some("A group with this name already exists.")
                            }
                            StorageErrorKind::InvalidData => {
                                Some("Use 1 to 80 printable characters.")
                            }
                            _ => None,
                        }
                        .unwrap_or("Could not save project preferences.");
                        if let Some(edit) = sidebar
                            .project_sidebar
                            .edit
                            .as_mut()
                            .filter(|_| editor_change)
                        {
                            edit.error = Some(message);
                            edit.input
                                .update(cx, |input, cx| input.set_disabled(false, cx));
                            edit.input.read(cx).focus_handle(cx).focus(window, cx);
                        } else {
                            sidebar.project_sidebar.error = Some(message);
                        }
                    }
                }
                sidebar.finish_project_task(cx);
            });
        }));
        cx.notify();
    }
}
