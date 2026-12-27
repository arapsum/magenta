//! A fixed navigation target per user turn, independent of list virtualisation.
use super::*;
use crate::components::{motion, visual};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::{KeyDownEvent, ScrollHandle};

const REVEAL: Duration = Duration::from_millis(1100);

pub(super) struct PromptRail {
    focus: FocusHandle,
    scroll: ScrollHandle,
    hover: Option<MessageId>,
    cursor: Option<MessageId>,
    inside: bool,
    last_scroll: Option<Instant>,
    fade: Option<Task<()>>,
}

impl PromptRail {
    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, ConversationView>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_focus(&focus, window, |view, _, cx| {
            let index = view.visible_prompt().unwrap_or(0);
            let target = view.page_questions().nth(index).map(|(m, _)| m.id);
            view.prompts.cursor = target;
            view.prompts.scroll.scroll_to_item(index);
            cx.notify();
        })
        .detach();
        cx.on_blur(&focus, window, |view, _, cx| {
            view.prompts.cursor = None;
            cx.notify();
        })
        .detach();
        Self {
            focus,
            scroll: ScrollHandle::new(),
            hover: None,
            cursor: None,
            inside: false,
            last_scroll: None,
            fade: None,
        }
    }

    pub(super) const fn has_preview(&self) -> bool {
        self.hover.is_some()
    }

    pub(super) fn reset(&mut self) {
        self.hover = None;
        self.cursor = None;
        self.last_scroll = None;
        self.fade = None;
        self.inside = false;
        self.scroll = ScrollHandle::new();
    }
}

impl ConversationView {
    fn prompt_in_view(&self, id: MessageId) -> bool {
        self.messages
            .iter()
            .position(|r| r.message.id == id)
            .and_then(|index| self.list_state.bounds_for_item(index))
            .is_some_and(|bounds| bounds.intersects(&self.list_state.viewport_bounds()))
    }

    // A history page can start in the middle of an assistant reply. Keep
    // that position distinct from the first prompt for directional jumps.
    pub(super) fn visible_question_row(&self) -> Option<usize> {
        if let Some(id) = self.question_cursor
            && self.prompt_in_view(id)
        {
            return self.messages.iter().position(|item| item.message.id == id);
        }
        let end = if self.is_scrolled_up() {
            self.list_state
                .logical_scroll_top()
                .item_ix
                .saturating_add(1)
        } else {
            self.messages.len()
        };
        self.messages
            .iter()
            .take(end)
            .rposition(|item| item.message.role == MessageRole::User)
    }

    fn visible_prompt(&self) -> Option<usize> {
        // The first mark is a keyboard destination, but it isn't selected
        // while the reader is still above the first question on this page.
        let row = self.visible_question_row()?;
        Some(
            self.messages[..row]
                .iter()
                .filter(|r| r.message.role == MessageRole::User)
                .count(),
        )
    }

    /// A scroll burst only needs one outstanding wake-up. No clock runs at rest.
    pub(super) fn reveal_prompts(&mut self, cx: &Context<'_, Self>) {
        if self.reading_pane || self.page_questions().next().is_none() {
            return;
        }
        self.prompts.last_scroll = Some(cx.background_executor().now());
        if !self.prompts.inside && self.prompts.cursor.is_none() {
            self.prompts
                .scroll
                .scroll_to_item(self.visible_prompt().unwrap_or(0));
        }
        if self.prompts.fade.is_some() {
            return;
        }
        self.prompts.fade = Some(cx.spawn(async move |view, cx| {
            let mut wait = REVEAL;
            loop {
                cx.background_executor().timer(wait).await;
                let Ok(Some(next)) = view.update(cx, |view, cx| {
                    let state = &mut view.prompts;
                    let elapsed = cx
                        .background_executor()
                        .now()
                        .saturating_duration_since(state.last_scroll?);
                    if elapsed >= REVEAL {
                        state.last_scroll = None;
                        state.fade = None;
                        cx.notify();
                        return None;
                    }
                    Some(REVEAL.saturating_sub(elapsed))
                }) else {
                    break;
                };
                wait = next;
            }
        }));
    }

    // Dismiss a pointer hint even if focus is still in the composer. Keep
    // Escape available to the focused control (including the rail itself).
    pub(super) fn dismiss_prompt_hint(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            self.prompts.hover = None;
            cx.notify();
        }
    }

    fn prompt_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let last = self.page_questions().count().saturating_sub(1);
        let index = self
            .page_questions()
            .position(|(m, _)| Some(m.id) == self.prompts.cursor)
            .or_else(|| self.visible_prompt())
            .unwrap_or(0);
        let key = event.keystroke.key.as_str();
        let next = match key {
            "up" => index.saturating_sub(1),
            "down" => (index + 1).min(last),
            "home" => 0,
            "end" => last,
            "enter" | "space" => index,
            "escape" => {
                if self.has_newer {
                    cx.emit(ConversationViewEvent::FocusComposer);
                } else {
                    self.composer.update(cx, |c, cx| c.focus(window, cx));
                }
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        let target = self.page_questions().nth(next).map(|(m, _)| m.id);
        if let Some(id) = target {
            self.prompts.hover = None;
            self.prompts.cursor = Some(id);
            self.prompts.scroll.scroll_to_item(next);
            if matches!(key, "enter" | "space") {
                cx.emit(ConversationViewEvent::JumpToPrompt(id));
            }
            cx.notify();
        }
        cx.stop_propagation();
    }

    // Resolve the very first movement too, before individual marks are painted.
    fn preview_at(&mut self, y: gpui_kit::Pixels, cx: &mut Context<'_, Self>) {
        let target = self.prompt_at(y);
        if self.prompts.hover != target {
            self.prompts.hover = target;
            cx.notify();
        }
    }

    fn prompt_at(&self, y: gpui_kit::Pixels) -> Option<MessageId> {
        let local = y - self.prompts.scroll.bounds().top() - self.prompts.scroll.offset().y;
        self.page_questions()
            .enumerate()
            .find(|(i, _)| local >= mark_top(*i) && local < mark_top(*i + 1))
            .map(|(_, (m, _))| m.id)
    }

    pub(super) fn prompt_rail(
        &self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        if self.reading_pane || self.attachment_preview_is_open() || self.model_menu.is_open() {
            return None;
        }
        let count = self.page_questions().count();
        if count == 0 {
            return None;
        }
        let state = &self.prompts;
        let focused = state.focus.is_focused(window);
        let visible = state.inside || focused || state.last_scroll.is_some();
        let alpha = motion::phase("prompt-marks", visible, motion::HOVER, window, cx);
        let active = self.visible_prompt();
        let cursor = if focused {
            state
                .cursor
                .filter(|id| self.match_author(*id) == Some(MessageRole::User))
                .or_else(|| {
                    self.page_questions()
                        .nth(active.unwrap_or(0))
                        .map(|(m, _)| m.id)
                })
        } else {
            None
        };
        // Keyboard focus owns the hint, spoken label and activation until a
        // click explicitly moves it to another prompt.
        let hovered = state
            .hover
            .and_then(|_| self.prompt_at(window.mouse_position().y));
        let preview = cursor.or(hovered);
        let mut rail = v_flex()
            .id("prompt-rail")
            .debug_selector(|| "prompt-rail".into())
            .relative()
            .w_full()
            .max_h_full()
            .role(Role::Group)
            .aria_label("Jump to a prompt")
            .aria_description("Use Up or Down to preview, Enter to jump and Escape to leave.")
            .on_key_down(cx.listener(Self::prompt_keys))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_mouse_move(
                cx.listener(|view, event: &gpui_kit::MouseMoveEvent, _, cx| {
                    view.preview_at(event.position.y, cx);
                }),
            )
            .on_hover(cx.listener(move |view, inside: &bool, w, cx| {
                view.prompts.inside = *inside;
                if *inside {
                    view.preview_at(w.mouse_position().y, cx);
                } else {
                    view.prompts.hover = None;
                }
                cx.notify();
            }))
            .track_scroll(&state.scroll)
            .overflow_y_scroll()
            .h(mark_top(count));
        let mut hint = None;
        if visible || alpha > 0. {
            for (index, (message, _)) in self.page_questions().enumerate() {
                let id = message.id;
                let name = format!(
                    "Prompt {} of {count} · {}",
                    index + 1,
                    prompt_preview(message)
                );
                let highlighted = preview == Some(id);
                if highlighted
                    && (self.question_cursor != Some(id)
                        || hovered == Some(id)
                        || !self.prompt_in_view(id))
                {
                    hint = Some(self.prompt_hint(index, name.clone(), cx));
                }
                rail = rail.child(prompt_mark(
                    id,
                    name,
                    Some(index) == active,
                    highlighted,
                    cursor == Some(id),
                    cx,
                ));
            }
        }
        let rail = rail
            .when(!focused && (visible || alpha > 0.), |v| v.opacity(alpha))
            .test_support()
            .track_focus(&state.focus);
        Some(self.place_prompts(rail, hint))
    }

    fn place_prompts(&self, rail: impl IntoElement, hint: Option<AnyElement>) -> AnyElement {
        // The jump button sits in the middle. Reserve the same gutter
        // when it appears so the pointer stays on the same prompt.
        let bottom = if !self.has_newer && self.is_scrolled_up() {
            px(6.) - JUMP_SIZE - FOOTER_GAP
        } else {
            px(6.)
        };
        v_flex()
            .absolute()
            .right_0()
            .top(px(6.))
            .bottom(bottom)
            .w(px(24.))
            .justify_center()
            .child(
                v_flex()
                    .relative()
                    .max_h_full()
                    .w_full()
                    .child(rail)
                    .children(hint),
            )
            .into_any_element()
    }

    fn prompt_hint(&self, index: usize, name: String, cx: &App) -> AnyElement {
        let scroll = &self.prompts.scroll;
        // A two-line hint can extend beyond the first or last mark. Only
        // constrain it at the actual reading viewport, not the list of marks.
        let bounds = self.list_state.viewport_bounds();
        let middle = mark_top(index) + scroll.offset().y + px(12.);
        let min = bounds.top() - scroll.bounds().top() + px(32.);
        // The last marks may extend into the margin beside Jump to latest.
        let max = bounds.bottom().max(scroll.bounds().bottom()) - scroll.bounds().top() - px(32.);
        let hint = div()
            .flex_none()
            .id("prompt-hint")
            .debug_selector(|| "prompt-hint".into())
            .w(px(216.))
            .rounded(px(10.))
            .border_1()
            .border_color(cx.theme().input)
            .bg(visual::surface(visual::SurfaceLevel::Floating, cx))
            .shadow(visual::elevation(visual::Elevation::Bubble, cx))
            .px(px(12.))
            .py(px(8.))
            .text_size(px(13.))
            .line_height(px(18.))
            .child(name);
        v_flex()
            .absolute()
            .right(px(30.))
            .top(middle.clamp(min, max.max(min)))
            .w(px(216.))
            .h(px(0.))
            .justify_center()
            .child(hint)
            .into_any_element()
    }
}

fn mark_top(index: usize) -> gpui_kit::Pixels {
    px(24.) * f32::from(u16::try_from(index).unwrap_or_default())
}

fn prompt_mark(
    id: MessageId,
    label: String,
    current: bool,
    highlighted: bool,
    focused: bool,
    cx: &Context<'_, ConversationView>,
) -> AnyElement {
    let theme = cx.theme();
    let length = if highlighted {
        17.
    } else if current {
        14.
    } else {
        9.
    };
    h_flex()
        .id(("prompt-mark", id.0))
        .debug_selector(move || format!("prompt-mark-{}", id.0))
        .role(Role::Button)
        .aria_label(label)
        .aria_selected(current)
        .w_full()
        .h(px(24.))
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded(px(6.))
        // Keep one Tab stop but give each destination its own accessible
        // focus event, even when adjacent prompts have identical wording.
        .when(focused, |row| {
            row.aria_active_descendant()
                .border_1()
                .border_color(theme.ring)
        })
        .when(highlighted, |row| row.bg(theme.magenta.opacity(0.08)))
        .child(
            div()
                .h(px(2.))
                .w(px(length))
                .rounded_full()
                .bg(if current || highlighted {
                    theme.magenta
                } else {
                    theme.muted_foreground
                }),
        )
        .on_click(cx.listener(move |view, _, window, cx| {
            if view.prompts.focus.is_focused(window) {
                view.prompts.cursor = Some(id);
            }
            cx.emit(ConversationViewEvent::JumpToPrompt(id));
        }))
        .test_support()
        .into_any_element()
}

pub fn prompt_preview(question: &Message) -> String {
    let mut title = question
        .command_id
        .as_ref()
        .map_or_else(String::new, |command| format!("/{}", command.as_str()));
    let mut remaining = 42_usize.saturating_sub(title.chars().count());
    for word in question.content.split_whitespace() {
        if !title.is_empty() {
            title.push(' ');
            remaining = remaining.saturating_sub(1);
        }
        for ch in word.chars() {
            if remaining == 0 {
                title.push('…');
                return title;
            }
            title.push(ch);
            remaining -= 1;
        }
    }
    if title.is_empty() {
        return if question.attachments.is_empty() {
            "Untitled question"
        } else {
            "Image attachment"
        }
        .into();
    }
    title
}
