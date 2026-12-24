use super::header::PaneWidth;
use super::*;
use crate::components::visual::tabbable_button;
use gpui_kit::assets::IconName as Glyph;

fn language_label(language: &str) -> String {
    match language.to_ascii_lowercase().as_str() {
        "" | "text" | "plain text" => "Plain text".into(),
        "javascript" | "js" => "JavaScript".into(),
        "typescript" | "ts" => "TypeScript".into(),
        "cpp" => "C++".into(),
        "csharp" => "C#".into(),
        "json" | "yaml" | "toml" | "html" | "css" | "tsx" | "jsx" | "sql" => {
            language.to_ascii_uppercase()
        }
        _ => {
            let mut chars = language.chars();
            chars
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .chain(chars)
                .collect()
        }
    }
}

impl AgentWorkbench {
    /// Subscribe only to the visible file and ignore repaints such as
    /// blinking the caret. Moving a selection updates the attach action.
    pub(super) fn watch_selection(&mut self, cx: &mut Context<'_, Self>) {
        let Some(index) = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
            .filter(|&index| {
                let tab = &self.tabs[index];
                tab.mode == WorkbenchViewMode::File
                    && tab.state == TabLoadState::Ready
                    && !self.branch_review.has_preview()
            })
        else {
            self.selection_observer = None;
            return;
        };
        let tab = &mut self.tabs[index];
        let editor = &tab.editor;
        if self
            .selection_observer
            .as_ref()
            .is_some_and(|(id, _)| *id == editor.entity_id())
        {
            return;
        }
        let selection =
            |editor: &EditorState| (editor.selected_range(), editor.is_selection_reversed());
        // Keep the strip across focus changes. Creating it only once the
        // user selects text would move the code under their pointer.
        let gutter = tab
            .excerpt_gutter
            .get_or_insert_with(|| {
                editor.update(cx, |editor, cx| {
                    editor.create_gutter_decorations_collection(Vec::new(), cx)
                })
            })
            .clone();
        let mut last = selection(editor.read(cx));
        gutter::mark_excerpt(&gutter, last.0.clone(), cx);
        let observer = cx.observe(editor, move |_, editor, cx| {
            let next = selection(editor.read(cx));
            if last != next {
                let previous = std::mem::replace(&mut last, next);
                if previous.0 != last.0 && !(previous.0.is_empty() && last.0.is_empty()) {
                    gutter::mark_excerpt(&gutter, last.0.clone(), cx);
                }
                cx.notify();
            }
        });
        self.selection_observer = Some((editor.entity_id(), observer));
    }

    pub(super) fn editor_footer(
        &self,
        tab: &WorkbenchTab,
        view: Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let editor = tab.editor.read(cx);
        let position = editor.cursor_position();
        let location = format!("Ln {}, Col {}", position.line + 1, position.character + 1);
        let language = language_label(&editor.language_name());
        let show_label = self.editor_width != PaneWidth::Tiny;
        let wide = matches!(self.editor_width, PaneWidth::Wide | PaneWidth::Regular);
        let path = tab.path.clone();
        let label = if tab.wrapped {
            "Disable word wrap"
        } else {
            "Enable word wrap"
        };
        let wrap = Button::new("workbench-wrap")
            .debug_selector(|| "workbench-wrap".into())
            .ghost()
            .xsmall()
            .compact()
            .h(px(22.))
            .accessibility_label(label)
            .tooltip(label)
            .toggled(tab.wrapped)
            .icon(Icon::new(Glyph::TextWrap).size(px(14.)))
            .when(wide, |button| button.label("Wrap"))
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    if let Some(index) = workbench.tab_index(&path) {
                        let tab = &mut workbench.tabs[index];
                        tab.wrapped = !tab.wrapped;
                        tab.editor.update(cx, |editor, cx| {
                            editor.set_soft_wrap(tab.wrapped, window, cx);
                        });
                        cx.notify();
                    }
                });
            });
        h_flex()
            .id("workbench-editor-status")
            .debug_selector(|| "workbench-editor-status".into())
            .role(gpui_kit::Role::Status)
            .aria_label(format!("Read-only {language}, {location}"))
            .h(px(28.))
            .min_w_0()
            .w_full()
            .flex_none()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().title_bar)
            .text_size(crate::components::visual::CAPTION_SIZE)
            .text_color(cx.theme().muted_foreground)
            .pl(px(12.))
            .pr(px(6.))
            .gap(px(10.))
            .child(
                h_flex()
                    .id("workbench-read-only")
                    .debug_selector(|| "workbench-read-only".into())
                    .gap(px(5.))
                    .flex_none()
                    .child(Icon::new(Glyph::Lock).size(px(12.)))
                    .when(show_label, |row| row.child("Read-only"))
                    .tooltip(|window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new("Read-only").build(window, cx)
                    }),
            )
            .child(div().flex_1().min_w_0())
            .child(div().min_w_0().truncate().child(language))
            .child(div().h(px(12.)).w_px().flex_none().bg(cx.theme().border))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(location),
            )
            .child(tabbable_button(wrap, true))
    }
}
