//! The editor owns each quote as one undoable inline token. The token's ID
//! carries the original Markdown, so Undo and reopened drafts need no registry.
//! Expand tokens at the boundary with the clipboard and the model.
use std::ops::Range;

use gpui_kit::{
    ClipboardItem,
    component::input::{InlineToken, InlineTokenSpan},
};

use super::*;
use crate::components::MessageMarkdown;

pub(in crate::components::prompt_input) struct QuoteCard {
    pub index: usize,
    pub source: SharedString,
    pub body: MessageMarkdown,
    pub scroll: gpui_kit::ScrollHandle,
    pub editor: Option<Entity<TextareaState>>,
}

fn markdown(input: &TextareaState, selection: Range<usize>) -> String {
    let text = input.value();
    let mut result = String::new();
    let mut start = selection.start;
    for span in input.tokens() {
        let range = span.range();
        if range.start < start || range.end > selection.end {
            continue;
        }
        result.push_str(&text[start..range.start]);
        result.push_str(separator(&result));
        result.push_str(&PromptComposer::quoted_text(span.token().id()));
        start = range.end;
    }
    result.push_str(&text[start..selection.end]);
    result
}

pub(super) fn separator(draft: &str) -> &'static str {
    if draft.is_empty() || draft.ends_with("\n\n") {
        ""
    } else if draft.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    }
}

impl PromptComposer {
    pub(crate) fn prompt_text(&self, cx: &App) -> String {
        let input = self.input.read(cx);
        if input.tokens().is_empty() {
            return input.text().to_string();
        }
        markdown(input, 0..input.text().len())
    }

    pub(crate) fn append_quote(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_model_retry() || text.trim().is_empty() {
            return;
        }
        let end = self.input.read(cx).text().len();
        let index = self.input.read(cx).tokens().len();
        if self.replace_quote(end..end, text, window, cx) {
            // Adding another passage must not discard an unapplied edit.
            if !self.editing_quote() {
                self.show_quote(index, cx);
            }
            cx.notify();
        }
    }

    fn replace_quote(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let token = InlineToken::new(text.to_owned(), "Quote");
        let accepted = self.input.update(cx, |input, cx| {
            input
                .replace_range_with_token(range, token, window, cx)
                .is_ok()
        });
        if accepted {
            self.after_insertion(window, cx);
        } else {
            self.set_inline_error(
                ErrorPresentation {
                    code: "MAG-QUOTE",
                    severity: crate::ErrorSeverity::Warning,
                    title: "Couldn’t add quote",
                    message: "Finish editing the current character and try again.",
                },
                cx,
            );
        }
        accepted
    }

    pub(in crate::components::prompt_input) fn copy_quote_selection(
        &self,
        cut: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let input = self.input.read(cx);
        let selection = input.selected_range();
        if !input.focus_handle(cx).is_focused(window)
            || !input
                .tokens()
                .iter()
                .any(|span| selection.contains(&span.range().start))
        {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(markdown(input, selection)));
        if cut {
            self.input
                .update(cx, |input, cx| input.replace("", window, cx));
        }
        cx.stop_propagation();
    }

    pub(in crate::components::prompt_input) fn show_quote(
        &mut self,
        index: usize,
        cx: &mut Context<'_, Self>,
    ) {
        let tokens = self.input.read(cx).tokens();
        let index = index.min(tokens.len().saturating_sub(1));
        let Some(span) = tokens.get(index) else {
            self.quote_card = None;
            return;
        };
        let source = span.token().id().clone();
        if self
            .quote_card
            .as_ref()
            .is_some_and(|card| card.index == index && card.source == source)
        {
            return;
        }
        self.quote_card = Some(QuoteCard {
            index,
            body: MessageMarkdown::new(&source, cx),
            scroll: gpui_kit::ScrollHandle::new(),
            source,
            editor: None,
        });
    }

    pub(in crate::components::prompt_input) fn editing_quote(&self) -> bool {
        self.quote_card
            .as_ref()
            .is_some_and(|card| card.editor.is_some())
    }

    pub(in crate::components::prompt_input) fn edit_quote(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(card) = self.quote_card.as_mut() else {
            return;
        };
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 4)
                .default_value(card.source.clone())
        });
        input.focus_handle(cx).focus(window, cx);
        card.editor = Some(input);
        cx.notify();
    }

    fn quote_range(&self, cx: &App) -> Option<Range<usize>> {
        let card = self.quote_card.as_ref()?;
        self.input
            .read(cx)
            .tokens()
            .get(card.index)
            .filter(|span| span.token().id() == &card.source)
            .map(InlineTokenSpan::range)
    }

    pub(in crate::components::prompt_input) fn finish_quote(
        &mut self,
        apply: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if apply
            && let Some(range) = self.quote_range(cx)
            && let Some(editor) = self
                .quote_card
                .as_ref()
                .and_then(|card| card.editor.as_ref())
        {
            let text = editor.read(cx).value();
            if text.trim().is_empty() {
                self.remove_quote(window, cx);
                return;
            }
            if !self.replace_quote(range, &text, window, cx) {
                return;
            }
        }
        if let Some(card) = self.quote_card.as_mut() {
            card.editor = None;
        }
        self.focus(window, cx);
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn remove_quote(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(range) = self.quote_range(cx) {
            self.input.update(cx, |input, cx| {
                input.set_selected_range(range, cx);
                input.replace("", window, cx);
            });
            self.quote_card = None;
            self.focus(window, cx);
            cx.notify();
        }
    }
}
