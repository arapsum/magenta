mod agents;
pub use agents::AgentRow;
mod account_dropdown;
mod account_menu;
mod model;
mod profile;
mod projects;
pub use projects::activity_icon;
mod rendering;
mod state;
#[cfg(test)]
#[path = "../../../test/components/sidebar/mod.rs"]
mod tests;
use projects::{CancelProjectEdit, ProjectSidebarState};
use state::{ConversationActionData, HistoryActionState, RenameState};

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use crate::app::AccountState;
use crate::{app::OpenConversationFinder, components::sidebar::state::DisclosureState};
use gpui_kit::base::{Align, Placement, PopoverState, Positioner, actions::Cancel};
use gpui_kit::component::{
    ActiveTheme as _, Collapsible, Disableable as _, ElementExt as _, Icon, IconName,
    Selectable as _, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    sidebar::{Sidebar, SidebarCollapsible, SidebarItem},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable as _, InteractiveElement as _, IntoElement, KeyBinding, MouseButton,
    ParentElement as _, Render, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, deferred, div, prelude::FluentBuilder as _, px,
};

pub use model::{
    ConversationActivity, ConversationId, ConversationPeriod, ConversationSummary, SidebarEvent,
};
pub(super) use profile::{ProfileDetails, profile_details};

use self::model::title_matches;

pub const EXPANDED_WIDTH: gpui_kit::Pixels = px(296.);
const ROW_HEIGHT: gpui_kit::Pixels = px(38.);
const ROW_RADIUS: gpui_kit::Pixels = px(9.);
const SECTION_LABEL_HEIGHT: gpui_kit::Pixels = px(28.);
const INITIAL_RECENCY_LIMIT: usize = 6;
const RECENCY_PAGE_SIZE: usize = 6;
const ACCOUNT_MENU_WIDTH: gpui_kit::Pixels = px(296.);
const ACCOUNT_MENU_GAP: gpui_kit::Pixels = px(6.);

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct CancelConversationRename;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceSelection {
    Chat,
    Configuration,
    Launcher,
    Agent(u64),
}

pub struct SidebarView {
    pub(crate) selection: WorkspaceSelection,
    pub(crate) agents: Vec<AgentRow>,
    collapsed: bool,
    conversations: Vec<ConversationSummary>,
    archived: Vec<ConversationSummary>,
    showing_archived: bool,
    projects: Vec<magenta_core::Project>,
    projects_disclosure: DisclosureState,
    expanded_projects: HashSet<PathBuf>,
    active_project: Option<PathBuf>,
    project_sidebar: ProjectSidebarState,
    active_conversation: Option<ConversationId>,
    finder_launcher_focus: FocusHandle,
    account: AccountState,
    naming: HashSet<ConversationId>,
    pinned_disclosure: DisclosureState,
    collapsed_periods: std::collections::BTreeSet<ConversationPeriod>,
    recency_limit: usize,
    history_status: Option<&'static str>,
    history_failed: bool,
    history_actions: HistoryActionState,
    rename: Option<RenameState>,
    rename_subscription: Option<Subscription>,
}

impl SidebarView {
    pub fn new(_window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        cx.bind_keys([
            KeyBinding::new(
                "escape",
                CancelConversationRename,
                Some("ConversationRename"),
            ),
            KeyBinding::new("escape", CancelProjectEdit, Some("ProjectEdit")),
        ]);
        Self {
            collapsed: false,
            selection: WorkspaceSelection::Chat,
            agents: Vec::new(),
            conversations: Vec::new(),
            archived: Vec::new(),
            showing_archived: false,
            projects: Vec::new(),
            projects_disclosure: DisclosureState::Expanded,
            expanded_projects: HashSet::new(),
            active_project: None,
            project_sidebar: ProjectSidebarState::default(),
            active_conversation: None,
            finder_launcher_focus: cx.focus_handle(),
            account: AccountState::Restoring,
            naming: HashSet::new(),
            pinned_disclosure: DisclosureState::Expanded,
            collapsed_periods: std::collections::BTreeSet::new(),
            recency_limit: INITIAL_RECENCY_LIMIT,
            history_status: Some("Loading conversations…"),
            history_failed: false,
            history_actions: HistoryActionState::Disabled,
            rename: None,
            rename_subscription: None,
        }
    }

    pub(crate) fn toggle_collapsed(&mut self, cx: &mut Context<'_, Self>) {
        self.cancel_project_edit(cx);
        self.collapsed = !self.collapsed;
        cx.notify();
    }

    pub(crate) fn toggle_projects_expanded(&mut self, cx: &mut Context<'_, Self>) {
        self.cancel_project_edit(cx);
        self.projects_disclosure.toggle();
        cx.notify();
    }

    pub(crate) const fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    #[cfg(test)]
    pub(crate) const fn active_conversation(&self) -> Option<ConversationId> {
        self.active_conversation
    }
    pub(crate) fn focus_finder_launcher(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.finder_launcher_focus.focus(window, cx);
    }

    pub(crate) fn recent_chats(&self, project: Option<&Path>) -> Vec<&ConversationSummary> {
        // History arrives newest first, before pin and date grouping.
        self.conversations
            .iter()
            .filter(|chat| chat.workspace_root.as_deref() == project)
            .take(3)
            .collect()
    }

    pub(crate) fn matching_conversations(
        &self,
        query: &str,
    ) -> Vec<(ConversationId, SharedString, SharedString)> {
        self.conversations
            .iter()
            .filter(|conversation| title_matches(&conversation.title, query))
            .map(|conversation| {
                (
                    conversation.id,
                    conversation.title.clone().into(),
                    conversation.updated.clone().into(),
                )
            })
            .collect()
    }

    pub(crate) fn saved_chat(&self, id: ConversationId) -> Option<&ConversationSummary> {
        self.conversations
            .iter()
            .chain(&self.archived)
            .find(|chat| chat.id == id)
    }

    pub(crate) fn title_for(&self, id: ConversationId) -> Option<String> {
        self.saved_chat(id).map(|chat| chat.title.clone())
    }

    pub(crate) fn is_archived(&self, id: ConversationId) -> bool {
        self.archived
            .iter()
            .any(|conversation| conversation.id == id)
    }

    pub(crate) const fn rename_is_open(&self) -> bool {
        self.rename.is_some() || self.project_sidebar.is_editing()
    }

    pub(crate) fn set_archived_history(
        &mut self,
        summaries: Vec<magenta_core::ConversationSummary>,
        cx: &mut Context<'_, Self>,
    ) {
        Self::replace_summaries(&mut self.archived, summaries);
        cx.notify();
    }

    pub(crate) fn move_archived(
        &mut self,
        id: ConversationId,
        archived: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let (source, destination) = if archived {
            (&mut self.conversations, &mut self.archived)
        } else {
            (&mut self.archived, &mut self.conversations)
        };
        if let Some(index) = source.iter().position(|item| item.id == id) {
            destination.insert(0, source.remove(index));
            cx.notify();
        }
    }

    pub(crate) fn title_pending(&self, id: ConversationId) -> Option<bool> {
        self.conversations
            .iter()
            .chain(&self.archived)
            .find(|conversation| conversation.id == id)
            .map(|conversation| conversation.title_pending)
    }

    pub(crate) fn set_naming(
        &mut self,
        id: ConversationId,
        active: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if active {
            self.naming.insert(id);
        } else {
            self.naming.remove(&id);
        }
        cx.notify();
    }

    pub(crate) fn apply_title(
        &mut self,
        id: ConversationId,
        title: String,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(conversation) = self
            .conversations
            .iter_mut()
            .chain(&mut self.archived)
            .find(|conversation| conversation.id == id)
        {
            self.naming.remove(&id);
            conversation.title_pending = false;
            conversation.title = title;
            cx.notify();
        }
    }

    fn new_chat(cx: &mut Context<'_, Self>) {
        cx.emit(SidebarEvent::NewChat);
        cx.notify();
    }

    fn select_conversation(id: ConversationId, cx: &mut Context<'_, Self>) {
        cx.emit(SidebarEvent::OpenConversation(id));
        cx.notify();
    }

    fn project_conversations(&self, root: &Path) -> Vec<&ConversationSummary> {
        self.conversations
            .iter()
            .filter(|conversation| {
                conversation.mode == magenta_core::ConversationMode::Agent
                    && conversation.workspace_root.as_deref() == Some(root)
            })
            .collect()
    }

    fn belongs_to_registered_project(&self, conversation: &ConversationSummary) -> bool {
        conversation.mode == magenta_core::ConversationMode::Agent
            && conversation
                .workspace_root
                .as_ref()
                .is_some_and(|root| self.projects.iter().any(|project| project.root == *root))
    }

    pub(crate) fn set_projects(
        &mut self,
        projects: Vec<magenta_core::Project>,
        cx: &mut Context<'_, Self>,
    ) {
        let registrations_changed = projects.len() != self.projects.len()
            || projects.iter().any(|project| {
                !self.projects.iter().any(|previous| {
                    previous.root == project.root && previous.added_at == project.added_at
                })
            });
        self.projects = projects;
        if registrations_changed {
            self.prune_project_organization();
        }
        if registrations_changed || !self.project_sidebar.loaded {
            self.load_project_organization(cx);
        }
        cx.notify();
    }

    pub(crate) fn set_active_project(&mut self, root: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        if self.active_project == root {
            return;
        }
        if let Some(root) = &root {
            self.expanded_projects.insert(root.clone());
        }
        self.active_project = root;
        self.project_sidebar.git_label = None;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn active_project(&self) -> Option<PathBuf> {
        self.active_project.clone()
    }

    pub(crate) fn projects(&self) -> &[magenta_core::Project] {
        &self.projects
    }

    pub(crate) fn project_for_root(&self, root: &Path) -> Option<magenta_core::Project> {
        self.projects
            .iter()
            .find(|project| project.root == root)
            .map(|project| self.project_with_display_name(project))
    }

    fn start_rename(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.rename_is_open() || !self.history_actions.is_enabled() {
            return;
        }
        let Some(original) = self
            .conversations
            .iter()
            .chain(&self.archived)
            .find(|conversation| conversation.id == id)
            .map(|conversation| conversation.title.clone())
        else {
            return;
        };

        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |input, cx| {
            input.set_value(original.clone(), window, cx);
            input.set_selected_range(0..original.len(), cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |sidebar, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => sidebar.clear_rename_validation(cx),
                InputEvent::PressEnter { shift: false, .. } | InputEvent::Blur => {
                    sidebar.commit_rename(window, cx);
                }
                _ => {}
            },
        );
        self.rename = Some(RenameState {
            id,
            original,
            input: input.clone(),
            invalid: false,
            saving: false,
        });
        self.rename_subscription = Some(subscription);
        input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn clear_rename_validation(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(rename) = &mut self.rename
            && rename.invalid
        {
            rename.invalid = false;
            cx.notify();
        }
    }

    fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(rename) = &self.rename else {
            return;
        };
        if rename.saving {
            return;
        }

        let id = rename.id;
        let original = rename.original.clone();
        let input = rename.input.clone();
        let title = input.read(cx).value().trim().to_owned();
        if title.is_empty() {
            if let Some(rename) = &mut self.rename {
                rename.invalid = true;
            }
            input.read(cx).focus_handle(cx).focus(window, cx);
            cx.notify();
            return;
        }
        if title == original {
            self.cancel_rename(cx);
            return;
        }

        if let Some(rename) = &mut self.rename {
            rename.saving = true;
            rename.invalid = false;
        }
        input.update(cx, |input, cx| input.set_disabled(true, cx));
        cx.emit(SidebarEvent::RenameConversation(id, title));
        cx.notify();
    }

    fn cancel_rename(&mut self, cx: &mut Context<'_, Self>) {
        self.rename = None;
        self.rename_subscription = None;
        cx.notify();
    }

    pub(crate) fn rename_succeeded(&mut self, id: ConversationId, cx: &mut Context<'_, Self>) {
        if self.rename.as_ref().is_some_and(|rename| rename.id == id) {
            self.cancel_rename(cx);
        }
    }

    pub(crate) fn rename_failed(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(rename) = self.rename.as_mut().filter(|rename| rename.id == id) else {
            return;
        };
        rename.saving = false;
        rename.invalid = true;
        let input = rename.input.clone();
        input.update(cx, |input, cx| input.set_disabled(false, cx));
        input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(crate) fn delete_succeeded(&mut self, id: ConversationId, cx: &mut Context<'_, Self>) {
        self.conversations
            .retain(|conversation| conversation.id != id);
        self.archived.retain(|conversation| conversation.id != id);
        self.naming.remove(&id);
        if self.rename.as_ref().is_some_and(|rename| rename.id == id) {
            self.cancel_rename(cx);
        }
        cx.notify();
    }

    pub(crate) fn set_history_actions_enabled(
        &mut self,
        enabled: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let state = if enabled {
            HistoryActionState::Enabled
        } else {
            HistoryActionState::Disabled
        };
        if self.history_actions != state {
            self.history_actions = state;
            cx.notify();
        }
    }

    pub(crate) fn set_account(&mut self, account: AccountState, cx: &mut Context<'_, Self>) {
        self.account = account;
        self.naming.clear();
        cx.notify();
    }

    fn set_pinned(&self, id: ConversationId, pinned: bool, cx: &mut Context<'_, Self>) {
        if !self.history_actions.is_enabled() {
            return;
        }
        if self
            .conversations
            .iter()
            .chain(&self.archived)
            .any(|conversation| conversation.id == id)
        {
            cx.emit(SidebarEvent::SetPinned(id, pinned));
        }
    }

    pub(crate) fn set_history(
        &mut self,
        summaries: Vec<magenta_core::ConversationSummary>,
        cx: &mut Context<'_, Self>,
    ) {
        Self::replace_summaries(&mut self.conversations, summaries);
        self.history_status = None;
        self.history_failed = false;
        cx.notify();
    }

    fn replace_summaries(
        current: &mut Vec<ConversationSummary>,
        summaries: Vec<magenta_core::ConversationSummary>,
    ) {
        let activities = current
            .iter()
            .map(|conversation| (conversation.id, conversation.activity))
            .collect::<std::collections::HashMap<_, _>>();
        *current = summaries
            .into_iter()
            .map(Into::into)
            .map(|mut conversation: ConversationSummary| {
                conversation.activity = activities.get(&conversation.id).copied().flatten();
                conversation
            })
            .collect();
    }

    pub(crate) fn set_run_indicator(
        &mut self,
        id: ConversationId,
        activity: Option<ConversationActivity>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(conversation) = self
            .conversations
            .iter_mut()
            .chain(&mut self.archived)
            .find(|item| item.id == id)
            && conversation.activity != activity
        {
            conversation.activity = activity;
            cx.notify();
        }
    }

    pub(crate) fn set_history_loading(&mut self, failed: bool, cx: &mut Context<'_, Self>) {
        self.history_failed = failed;
        self.history_status = Some(if failed {
            "History could not be loaded."
        } else {
            "Loading conversations…"
        });
        cx.notify();
    }

    pub(crate) fn set_active(&mut self, id: Option<ConversationId>, cx: &mut Context<'_, Self>) {
        self.active_conversation = id;
        cx.notify();
    }

    fn toggle_pinned_expanded(&mut self, cx: &mut Context<'_, Self>) {
        self.pinned_disclosure.toggle();
        cx.notify();
    }

    fn toggle_project_expanded(&mut self, root: PathBuf, cx: &mut Context<'_, Self>) {
        if !self.expanded_projects.remove(&root) {
            self.expanded_projects.insert(root);
        }
        cx.notify();
    }

    fn show_more(&mut self, cx: &mut Context<'_, Self>) {
        self.recency_limit = self.recency_limit.saturating_add(RECENCY_PAGE_SIZE);
        cx.notify();
    }
}

impl EventEmitter<SidebarEvent> for SidebarView {}

#[derive(Clone)]
struct SidebarContent {
    view: Entity<SidebarView>,
    collapsed: bool,
}

impl Collapsible for SidebarContent {
    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    fn is_collapsed(&self) -> bool {
        self.collapsed
    }
}

impl SidebarItem for SidebarContent {
    fn render(
        self,
        id: impl Into<gpui_kit::ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        v_flex()
            .id(id.into())
            .key_context("ConversationRename")
            .on_action(window.listener_for(
                &self.view,
                |sidebar, _: &CancelConversationRename, _, cx| sidebar.cancel_rename(cx),
            ))
            .w_full()
            .child(self.view.read(cx).render_content(self.view.clone(), cx))
    }
}

impl Render for SidebarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity();
        crate::components::motion::Reveal {
            id: "sidebar-open".into(),
            duration: crate::components::motion::SIDEBAR,
            content: Sidebar::new("magenta-sidebar")
                .w(EXPANDED_WIDTH)
                .border_r_1()
                .border_color(cx.theme().sidebar_border)
                .collapsible(SidebarCollapsible::None)
                .header(self.brand_header(&view, cx))
                .child(SidebarContent {
                    view: view.clone(),
                    collapsed: false,
                })
                .footer(self.render_footer(&view, cx)),
        }
    }
}

/// Disclose the shortest unambiguous path, even when a sibling is idle.
pub fn project_suffix<'p, 'q>(
    root: &'p Path,
    peers: &(impl Iterator<Item = &'q Path> + Clone),
) -> &'p Path {
    root.ancestors()
        .skip(1)
        .filter_map(|parent| root.strip_prefix(parent).ok())
        .find(|suffix| {
            !peers
                .clone()
                .any(|other| other != root && other.ends_with(suffix))
        })
        .unwrap_or(root)
}
