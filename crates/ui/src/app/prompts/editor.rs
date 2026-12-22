use super::{state::Change, *};

impl Editor {
    fn template(
        &self,
        prompts: &[PromptTemplate],
        cx: &App,
    ) -> Result<PromptTemplate, &'static str> {
        validate_prompt(
            prompts,
            self.replacing,
            &self.name.read(cx).value(),
            &self.body.read(cx).value(),
        )
    }
}

impl Preview {
    pub(super) fn values(&self, cx: &App) -> Vec<String> {
        self.fields
            .iter()
            .map(|field| field.read(cx).value().to_string())
            .collect()
    }
}

impl PromptLibrary {
    pub(super) fn edit(
        &mut self,
        replacing: Option<usize>,
        name: String,
        body: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.task.is_some() {
            return;
        }
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("e.g. Release notes")
                .default_value(name)
        });
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Write a prompt. Use {{topic}} where the text should change.")
                .rows(6)
                .default_value(body)
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &name,
                window,
                |library, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. })
                        && let Screen::Edit(editor) = &library.screen
                    {
                        editor.body.focus_handle(cx).focus(window, cx);
                    }
                    if matches!(event, InputEvent::Change) {
                        library.error = None;
                        cx.notify();
                    }
                },
            ),
            cx.subscribe(&body, |library, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    library.error = None;
                    cx.notify();
                }
            }),
        ];
        name.focus_handle(cx).focus(window, cx);
        name.update(cx, |input, cx| input.select_all(window, cx));
        self.error = None;
        let previous_preview = match std::mem::replace(&mut self.screen, Screen::Browse) {
            Screen::Preview(preview) => Some(preview),
            _ => None,
        };
        self.screen = Screen::Edit(Editor {
            previous_preview,
            replacing,
            name,
            body,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    pub(super) fn edit_selected(
        &mut self,
        duplicate: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Screen::Preview(preview) = &self.screen else {
            return;
        };
        let prompt = &self.prompts[preview.index];
        let name = if duplicate {
            self.copy_name(&prompt.name)
        } else {
            prompt.name.clone()
        };
        self.edit(
            (!duplicate).then_some(preview.index),
            name,
            prompt.body.clone(),
            window,
            cx,
        );
    }

    fn copy_name(&self, original: &str) -> String {
        let names = self
            .prompts
            .iter()
            .map(|p| p.name.to_lowercase())
            .collect::<std::collections::HashSet<_>>();
        // At least one of these names is free, even if the user made several copies.
        for number in 1..=self.prompts.len() + 1 {
            let suffix = if number == 1 {
                " copy".into()
            } else {
                format!(" copy {number}")
            };
            let root: String = original
                .chars()
                .take(PromptTemplate::MAX_NAME_CHARS - suffix.len())
                .collect();
            let name = format!("{}{suffix}", root.trim_end());
            if !names.contains(&name.to_lowercase()) {
                return name;
            }
        }
        unreachable!("more candidates than existing names")
    }

    pub(super) fn save_editor(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::Edit(editor) = &self.screen else {
            return;
        };
        match editor.template(&self.prompts, cx) {
            Ok(template) => self.persist(Change::Save(editor.replacing, template), window, cx),
            Err(message) => {
                self.error = Some(message.into());
                cx.notify();
            }
        }
    }

    pub(super) fn ask_delete(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !matches!(self.screen, Screen::Preview(_)) {
            return;
        }
        if let Screen::Preview(preview) = std::mem::replace(&mut self.screen, Screen::Browse) {
            self.screen = Screen::Delete(preview);
            self.focus.focus(window, cx);
            self.error = None;
            cx.notify();
        }
    }

    pub(super) fn delete(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if let Screen::Delete(preview) = &self.screen {
            self.persist(Change::Delete(preview.index), window, cx);
        }
    }

    pub(super) fn preview(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.task.is_some() {
            return;
        }
        let pattern = PromptPattern::parse(&self.prompts[index].body);
        let mut fields = Vec::new();
        let mut subscriptions = Vec::new();
        for _ in pattern.variables() {
            let field = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(1, 3)
                    .placeholder("Enter a value")
            });
            subscriptions.push(cx.subscribe(&field, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
            fields.push(field);
        }
        self.show_preview(
            Preview {
                index,
                pattern,
                fields,
                _subscriptions: subscriptions,
            },
            window,
            cx,
        );
    }

    pub(super) fn show_preview(
        &mut self,
        preview: Preview,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(field) = preview.fields.first() {
            field.focus_handle(cx).focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        self.screen = Screen::Preview(preview);
        self.error = None;
        cx.notify();
    }

    pub(super) fn insert(&self, new_tab: bool, cx: &mut Context<'_, Self>) {
        let Screen::Preview(preview) = &self.screen else {
            return;
        };
        if !new_tab && !self.source.can_insert {
            return;
        }
        if let Ok(text) = preview.pattern.try_expand(&preview.values(cx)) {
            cx.emit(if new_tab {
                LibraryEvent::NewTab(text)
            } else {
                LibraryEvent::Insert(text)
            });
        }
    }
}
