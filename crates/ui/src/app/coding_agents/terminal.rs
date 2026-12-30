use super::*;
use gpui_kit::{ClipboardItem, Hsla, Keystroke, base::ElementExt as _, rgb};
use magenta_agents::terminal::{Color, Screen};

const HISTORY_HINT: &str = "Shift+Page Up and Shift+Page Down scroll terminal history";
const LINE: f32 = 18.;
const CELL: f32 = 8.25;

fn dimensions(size: Size<Pixels>) -> (u16, u16) {
    let rows = (2..=120)
        .rev()
        .find(|&r| px(f32::from(r) * LINE) <= size.height)
        .unwrap_or(2);
    let cols = (10..=300)
        .rev()
        .find(|&n| px(f32::from(n) * CELL) <= size.width)
        .unwrap_or(10);
    (rows, cols)
}

fn color(c: Color, default: Hsla) -> Hsla {
    let palette = [
        0x14_14_19, 0xdf_60_68, 0x79_cf_92, 0xec_c4_7d, 0x7c_a7_ff, 0xe9_92_ce, 0x61_cf_d6,
        0xdc_dc_e0, 0x88_88_93, 0xff_88_8a, 0x94_e6_ac, 0xff_dc_95, 0x9b_bc_ff, 0xf5_ad_e3,
        0x88_e5_ed, 0xff_ff_ff,
    ];
    let val = match c {
        Color::Default => return default,
        Color::Idx(i @ 0..=15) => palette[usize::from(i)],
        Color::Idx(i @ 16..=231) => {
            let i = u32::from(i - 16);
            let component = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
            component(i / 36) << 16 | component((i / 6) % 6) << 8 | component(i % 6)
        }
        Color::Idx(i) => u32::from(8 + (i - 232) * 10) * 0x01_01_01,
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
    };
    rgb(val).into()
}

fn line(screen: &Screen, row: u16, focused: bool) -> StyledText {
    let mut text = String::new();
    let mut styles = vec![];
    let cursor = screen.cursor_position();
    for col in 0..screen.size().1.get() {
        let Some(cell) = screen.cell(row, col) else {
            continue;
        };
        if cell.is_wide_continuation() {
            continue;
        }
        let start = text.len();
        if cell.has_contents() {
            text.push_str(cell.contents());
        } else {
            text.push(' ');
        }
        let mut fg = color(cell.fgcolor(), rgb(0xe5_e5_ea).into());
        let mut bg = color(cell.bgcolor(), rgb(0x12_12_16_u32).into());
        if cell.inverse()
            ^ (focused && !screen.hide_cursor() && screen.scrollback() == 0 && cursor == (row, col))
        {
            std::mem::swap(&mut fg, &mut bg);
        }
        let style = HighlightStyle {
            color: Some(fg),
            background_color: Some(bg),
            font_weight: cell.bold().then_some(FontWeight::BOLD),
            ..HighlightStyle::default()
        };
        styles.push((start..text.len(), style));
    }
    StyledText::new(SharedString::from(text)).with_highlights(styles)
}

// Terminal shortcuts such as Ctrl+P, Tab and Escape belong to the CLI.
// Intercept them before application actions only while this PTY has focus.
pub(super) fn key_handler(focus: FocusHandle, cx: &mut Context<'_, MainView>) -> Subscription {
    let target = cx.weak_entity();
    cx.intercept_keystrokes(move |event, window, cx| {
        if !focus.is_focused(window) {
            return;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.key != "v" {
            return;
        }
        _ = target.update(cx, |main, cx| {
            let desk = &mut main.coding_agents;
            if !desk.visible() {
                return;
            }
            let Some(session) = desk.current() else {
                return;
            };
            if session.chat_view()
                || session.surface_focus != focus
                || session.review.is_some()
                || session.confirm_end
            {
                return;
            }
            if session.page_history(key) {
                cx.stop_propagation();
                window.prevent_default();
                cx.notify();
                return;
            }
            if session.state == State::Exited {
                return;
            }
            if key.modifiers.alt && !key.modifiers.control && !key.modifiers.shift && key.key == "g"
            {
                main.switch_agent_view(window, cx);
            } else if key.modifiers.shift && key.key == "escape" {
                main.fold_agents(window, cx);
            } else if key.modifiers.control && key.key == "tab" {
                if key.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            } else {
                session.terminal_key(key, cx);
            }
            cx.stop_propagation();
            window.prevent_default();
            cx.notify();
        });
    })
}

impl Session {
    pub fn terminal_view(&self, window: &Window, cx: &Context<'_, MainView>) -> AnyElement {
        let screen = self.terminal.as_ref().expect("terminal session").screen();
        let view = cx.entity();
        let id = self.id;
        let dims = screen.size();
        let focus = self.surface_focus.clone();
        let focused = focus.is_focused(window) && self.state != State::Exited;
        let terminal = v_flex()
            .id(("agent-terminal", id))
            .key_context("AgentTerminal")
            .track_focus(&self.surface_focus)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .role(Role::Terminal)
            .debug_selector(|| "agent-terminal-screen".into())
            .aria_label("Interactive agent terminal")
            .when(window.is_a11y_active(), |terminal| {
                terminal.aria_label(format!("Interactive agent terminal\n{}", screen.contents()))
            })
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(13.))
            .line_height(px(LINE))
            .bg(rgb(0x12_12_16_u32))
            .on_mouse_down(MouseButton::Left, move |_, w, cx| focus.focus(w, cx))
            .on_scroll(cx.listener(|main, event: &gpui_kit::ScrollEvent, _, cx| {
                if let Some(s) = main.coding_agents.current()
                    && let Some(parser) = &mut s.terminal
                {
                    let up = event.delta.pixel_delta(px(LINE)).y > px(0.);
                    let pos = parser.screen().scrollback();
                    parser.screen_mut().set_scrollback(if up {
                        pos + 3
                    } else {
                        pos.saturating_sub(3)
                    });
                    cx.notify();
                }
            }))
            .children((0..dims.0.get()).map(|r| {
                div()
                    .flex_none()
                    .h(px(LINE))
                    .whitespace_nowrap()
                    .child(line(screen, r, focused))
            }))
            .on_prepaint(move |bounds, _, cx| {
                let (rows, cols) = dimensions(bounds.size);
                if (rows, cols) != (dims.0.get(), dims.1.get()) {
                    view.update(cx, |main, cx| {
                        if let Some(s) = main.coding_agents.current()
                            && s.id == id
                            && s.state != State::Exited
                            && s.send(Command::Resize { rows, cols })
                            && let Some(parser) = &mut s.terminal
                        {
                            parser.set_size(rows.try_into().unwrap(), cols.try_into().unwrap());
                            cx.notify();
                        }
                    });
                }
            });

        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .p(px(8.))
                    .bg(rgb(0x12_12_16_u32))
                    .flex_1()
                    .min_h_0()
                    .child(terminal),
            )
            .child(self.terminal_controls(dims.0.get(), dims.1.get(), focused, cx))
            .into_any_element()
    }

    pub(super) fn copy_draft(&self) -> AnyElement {
        let input = self.input.clone();
        let button = Button::new("terminal-draft")
            .small()
            .outline()
            .label("Copy draft")
            .accessibility_id("terminal-draft")
            .accessibility_label("Copy draft")
            .debug_selector(|| "terminal-draft".into())
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    input.read(cx).value().to_string(),
                ));
            });
        tabbable_button(button, true)
            .with_focus(Some(&self.recovery_focus))
            .into_any_element()
    }

    fn terminal_controls(
        &self,
        rows: u16,
        cols: u16,
        focused: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let has_draft = !self.input.read(cx).value().is_empty();
        let mode = if focused {
            "Direct input"
        } else {
            "Click terminal to type"
        };
        let hint = if self.state == State::Exited {
            "Process ended".to_owned()
        } else if cols < 68 {
            format!("{mode}\nCtrl+Tab controls · Shift+Esc hide")
        } else {
            format!("{mode}  ·  {cols} × {rows}  ·  Ctrl+Tab for controls  ·  Shift+Esc to hide")
        };
        h_flex()
            .flex_none()
            .flex_wrap()
            .px(px(10.))
            .py(px(4.))
            .gap(px(6.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .min_w_0()
                    .id("agent-terminal-keys")
                    .debug_selector(move || {
                        if focused {
                            "agent-direct-input".into()
                        } else {
                            "agent-indirect-input".into()
                        }
                    })
                    .role(Role::Note)
                    .aria_label(hint.clone())
                    .aria_description(HISTORY_HINT)
                    .tooltip(|window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(HISTORY_HINT).build(window, cx)
                    })
                    .child(hint),
            )
            .when(has_draft, |row| row.child(self.copy_draft()))
            .child(render::button(
                "terminal-copy",
                "Copy screen",
                false,
                true,
                cx,
                |main, _, cx| {
                    if let Some(parser) = main
                        .coding_agents
                        .session()
                        .and_then(|s| s.terminal.as_ref())
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            parser.screen().contents(),
                        ));
                    }
                },
            ))
            .into_any_element()
    }

    // Leave plain paging and full-screen programs' keys with the PTY.
    // Consume both ends of history even when the offset is already clamped.
    fn page_history(&mut self, key: &Keystroke) -> bool {
        let mods = key.modifiers;
        if !mods.shift || mods.control || mods.alt || mods.platform {
            return false;
        }
        let Some(parser) = self.terminal.as_mut() else {
            return false;
        };
        let screen = parser.screen_mut();
        if screen.alternate_screen() {
            return false;
        }
        let page = usize::from(screen.size().0.get().saturating_sub(1).max(1));
        let offset = screen.scrollback();
        let position = match key.key.as_str() {
            "pageup" => offset + page,
            "pagedown" => offset.saturating_sub(page),
            _ => return false,
        };
        screen.set_scrollback(position);
        true
    }

    fn terminal_key(&mut self, key: &Keystroke, cx: &App) {
        let Some(parser) = &mut self.terminal else {
            return;
        };
        let modifiers = key.modifiers;
        let bytes = if (modifiers.platform || (modifiers.control && modifiers.shift))
            && key.key == "v"
        {
            let Some(text) = cx.read_from_clipboard().and_then(|data| data.text()) else {
                return;
            };
            if text.contains('\x1b')
                || (!parser.screen().bracketed_paste() && text.contains(['\n', '\r']))
            {
                self.notice = Some("Paste one line at a time when bracketed paste is unavailable.");
                return;
            }
            if parser.screen().bracketed_paste() {
                format!("\x1b[200~{text}\x1b[201~").into_bytes()
            } else {
                text.into_bytes()
            }
        } else {
            key_bytes(key, parser.screen().application_cursor())
        };
        if !bytes.is_empty() {
            parser.screen_mut().set_scrollback(0);
            self.send(Command::Keys(bytes));
        }
    }
}

fn key_bytes(key: &Keystroke, app: bool) -> Vec<u8> {
    let mods = key.modifiers;
    let arrow = if app { "\x1bO" } else { "\x1b[" };
    let mut data = match key.key.as_str() {
        "enter" | "return" => "\r",
        "escape" => "\x1b",
        "backspace" => "\x7f",
        "tab" if mods.shift => "\x1b[Z",
        "tab" => "\t",
        "space" => " ",
        "insert" => "\x1b[2~",
        "f1" => "\x1bOP",
        "f2" => "\x1bOQ",
        "f3" => "\x1bOR",
        "f4" => "\x1bOS",
        "f5" => "\x1b[15~",
        "f6" => "\x1b[17~",
        "f7" => "\x1b[18~",
        "f8" => "\x1b[19~",
        "f9" => "\x1b[20~",
        "f10" => "\x1b[21~",
        "f11" => "\x1b[23~",
        "f12" => "\x1b[24~",
        "delete" => "\x1b[3~",
        "pageup" => "\x1b[5~",
        "pagedown" => "\x1b[6~",
        "up" | "down" | "left" | "right" | "home" | "end" => {
            let suffix = match key.key.as_str() {
                "up" => "A",
                "down" => "B",
                "right" => "C",
                "left" => "D",
                "home" => "H",
                _ => "F",
            };
            return format!("{arrow}{suffix}").into_bytes();
        }
        k if mods.control && k.len() == 1 => return vec![k.as_bytes()[0] & 0x1f],
        _ if mods.platform => return vec![],
        k => key
            .key_char
            .as_deref()
            .unwrap_or_else(|| if k.chars().count() == 1 { k } else { "" }),
    }
    .as_bytes()
    .to_vec();
    if mods.alt {
        data.insert(0, 27);
    }
    data
}
