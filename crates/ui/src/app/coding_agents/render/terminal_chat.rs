//! Two presentations of one PTY. The text view reads the emulator's current
//! screen. It never guesses turn boundaries or replays keys into a new process.
use super::*;
use crate::components::visual::{self, SurfaceLevel, surface};

const SHORTCUT: &str = if cfg!(target_os = "macos") {
    "⌥G"
} else {
    "Alt+G"
};

impl Session {
    pub(super) fn view_switch(&self, separate: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let bar = h_flex()
            .flex_none()
            .gap(px(4.))
            .px(px(12.))
            .py(px(3.))
            .when(separate, |row| {
                row.border_b_1().border_color(cx.theme().border)
            });
        let mut switch = h_flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(8.))
            .bg(surface(SurfaceLevel::Recessed, cx))
            .shadow(visual::well_shadow(cx));
        for (chat, id, name, glyph) in [
            (true, "agent-show-chat", "Chat", Glyph::MessageSquare),
            (false, "agent-show-terminal", "Terminal", Glyph::Terminal),
        ] {
            let selected = self.chat_view() == chat;
            let tab = Button::new(id)
                .debug_selector(move || id.into())
                .small()
                .ghost()
                .selected(selected)
                .icon(Icon::new(glyph).size(px(14.)))
                .label(name)
                .accessibility_label(format!("{name} view"))
                .tooltip(format!("Switch view · {SHORTCUT}"))
                .when(selected, |b| {
                    b.bg(cx.theme().tab_active)
                        .text_color(cx.theme().foreground)
                        .shadow(visual::elevation(visual::Elevation::Control, cx))
                })
                .when(!selected, |b| {
                    b.on_click(cx.listener(|main, _, w, cx| main.switch_agent_view(w, cx)))
                });
            switch = switch.child(tabbable_button(tab, !selected));
        }
        bar.child(switch)
            .when(separate, |bar| bar.child(div().flex_1()))
            .child(hint(SHORTCUT, cx))
            .into_any_element()
    }

    pub(super) fn terminal_chat(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let text = self
            .terminal
            .as_ref()
            .map(|p| p.screen().contents())
            .unwrap_or_default();
        let text = SharedString::from(text);
        v_flex()
            .id(("terminal-chat", self.id))
            .role(Role::Group)
            .aria_label(text.clone())
            .debug_selector(|| "terminal-chat".into())
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .gap(px(10.))
            .child(hint("Live terminal output", cx))
            .child(div().text_size(px(14.)).line_height(px(22.)).child(text))
            .into_any_element()
    }

    pub(in crate::app::coding_agents) fn submit_terminal(&mut self, w: &mut Window, cx: &mut App) {
        if !self.chat_view() || self.state != State::Ready {
            return;
        }
        let Some(parser) = self.terminal.as_mut() else {
            return;
        };
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return;
        }
        // Protect the PTY against terminal control sequences in a pasted draft.
        // Without bracketed paste a newline could run multiple separate commands.
        if text.chars().any(|c| c.is_control() && c != '\n')
            || (!parser.screen().bracketed_paste() && text.contains('\n'))
        {
            self.notice = Some("Use plain text and send one line at a time for this terminal.");
            return;
        }
        let bytes = if parser.screen().bracketed_paste() {
            format!("\x1b[200~{text}\x1b[201~\r").into_bytes()
        } else {
            format!("{text}\r").into_bytes()
        };
        parser.screen_mut().set_scrollback(0);
        if self.send(Command::Keys(bytes)) {
            self.notice = None;
            self.input
                .update(cx, |input, cx| input.set_value("", w, cx));
            self.scroll.scroll_to_bottom();
            self.focus(w, cx);
        }
    }
}

impl MainView {
    pub(in crate::app::coding_agents) fn switch_agent_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.coding_agents.visible() {
            return;
        }
        let Some(s) = self.coding_agents.current() else {
            return;
        };
        if s.confirm_end || s.review.is_some() || s.state == State::Exited {
            return;
        }
        let Some(parser) = s.terminal.as_mut() else {
            return;
        };
        parser.screen_mut().set_scrollback(0);
        s.toggle_view();
        s.focus(window, cx);
        cx.notify();
    }
}
