use super::*;

impl NotesPanel {
    pub(super) fn new(
        store: Arc<dyn NoteStore>,
        history: ConversationHistory,
        requested_source: Option<NoteSource>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search titles and Markdown"));
        let search_subscription = cx.subscribe_in(
            &search,
            window,
            |panel, _, event: &InputEvent, window, cx| {
                if !matches!(panel.screen, Screen::Browse) {
                    return;
                }
                match event {
                    InputEvent::Change => panel.filter(cx),
                    InputEvent::PressEnter { .. } => {
                        if let Some(index) = panel.selected_note() {
                            panel.open_note(index, window, cx);
                        }
                    }
                    _ => {}
                }
            },
        );
        let mut panel = Self {
            store,
            history,
            focus: cx.focus_handle(),
            requested_source,
            promotion: None,
            notes: Vec::new(),
            search,
            _search_subscription: search_subscription,
            results: Vec::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            screen: Screen::Loading,
            task: None,
            error: None,
            status: None,
        };
        panel.focus.focus(window, cx);
        panel.load(window, cx);
        panel
    }

    pub(super) fn load(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        self.screen = Screen::Loading;
        self.clear_feedback();
        let store = self.store.clone();
        let history = self.history.clone();
        let source = self.requested_source.clone();
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = window
                .background_executor()
                .spawn(async move { store.load() })
                .await;
            let draft = match (&result, source.as_ref()) {
                (Ok(_), Some(source)) => Some(note_source(&history, source).await),
                _ => None,
            };
            _ = panel.update_in(window, |panel, window, cx| {
                panel.task = None;
                match result {
                    Ok(notes) => {
                        panel.notes = notes;
                        match draft {
                            Some(Ok(draft)) => {
                                let revision = draft.revision.clone();
                                panel.promotion = Some(draft);
                                panel.open_editor(None, revision, window, cx);
                            }
                            Some(Err(error)) => {
                                panel.browse(None, window, cx);
                                panel.error = Some(error.to_string());
                            }
                            None => panel.browse(None, window, cx),
                        }
                    }
                    Err(error) => {
                        panel.screen = Screen::Failed;
                        panel.error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn open_note(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(revision) = self.notes.get(index).and_then(|note| note.revisions.last()) else {
            return;
        };
        self.open_editor(Some(index), revision.clone(), window, cx);
    }

    fn open_editor(
        &mut self,
        note: Option<usize>,
        base: NoteRevision,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.clear_feedback();
        let title = cx.new(|cx| InputState::new(window, cx).default_value(base.title.clone()));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(12)
                .default_value(base.markdown.clone())
        });
        let subscriptions = [
            cx.subscribe(&title, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&body, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        body.read(cx).focus_handle(cx).focus(window, cx);
        self.screen = Screen::Edit(Editor {
            note,
            base,
            title,
            body,
            scroll: ScrollHandle::new(),
            preview: None,
            show_blocks: false,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    pub(super) fn back(&mut self, explicit: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        self.clear_feedback();
        match &self.screen {
            Screen::Edit(editor) if editor.preview.is_some() && !explicit => {
                self.set_preview(false, window, cx);
            }
            Screen::Edit(editor) if editor.dirty(cx) && !explicit => {
                self.error =
                    Some("Save the revision or discard your changes before leaving.".into());
            }
            Screen::Compare { note, .. } => self.open_note(*note, window, cx),
            Screen::Edit(editor) => {
                let note = editor.note;
                self.promotion = None;
                self.requested_source = None;
                self.browse(note, window, cx);
            }
            Screen::Browse | Screen::Failed => cx.emit(NotesEvent::Close),
            Screen::Loading => {}
        }
        cx.notify();
    }

    pub(super) fn select_block(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (Screen::Edit(editor), Some(draft)) = (&mut self.screen, &self.promotion) else {
            return;
        };
        let Some(range) = draft.code_blocks.get(index) else {
            return;
        };
        let block = &draft.revision.markdown[range.clone()];
        editor
            .body
            .update(cx, |body, cx| body.set_value(block, window, cx));
        editor.show_blocks = false;
        editor.body.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn save_editor(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::Edit(editor) = &self.screen else {
            return;
        };
        if !editor.dirty(cx) {
            return;
        }
        self.write(editor.note, editor.value(cx), false, window, cx);
    }

    pub(super) fn compare(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.task.is_some() || self.notes[index].revisions.len() < 2 {
            return;
        }
        self.clear_feedback();
        self.screen = Screen::Compare {
            note: index,
            earlier: self.notes[index].revisions.len() - 2,
        };
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn step_revision(&mut self, offset: isize, cx: &mut Context<'_, Self>) {
        if let Screen::Compare { note, earlier } = &mut self.screen
            && self.task.is_none()
        {
            *earlier = earlier
                .saturating_add_signed(offset)
                .min(self.notes[*note].revisions.len() - 2);
            cx.notify();
        }
    }

    pub(super) fn restore(
        &mut self,
        note: usize,
        earlier: usize,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.write(
            Some(note),
            self.notes[note].revisions[earlier].clone(),
            true,
            window,
            cx,
        );
    }

    fn write(
        &mut self,
        note: Option<usize>,
        revision: NoteRevision,
        restoring: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.task.is_some() {
            return;
        }
        self.clear_feedback();
        if let Err(error) = revision.validate() {
            self.error = Some(error.to_string());
            cx.notify();
            return;
        }
        let previous = note.map(|index| (self.notes[index].id, self.notes[index].revisions.len()));
        let source = self.requested_source.clone();
        let store = self.store.clone();
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    match previous {
                        Some((id, expected)) => store.revise(id, expected, revision),
                        None => store.create(
                            source.ok_or(magenta_core::NoteStoreError::InvalidData)?,
                            revision,
                        ),
                    }
                })
                .await;
            _ = panel.update_in(window, |panel, window, cx| {
                panel.task = None;
                match result {
                    Ok(saved) => {
                        let index = note.unwrap_or(panel.notes.len());
                        if let Some(existing) = panel.notes.get_mut(index) {
                            *existing = saved;
                        } else {
                            panel.notes.push(saved);
                        }
                        panel.promotion = None;
                        panel.requested_source = None;
                        if let Screen::Edit(editor) = &mut panel.screen {
                            editor.note = Some(index);
                            editor.base = panel.notes[index].revisions.last().unwrap().clone();
                        } else {
                            panel.open_note(index, window, cx);
                        }
                        panel.status = Some(if restoring {
                            "Earlier revision restored."
                        } else {
                            "Revision saved."
                        });
                    }
                    Err(error) => panel.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn open_source(
        &mut self,
        index: usize,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.task.is_some() {
            return;
        }
        self.clear_feedback();
        let bookmark = self.notes[index].source.clone();
        let history = self.history.clone();
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = verify_note_source(&history, &bookmark).await;
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                match result {
                    Ok(()) => cx.emit(NotesEvent::OpenSource(bookmark)),
                    Err(error) => panel.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn save_as(&mut self, index: usize, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        self.clear_feedback();
        let note = &self.notes[index];
        let revision = note.revisions.last().unwrap().clone();
        let name = format!("magenta-note-{}.md", note.id);
        let folder = std::env::home_dir().unwrap_or_default();
        let picker = cx.prompt_for_new_path(&folder, Some(&name));
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = match picker.await {
                Ok(Ok(Some(path))) => {
                    window
                        .background_executor()
                        .spawn(async move {
                            save_note_as(&revision, &path)
                                .map(|()| true)
                                .map_err(|error| {
                                    if matches!(
                                        error,
                                        magenta_application::ExportError::AlreadyExists
                                    ) {
                                        "Choose a new filename. The existing file was kept."
                                    } else {
                                        "Could not create the Markdown file."
                                    }
                                })
                        })
                        .await
                }
                Ok(Err(_)) => Err("Could not open the file picker."),
                Ok(Ok(None)) | Err(_) => Ok(false),
            };
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                match result {
                    Ok(true) => panel.status = Some("Markdown file saved."),
                    Ok(false) => {}
                    Err(error) => panel.error = Some(error.into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn clear_feedback(&mut self) {
        self.error = None;
        self.status = None;
    }
}
