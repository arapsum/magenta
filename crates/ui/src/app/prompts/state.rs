use super::*;

pub(super) enum Change {
    Save(Option<usize>, PromptTemplate),
    Delete(usize),
}

impl Change {
    // The worker builds a candidate snapshot. Publish it to the view only
    // after the adapter has successfully replaced the previous version.
    fn apply(self, prompts: &mut Vec<PromptTemplate>) -> Option<usize> {
        match self {
            Self::Save(Some(index), template) => {
                prompts[index] = template;
                Some(index)
            }
            Self::Save(None, template) => {
                prompts.push(template);
                Some(prompts.len() - 1)
            }
            Self::Delete(index) => {
                prompts.remove(index);
                None
            }
        }
    }
}

impl PromptLibrary {
    pub(super) fn new(
        store: Arc<dyn PromptStore>,
        source: Source,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search by name or content"));
        let subscription = cx.subscribe_in(
            &search,
            window,
            |library, _, event: &InputEvent, window, cx| {
                if matches!(library.screen, Screen::Browse) {
                    match event {
                        InputEvent::Change => library.filter(cx),
                        InputEvent::PressEnter { .. } => library.open_selected(window, cx),
                        _ => {}
                    }
                }
            },
        );
        let mut library = Self {
            embedded: false,
            store,
            source,
            focus: cx.focus_handle(),
            search,
            _search_subscription: subscription,
            scroll: ScrollHandle::new(),
            prompts: Arc::default(),
            field_counts: Vec::new(),
            results: Vec::new(),
            selected: 0,
            screen: Screen::Loading,
            error: None,
            task: None,
            notice: None,
        };
        library.load(window, cx);
        library
    }

    pub(super) fn load(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        self.error = None;
        self.notice = None;
        self.screen = Screen::Loading;
        self.focus.focus(window, cx);
        let store = self.store.clone();
        let read = cx.background_executor().spawn(async move { store.load() });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = read.await;
            _ = view.update_in(window, |library, window, cx| {
                library.task = None;
                match result {
                    Ok(templates) => {
                        library.replace_prompts(templates, cx);
                        if let Some(text) = library.source.from_message.take() {
                            library.edit(None, String::new(), text, window, cx);
                        } else {
                            library.browse(window, cx);
                        }
                    }
                    Err(error) => {
                        library.screen = Screen::Failed;
                        library.error = Some(error.to_string());
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn persist(&mut self, change: Change, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        self.error = None;
        let store = self.store.clone();
        let previous = self.prompts.clone();
        let write = cx.background_executor().spawn(async move {
            let mut templates = previous.as_ref().clone();
            let saved = change.apply(&mut templates);
            store
                .save(&previous, &templates)
                .map(|()| (templates, saved))
        });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = write.await;
            _ = view.update_in(window, |library, window, cx| {
                library.task = None;
                match result {
                    Ok((templates, saved)) => {
                        library.replace_prompts(templates,cx);
                        if let Some(index) = saved {
                            library.select_saved(index, window, cx);
                            library.preview(index, window, cx);
                        } else {
                            library.browse(window, cx);
                        }
                    }
                    Err(error) => {
                        library.error = Some(match error {
                            PromptStoreError::Conflict => "Library changed elsewhere. Copy your edits and reopen the library before saving.".into(),
                            _ => error.to_string(),
                        });
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    // Derive the counts once when the saved snapshot changes. The preview
    // parser handles repeated, escaped and non-ASCII placeholders.
    pub(super) fn replace_prompts(
        &mut self,
        templates: Vec<PromptTemplate>,
        cx: &mut Context<'_, Self>,
    ) {
        self.field_counts = templates
            .iter()
            .map(|prompt| PromptPattern::parse(&prompt.body).variables().len())
            .collect();
        self.prompts = Arc::new(templates);
        self.filter(cx);
    }

    pub(super) fn filter(&mut self, cx: &mut Context<'_, Self>) {
        self.results = search_prompts(&self.prompts, &self.search.read(cx).value());
        self.selected = 0;
        self.scroll.set_offset(gpui_kit::Point::default());
        cx.notify();
    }

    // Keep the saved prompt selected when the user goes back to the list.
    // Only clear a search when it would hide a new or renamed template.
    fn select_saved(&mut self, index: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.results.contains(&index) {
            self.search
                .update(cx, |search, cx| search.set_value("", window, cx));
            self.filter(cx);
        }
        if let Some(pos) = self.results.iter().position(|item| *item == index) {
            self.selected = pos;
            self.scroll.scroll_to_item(pos);
        }
    }

    pub(super) fn browse(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.error = None;
        self.screen = Screen::Browse;
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() && !matches!(self.screen, Screen::Loading) {
            return;
        }
        self.error = None;
        match std::mem::replace(&mut self.screen, Screen::Browse) {
            Screen::Edit(Editor {
                previous_preview: Some(preview),
                ..
            })
            | Screen::ReviewTask(preview, _)
            | Screen::Delete(preview) => self.show_preview(preview, window, cx),
            Screen::Edit(_) | Screen::Preview(_) | Screen::ReviewImport(_) => {
                self.browse(window, cx);
            }
            _ => cx.emit(LibraryEvent::Dismiss),
        }
    }

    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(&index) = self.results.get(self.selected) {
            self.preview(index, window, cx);
        }
    }

    pub(super) fn on_action(
        &mut self,
        action: PromptAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match action {
            PromptAction::Back => self.back(window, cx),
            PromptAction::Confirm => match self.screen {
                Screen::Edit(_) => self.save_editor(window, cx),
                Screen::Browse => self.open_selected(window, cx),
                Screen::Preview(_) => self.insert(false, cx),
                Screen::ReviewImport(_) => self.confirm_import(window, cx),
                _ => {}
            },
            PromptAction::Previous | PromptAction::Next if !self.results.is_empty() => {
                let count = self.results.len();
                self.selected = if action == PromptAction::Next {
                    (self.selected + 1) % count
                } else {
                    (self.selected + count - 1) % count
                };
                self.scroll.scroll_to_item(self.selected);
                cx.notify();
            }
            _ => {}
        }
    }
}
