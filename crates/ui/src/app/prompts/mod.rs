//! The library is local to the window, independent of provider and project state.
mod editor;
mod panels;
mod portable;
mod render;
mod state;
mod tasks;

use super::*;
use gpui_kit::{
    App, EventEmitter, ScrollHandle,
    component::input::{Textarea, TextareaState},
};
use magenta_application::{PromptExpansionError, PromptPattern, search_prompts, validate_prompt};
use magenta_core::{PromptStore, PromptStoreError, PromptTemplate};

#[derive(Clone, Copy, Debug, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum PromptAction {
    Open,
    Back,
    Confirm,
    Previous,
    Next,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let (open, confirm) = ("cmd-shift-p", "cmd-enter");
    #[cfg(not(target_os = "macos"))]
    let (open, confirm) = ("ctrl-shift-p", "ctrl-enter");
    // Bind at the focused control too. Textarea's normal Ctrl+Enter
    // otherwise consumes the shortcut and inserts a newline.
    let dialog = Some("PromptLibrary || (PromptLibrary > Input) || (PromptSearch > Input)");
    let search = Some("PromptSearch > Input");
    cx.bind_keys([
        KeyBinding::new(open, PromptAction::Open, None),
        KeyBinding::new("escape", PromptAction::Back, dialog),
        KeyBinding::new(confirm, PromptAction::Confirm, dialog),
        KeyBinding::new("up", PromptAction::Previous, search),
        KeyBinding::new("down", PromptAction::Next, search),
    ]);
}

pub(super) struct OpenLibrary {
    pub(super) view: Entity<PromptLibrary>,
    return_focus: Option<FocusHandle>,
    target: (u64, Option<ConversationId>),
    _subscription: Subscription,
}

impl OpenLibrary {
    fn matches_draft(&self, tab: &ConversationTab, cx: &App) -> bool {
        let source = &self.view.read(cx).source;
        let composer = tab.composer.read(cx);
        self.target == (tab.key(), tab.id)
            && source.selection == composer.prompt_selection(cx)
            && source.draft == composer.prompt_text(cx)
    }

    pub(super) fn update_availability(&self, tab: &ConversationTab, can_write: bool, cx: &mut App) {
        let can_insert = can_write && self.matches_draft(tab, cx);
        if self.view.read(cx).source.can_insert != can_insert {
            self.view.update(cx, |library, cx| {
                library.source.can_insert = can_insert;
                cx.notify();
            });
        }
    }

    pub(super) fn saving(&self, cx: &App) -> bool {
        let library = self.view.read(cx);
        library.task.is_some() && !matches!(library.screen, Screen::Loading)
    }
}

enum LibraryEvent {
    Dismiss,
    Insert(String),
    NewTab(String),
    RunTask(tasks::ConfirmedTask),
}

impl EventEmitter<LibraryEvent> for PromptLibrary {}

impl MainView {
    pub(super) fn release_embedded_library(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if let Some(l) = &self.library {
            let view = l.view.read(cx);
            if !view.embedded {
                return false;
            }
            if !matches!(
                view.screen,
                Screen::Browse | Screen::Failed | Screen::Loading
            ) || l.saving(cx)
            {
                l.view.update(cx, |v, cx| {
                    v.error = Some(
                        "Finish or go back from this prompt before leaving Configuration.".into(),
                    );
                    cx.notify();
                });
                return false;
            }
            self.library = None;
        }
        true
    }

    pub(super) fn open_prompt_library(
        &mut self,
        from_message: Option<String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) {
            return;
        }
        self.select_prompt_page();
        let return_focus = window.focused(cx);
        let composer = self.tab.composer.read(cx);
        let initial = Source {
            draft: composer.prompt_text(cx),
            selection: composer.prompt_selection(cx),
            can_insert: self.can_write(cx),
            task: self.task_destination(cx),
            from_message,
        };
        let store = self.prompt_store.clone();
        let view = cx.new(|cx| PromptLibrary::new(store, initial, window, cx));
        if self.configuration.is_some() {
            view.update(cx, |v, _| v.embedded = true);
        }
        let subscription = cx.subscribe_in(&view, window, |main, _, event, window, cx| {
            main.finish_library(event, window, cx);
        });
        self.library = Some(OpenLibrary {
            view,
            return_focus,
            target: (self.tab.key(), self.tab.id),
            _subscription: subscription,
        });
        cx.notify();
    }

    fn finish_library(
        &mut self,
        event: &LibraryEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = self.library.as_ref() else {
            return;
        };
        // A history load or a background turn can finish while the library
        // is open. Never insert a preview into a different or replaced draft.
        if matches!(event, LibraryEvent::Insert(_))
            && (!self.can_write(cx) || !dialog.matches_draft(&self.tab, cx))
        {
            dialog.view.update(cx, |library, cx| {
                library.source.can_insert = false;
                library.error =
                    Some("The original draft changed. Open the prompt in a new tab.".into());
                cx.notify();
            });
            return;
        }
        if dialog.view.read(cx).embedded && matches!(event, LibraryEvent::Dismiss) {
            self.library = None;
            self.configuration_back(window, cx);
            return;
        }
        match event {
            LibraryEvent::Dismiss if dialog.target != (self.tab.key(), self.tab.id) => {
                self.library = None;
                self.tab
                    .composer
                    .update(cx, |composer, cx| composer.focus(window, cx));
            }
            LibraryEvent::Dismiss => {
                dialog
                    .return_focus
                    .as_ref()
                    .unwrap_or(&self.focus_handle)
                    .focus(window, cx);
                self.library = None;
            }
            LibraryEvent::Insert(text) => {
                self.library = None;
                self.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt(text, window, cx);
                });
            }
            LibraryEvent::RunTask(task) => self.run_library_task(task, window, cx),
            LibraryEvent::NewTab(text) => {
                self.library = None;
                self.start_navigation(history::Navigation::ReusePrompt(text.clone()), window, cx);
            }
        }
        if self.library.is_none() {
            self.configuration = None;
        }
        cx.notify();
    }
}

struct Source {
    draft: String,
    selection: std::ops::Range<usize>,
    can_insert: bool,
    task: Option<tasks::Destination>,
    from_message: Option<String>,
}

pub(super) struct PromptLibrary {
    embedded: bool,
    store: Arc<dyn PromptStore>,
    source: Source,
    focus: FocusHandle,
    search: Entity<InputState>,
    _search_subscription: Subscription,
    scroll: ScrollHandle,
    prompts: Arc<Vec<PromptTemplate>>,
    field_counts: Vec<usize>,
    results: Vec<usize>,
    selected: usize,
    screen: Screen,
    task: Option<Task<()>>,
    error: Option<String>,
    notice: Option<String>,
}

enum Screen {
    Loading,
    Failed,
    Browse,
    Edit(Editor),
    Preview(Preview),
    ReviewTask(Preview, tasks::Scope),
    ReviewImport(portable::ImportReview),
    Delete(Preview),
}

struct Editor {
    previous_preview: Option<Preview>,
    replacing: Option<usize>,
    name: Entity<InputState>,
    body: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

struct Preview {
    index: usize,
    pattern: PromptPattern,
    fields: Vec<Entity<TextareaState>>,
    _subscriptions: Vec<Subscription>,
}
