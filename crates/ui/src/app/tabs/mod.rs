mod actions;
mod face;
mod questions;
mod render;
mod sessions;
mod split;

use super::history::Navigation;
use super::*;
use crate::components::prompt_input::Draft;
use magenta_core::Conversation;

pub(super) use actions::{TabAction, bind_keys};

/// View state for one conversation, including a draft before its first send.
/// Streams and persistence belong to the window and can outlive this view.
pub(super) struct ConversationTab {
    pub(super) id: Option<ConversationId>,
    pub(super) pinned: bool,
    pub(super) composer: Entity<PromptComposer>,
    pub(super) pending_send_notice: Option<crate::ErrorPresentation>,
    pub(super) conversation: Entity<ConversationView>,
    pub(super) workbench: Option<Entity<AgentWorkbench>>,
    pub(super) workbench_open: bool,
    pub(super) origin: Option<magenta_core::BranchOrigin>,
}

impl ConversationTab {
    // A composer lives as long as its tab, even across the first send when
    // an untitled draft receives its persisted conversation ID.
    pub(super) fn key(&self) -> u64 {
        self.composer.entity_id().as_u64()
    }

    // Refocusing an unused composer is safe even when its model or effort
    // was set explicitly. Replacing it with a loaded chat is more restrictive.
    fn is_blank_chat(&self, cx: &gpui_kit::App) -> bool {
        let composer = self.composer.read(cx);
        self.id.is_none()
            && !self.workbench_open
            && composer.workspace_root().is_none()
            && !composer.has_draft(cx)
    }

    fn is_empty(&self, cx: &gpui_kit::App) -> bool {
        self.id.is_none() && !self.workbench_open && self.composer.read(cx).is_pristine(cx)
    }
}

struct ClosedTab {
    id: Option<ConversationId>,
    draft: Draft,
}

pub(super) struct Tabs {
    // The active view lives on MainView. The other views stay in visual
    // order, with a gap at 'index' for the active one.
    inactive: Vec<ConversationTab>,
    index: usize,
    closed: Vec<ClosedTab>,
    split: Option<split::Split>,
    sessions: Option<sessions::SessionBoard>,
    last_attention: Option<sessions::SessionTarget>,
    previous: Option<u64>,
    commands: Arc<dyn CommandCatalog>,
    pub(super) repository: Option<Arc<dyn RepositoryAccess>>,
    instruction_store: Option<Arc<dyn magenta_core::ProjectInstructionStore>>,
}

impl Tabs {
    pub(super) fn new(
        commands: Arc<dyn CommandCatalog>,
        repository: Option<Arc<dyn RepositoryAccess>>,
        instruction_store: Option<Arc<dyn magenta_core::ProjectInstructionStore>>,
    ) -> Self {
        Self {
            inactive: Vec::new(),
            index: 0,
            closed: Vec::new(),
            split: None,
            sessions: None,
            last_attention: None,
            previous: None,
            commands,
            repository,
            instruction_store,
        }
    }

    pub(super) fn create(
        &self,
        projects: Option<ProjectCatalog>,
        agent: Option<&RunWorkspaceAgent>,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) -> ConversationTab {
        let composer = cx.new(|cx| PromptComposer::new(window, cx));
        let conversation = cx.new(|cx| ConversationView::new(composer.clone(), window, cx));
        let workbench = projects
            .zip(self.repository.clone())
            .map(|(catalog, repository)| {
                cx.new(|cx| AgentWorkbench::new(catalog, repository, window, cx).docked())
            });
        configure_agent_composer(&composer, agent, cx);
        composer.update(cx, |composer, cx| {
            composer.set_storage_ready(false, cx);
            composer.set_command_catalog(self.commands.clone(), cx);
            composer.set_instruction_store(self.instruction_store.clone());
        });
        ConversationTab {
            id: None,
            pinned: false,
            pending_send_notice: None,
            composer,
            conversation,
            workbench,
            workbench_open: false,
            origin: None,
        }
    }

    fn take_draft(&mut self, id: Option<ConversationId>) -> Option<Draft> {
        let pos = self.closed.iter().rposition(|tab| tab.id == id)?;
        Some(self.closed.remove(pos).draft)
    }
}

impl MainView {
    pub(super) fn idle_tab(&self, tab: &ConversationTab, cx: &gpui_kit::App) -> bool {
        if tab.pinned
            || tab.key() == self.tab.key()
            || self.other_pane_key() == Some(tab.key())
            || tab.workbench_open
        {
            return false;
        }
        let Some(id) = tab.id else {
            return tab.is_empty(cx);
        };
        let composer = tab.composer.read(cx);
        composer.workspace_root().is_none()
            && !composer.saving_instructions()
            && !composer.has_draft(cx)
            && composer.prompt_text(cx).is_empty()
            && !self.response_runs.blocks_deletion(id)
            && !self.response_runs.has_unfinalized_for(Some(id))
            && !self.response_runs.is_unread(id)
    }

    pub(super) fn open_tabs(&self) -> impl Iterator<Item = &ConversationTab> {
        let (left, right) = self.tabs.inactive.split_at(self.tabs.index);
        left.iter().chain(std::iter::once(&self.tab)).chain(right)
    }

    fn pinned_tab_count(&self) -> usize {
        self.open_tabs().take_while(|tab| tab.pinned).count()
    }

    fn toggle_active_tab_pin(&mut self, cx: &mut Context<'_, Self>) {
        let pinned_count = self.pinned_tab_count();
        self.tab.pinned = !self.tab.pinned;
        // Moving the active tab moves the gap in the inactive tab list. Both
        // the tab's view state and the relative order of its peers stay intact.
        self.tabs.index = if self.tab.pinned {
            pinned_count
        } else {
            pinned_count - 1
        };
        cx.notify();
    }

    fn tab_move_destination(&self, step: isize) -> Option<usize> {
        let pinned_count = self.pinned_tab_count();
        let group = if self.tab.pinned {
            0..pinned_count
        } else {
            pinned_count..self.tabs.inactive.len() + 1
        };
        self.tabs
            .index
            .checked_add_signed(step)
            .filter(|index| group.contains(index))
    }

    fn move_active_tab(&mut self, step: isize, cx: &mut Context<'_, Self>) {
        if let Some(destination) = self.tab_move_destination(step) {
            self.tabs.index = destination;
            cx.notify();
        }
    }

    pub(super) fn tab_for_conversation(&self, id: ConversationId) -> Option<&ConversationTab> {
        self.open_tabs().find(|tab| tab.id == Some(id))
    }

    pub(super) fn tab_for_conversation_mut(
        &mut self,
        id: ConversationId,
    ) -> Option<&mut ConversationTab> {
        std::iter::once(&mut self.tab)
            .chain(&mut self.tabs.inactive)
            .find(|tab| tab.id == Some(id))
    }

    fn leave_tab(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.park_task(cx);
        self.close_thread_find(false, window, cx);
        self.tab
            .composer
            .update(cx, |composer, cx| composer.suspend(window, cx));
        self.tabs.previous = Some(self.tab.key());
        self.tab.conversation.update(cx, |conversation, cx| {
            conversation.close_attachment_preview(window, cx);
            conversation.set_reading_pane(true, cx);
        });
        if let Some(workbench) = &self.tab.workbench {
            workbench.update(cx, |workbench, _| workbench.suspend());
        }
    }

    fn resume_tab(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.tab.conversation.update(cx, |view, cx| {
            view.set_reading_pane(false, cx);
            view.model_menu = crate::components::conversation::ModelMenu::Closed;
            cx.notify();
        });
        if let Some(id) = self.tab.id {
            self.acknowledge_reply(id, cx);
        }
        self.tab_subscriptions = Self::subscribe_to_tab(&self.tab, window, cx);
        let root = self.tab.composer.update(cx, |composer, cx| {
            composer.reset_model_menu();
            if self.model_catalog_state.is_loaded() {
                composer.set_models(self.models.clone(), cx);
            } else {
                composer.clear_models(cx);
            }
            composer.set_generation_settings(crate::settings::generation(cx), cx);
            composer.refresh_instructions(cx);
            composer.set_generating(self.response_runs.has_active_for(self.tab.id), cx);
            composer.workspace_root()
        });
        if !self.has_dialog() && !self.finder_open.is_open() {
            self.focus_conversation_input(window, cx);
        }
        let project = root
            .as_ref()
            .map(|path| self.project_for_history(path.clone(), cx));
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_active(self.tab.id, cx);
            sidebar.set_active_project(root, cx);
        });
        if let Some(workbench) = &self.tab.workbench {
            workbench.update(cx, |workbench, cx| {
                workbench.set_project(project, window, cx);
                if self.tab.workbench_open {
                    workbench.prepare_to_show(window, cx);
                }
                workbench.resume_project_status(cx);
            });
            self.sync_project_git(workbench, cx);
        }
        self.sync_project_name(cx);
        self.sync_settings_setup(cx);
        self.refresh_composer_blocking_error(cx);
        self.update_composer_availability(cx);
        cx.defer_in(window, Self::sync_prompt_feedback);
        cx.notify();
    }

    fn append_tab(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.leave_tab(window, cx);
        let next = self
            .tabs
            .create(self.projects.clone(), self.agent.as_ref(), window, cx);
        self.tabs
            .inactive
            .insert(self.tabs.index, std::mem::replace(&mut self.tab, next));
        self.tabs.index = self.tabs.inactive.len();
    }

    pub(super) fn select_tab(&mut self, key: u64, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(pos) = self.tabs.inactive.iter().position(|tab| tab.key() == key) {
            if let Some(split) = &mut self.tabs.split {
                split.activate(key, self.tab.key());
            }
            self.leave_tab(window, cx);
            let next = self.tabs.inactive.remove(pos);
            let index = pos + usize::from(pos >= self.tabs.index);
            self.tabs.inactive.insert(
                self.tabs.index - usize::from(pos < self.tabs.index),
                std::mem::replace(&mut self.tab, next),
            );
            self.tabs.index = index;
            self.resume_tab(window, cx);
        } else {
            self.update_composer_availability(cx);
            cx.notify();
        }
    }

    /// Keep project drafts independent. A blank draft for this same folder can
    /// be focused again, but never replace a prompt, command or attachment.
    pub(super) fn new_project_tab(
        &mut self,
        project: magenta_core::Project,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let unused = |tab: &ConversationTab| {
            let composer = tab.composer.read(cx);
            tab.id.is_none()
                && !composer.has_draft(cx)
                && composer.prompt_text(cx).is_empty()
                && composer.workspace_root().as_ref() == Some(&project.root)
        };
        if !unused(&self.tab) {
            if let Some(key) = self
                .tabs
                .inactive
                .iter()
                .find(|tab| unused(tab))
                .map(ConversationTab::key)
            {
                self.select_tab(key, window, cx);
            } else {
                if !self.tab.is_empty(cx) || self.tab.pinned {
                    self.new_tab(false, window, cx);
                }
                self.set_project(Some(project), window, cx);
            }
        }
        self.reveal_chat(window, cx);
        self.update_composer_availability(cx);
        self.focus_conversation_input(window, cx);
        cx.notify();
    }

    pub(super) fn open_new_chat(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.tab.is_blank_chat(cx) {
            self.update_composer_availability(cx);
            self.focus_conversation_input(window, cx);
            cx.notify();
        } else if let Some(key) = self
            .tabs
            .inactive
            .iter()
            .find(|tab| tab.is_blank_chat(cx))
            .map(ConversationTab::key)
        {
            self.select_tab(key, window, cx);
        } else {
            self.new_tab(false, window, cx);
        }
    }

    pub(super) fn new_tab(
        &mut self,
        restore: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !restore || !self.tab.is_empty(cx) {
            self.append_tab(window, cx);
        }
        if restore && let Some(draft) = self.tabs.take_draft(None) {
            self.tab
                .composer
                .update(cx, |composer, cx| composer.restore_draft(draft, window, cx));
        }
        self.resume_tab(window, cx);
    }

    pub(super) fn open_prompt_in_new_tab(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.append_tab(window, cx);
        self.tab.composer.update(cx, |composer, cx| {
            composer.restore_draft(Draft::from_prompt(prompt), window, cx);
        });
        self.resume_tab(window, cx);
    }

    pub(super) fn activate_loaded(
        &mut self,
        conversation: &Conversation,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let id = conversation.id;
        if let Some(key) = self.tab_for_conversation(id).map(ConversationTab::key) {
            self.select_tab(key, window, cx);
            self.tab
                .composer
                .update(cx, PromptComposer::clear_model_retry);
            return;
        }
        if !self.tab.is_empty(cx) {
            self.append_tab(window, cx);
        }
        self.tab.pending_send_notice = None;
        self.tab.id = Some(id);
        self.load_branch_origin(id, cx);
        let draft = self.tabs.take_draft(Some(id));
        self.tab.composer.update(cx, |composer, cx| {
            if let Some(draft) = draft {
                composer.restore_draft(draft, window, cx);
            } else {
                composer.set_workspace(conversation.workspace_root.clone(), cx);
                composer.set_configuration(&conversation.generation, cx);
            }
        });
        self.resume_tab(window, cx);
    }

    pub(super) fn close_tab(
        &mut self,
        key: u64,
        remember: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if remember
            && self
                .open_tabs()
                .any(|tab| tab.key() == key && tab.composer.read(cx).saving_instructions())
        {
            return;
        }
        self.detach_split_for_close(key, window, cx);
        let active = self.tab.key() == key;
        let closed = if active {
            self.leave_tab(window, cx);
            let next = if self.tabs.inactive.is_empty() {
                self.tabs
                    .create(self.projects.clone(), self.agent.as_ref(), window, cx)
            } else {
                self.tabs.index = self.tabs.index.min(self.tabs.inactive.len() - 1);
                self.tabs.inactive.remove(self.tabs.index)
            };
            std::mem::replace(&mut self.tab, next)
        } else if let Some(pos) = self.tabs.inactive.iter().position(|tab| tab.key() == key) {
            self.tabs.index -= usize::from(pos < self.tabs.index);
            self.tabs.inactive.remove(pos)
        } else {
            return;
        };
        if remember && !closed.is_empty(cx) {
            self.tabs.closed.push(ClosedTab {
                id: closed.id,
                draft: closed.composer.read(cx).snapshot_draft(cx),
            });
        }
        if active {
            self.resume_tab(window, cx);
        } else {
            self.update_composer_availability(cx);
            cx.notify();
        }
    }

    pub(super) fn forget_conversation(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.acknowledge_reply(id, cx);
        self.title_tasks.remove(&id);
        self.tabs.take_draft(Some(id));
        if matches!(&self.deferred_navigation, Some(Navigation::Conversation(target) | Navigation::Latest(target)) if *target == id)
            || matches!(&self.deferred_navigation, Some(Navigation::SearchResult(result)) if result.conversation_id == id)
        {
            self.deferred_navigation = None;
        }
        if let Some(key) = self.tab_for_conversation(id).map(ConversationTab::key) {
            self.close_tab(key, false, window, cx);
        }
    }
}
