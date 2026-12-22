mod panel;
mod render;
mod search;

use super::history::Navigation;
use super::*;
use gpui_kit::{
    App, EventEmitter, ScrollHandle,
    component::input::{Textarea, TextareaState},
};
use magenta_application::{NoteDraft, note_source, save_note_as, verify_note_source};
use magenta_core::{NoteRevision, NoteSource, NoteStore, WorkingNote};

#[derive(Clone, Copy, Debug, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum NotesAction {
    Open,
    Back,
    Save,
    Previous,
    Next,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let (open, save) = if cfg!(target_os = "macos") {
        ("cmd-shift-n", "cmd-enter")
    } else {
        ("ctrl-shift-n", "ctrl-enter")
    };
    let dialog = Some("WorkingNotes || (WorkingNotes > Input) || (NoteSearch > Input)");
    let search = Some("NoteSearch > Input");
    cx.bind_keys([
        KeyBinding::new(open, NotesAction::Open, None),
        KeyBinding::new("escape", NotesAction::Back, dialog),
        KeyBinding::new(save, NotesAction::Save, dialog),
        KeyBinding::new("up", NotesAction::Previous, search),
        KeyBinding::new("down", NotesAction::Next, search),
    ]);
}

pub(super) struct Notes {
    pub(super) view: Entity<NotesPanel>,
    return_focus: Option<FocusHandle>,
    _subscription: Subscription,
}

impl Notes {
    pub(super) fn blocks_close(&self, cx: &App) -> bool {
        let panel = self.view.read(cx);
        panel.task.is_some() || matches!(&panel.screen, Screen::Edit(editor) if editor.dirty(cx))
    }
}

impl MainView {
    pub(super) const fn has_review_or_notes(&self) -> bool {
        self.review_inbox.is_some() || self.notes.is_some()
    }

    pub(super) fn open_notes(
        &mut self,
        source: Option<NoteSource>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.has_review_or_notes()
            || self.export.is_some()
            || self.library.is_some()
            || self.comparison.is_some()
            || self.pending_deletion.is_some()
            || self.finder_open.is_open()
            || self.close_requested.is_requested()
            || self.tab.conversation.read(cx).attachment_preview_is_open()
        {
            return;
        }
        if let Some(source) = &source
            && (self.tab.id != Some(source.conversation_id) || !self.can_edit_history())
        {
            return;
        }
        let return_focus = window.focused(cx);
        self.close_thread_find(false, window, cx);
        let store = self.note_store.clone();
        let history = self.history.clone();
        let view = cx.new(|cx| NotesPanel::new(store, history, source, window, cx));
        let subscription = cx.subscribe_in(&view, window, |main, _, event, window, cx| {
            let Some(notes) = main.notes.take() else {
                return;
            };
            match event {
                NotesEvent::Close => {
                    notes
                        .return_focus
                        .as_ref()
                        .unwrap_or(&main.focus_handle)
                        .focus(window, cx);
                }
                NotesEvent::OpenSource(source) => main.start_navigation(
                    Navigation::Turn(
                        source.conversation_id,
                        source.message_sequence,
                        source.message_id,
                    ),
                    window,
                    cx,
                ),
                NotesEvent::OpenDraft(markdown) => {
                    main.start_navigation(Navigation::ReusePrompt(markdown.clone()), window, cx);
                }
            }
            main.update_composer_availability(cx);
            cx.notify();
        });
        self.notes = Some(Notes {
            view,
            return_focus,
            _subscription: subscription,
        });
        self.update_composer_availability(cx);
        cx.notify();
    }
}

enum NotesEvent {
    Close,
    OpenSource(NoteSource),
    OpenDraft(String),
}

impl EventEmitter<NotesEvent> for NotesPanel {}

pub(super) struct NotesPanel {
    store: Arc<dyn NoteStore>,
    history: ConversationHistory,
    focus: FocusHandle,
    requested_source: Option<NoteSource>,
    promotion: Option<NoteDraft>,
    notes: Vec<WorkingNote>,
    search: Entity<InputState>,
    _search_subscription: Subscription,
    results: Vec<usize>,
    selected: usize,
    scroll: ScrollHandle,
    screen: Screen,
    task: Option<Task<()>>,
    error: Option<String>,
    status: Option<&'static str>,
}

enum Screen {
    Loading,
    Failed,
    Browse,
    Edit(Editor),
    Compare { note: usize, earlier: usize },
}

struct Editor {
    note: Option<usize>,
    base: NoteRevision,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    show_blocks: bool,
    _subscriptions: [Subscription; 2],
}

impl Editor {
    fn value(&self, cx: &App) -> NoteRevision {
        NoteRevision {
            title: self.title.read(cx).value().trim().to_owned(),
            markdown: self.body.read(cx).value().to_string(),
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        self.note.is_none() || self.value(cx) != self.base
    }
}
