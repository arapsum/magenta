mod compare;
mod panel;
mod preview;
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
    pub(super) docked: bool,
    return_focus: Option<FocusHandle>,
    target: (u64, Option<ConversationId>),
    _subscription: Subscription,
}

impl Notes {
    pub(super) fn blocks_close(&self, cx: &App) -> bool {
        let panel = self.view.read(cx);
        panel.task.is_some() || matches!(&panel.screen, Screen::Edit(editor) if editor.dirty(cx))
    }
}

impl MainView {
    pub(super) const fn hide_notes(&mut self) {
        if let Some(notes) = &mut self.notes {
            notes.docked = false;
        }
    }

    pub(super) fn open_notes(
        &mut self,
        source: Option<NoteSource>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) || !self.leave_configuration(cx) {
            return;
        }
        if let Some(source) = &source
            && (self.tab.id != Some(source.conversation_id) || !self.can_edit_history())
        {
            return;
        }
        self.park_task(cx);
        self.dock.expanded = false;
        if let Some(notes) = &mut self.notes
            && (source.is_none() || notes.blocks_close(cx))
        {
            if !notes.docked {
                if !notes.blocks_close(cx) {
                    notes.target = (self.tab.key(), self.tab.id);
                }
                notes.return_focus = window.focused(cx);
            }
            notes.docked = true;
            notes.view.update(cx, |panel, cx| {
                if source.is_some() {
                    panel.error = Some("Finish the current note before creating another.".into());
                }
                match &panel.screen {
                    Screen::Edit(e) if e.preview.is_none() => {
                        e.body.focus_handle(cx).focus(window, cx);
                    }
                    Screen::Browse => panel.search.focus_handle(cx).focus(window, cx),
                    _ => panel.focus.focus(window, cx),
                }
                cx.notify();
            });
            cx.notify();
            return;
        }
        let return_focus = window.focused(cx);
        self.close_thread_find(false, window, cx);
        let store = self.note_store.clone();
        let history = self.history.clone();
        let quote_available = self.can_quote_in_draft(cx);
        let view =
            cx.new(|cx| NotesPanel::new(store, history, source, quote_available, window, cx));
        let subscription = cx.subscribe_in(&view, window, |main, _, event, window, cx| {
            main.finish_notes(event, window, cx);
        });
        self.notes = Some(Notes {
            docked: true,
            view,
            return_focus,
            target: (self.tab.key(), self.tab.id),
            _subscription: subscription,
        });
        self.update_composer_availability(cx);
        cx.notify();
    }

    fn finish_notes(
        &mut self,
        event: &NotesEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(notes) = self.notes.take() else {
            return;
        };
        let same_tab = notes.target == (self.tab.key(), self.tab.id);
        match event {
            NotesEvent::Close if !same_tab => self.focus_conversation_input(window, cx),
            NotesEvent::Close => notes
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx),
            NotesEvent::OpenSource(source) => self.start_navigation(
                Navigation::Turn(
                    source.conversation_id,
                    source.message_sequence,
                    source.message_id,
                ),
                window,
                cx,
            ),
            NotesEvent::OpenDraft(markdown) => {
                self.start_navigation(Navigation::ReusePrompt(markdown.clone()), window, cx);
            }
            NotesEvent::QuoteInDraft(markdown) => {
                // Recheck the destination because the user can navigate while editing.
                if same_tab && self.can_quote_in_draft(cx) && self.can_open_dialog(cx) {
                    self.tab.composer.update(cx, |composer, cx| {
                        composer.append_quote(markdown, window, cx);
                    });
                } else {
                    notes.view.update(cx, |panel, cx| {
                        panel.clear_feedback();
                        panel.quote_available = false;
                        panel.error = Some(if same_tab {
                            "This draft is unavailable. Reopen Working notes to try again.".into()
                        } else {
                            "The active tab changed. Reopen Working notes in the tab where you want to quote.".into()
                        });
                        cx.notify();
                    });
                    self.notes = Some(notes);
                }
            }
        }
        self.update_composer_availability(cx);
        cx.notify();
    }
}

enum NotesEvent {
    Close,
    OpenSource(NoteSource),
    OpenDraft(String),
    QuoteInDraft(String),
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
    quote_available: bool,
    task: Option<Task<()>>,
    error: Option<String>,
    status: Option<&'static str>,
}

enum Screen {
    Loading,
    Failed,
    Browse,
    Edit(Box<Editor>),
    Compare(compare::Comparison),
}

struct Editor {
    note: Option<usize>,
    base: NoteRevision,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    scroll: ScrollHandle,
    preview_focus: FocusHandle,
    preview: Option<preview::NotePreview>,
    show_blocks: bool,
    _subscriptions: [Subscription; 2],
}

impl Editor {
    fn value(&self, cx: &App) -> NoteRevision {
        NoteRevision {
            title: self.title.read(cx).value().trim().to_owned(),
            markdown: self.body.read(cx).text().to_string(),
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        self.note.is_none()
            || self.title.read(cx).value().trim() != self.base.title
            || *self.body.read(cx).text() != self.base.markdown.as_str()
    }
}
