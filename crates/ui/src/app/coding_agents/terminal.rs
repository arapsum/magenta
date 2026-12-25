use super::*;
use gpui_kit::{ClipboardItem, Hsla, Keystroke, base::ElementExt as _, rgb};
use magenta_agents::terminal::{Color, Screen};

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
        0x141419, 0xdf6068, 0x79cf92, 0xecc47d, 0x7ca7ff, 0xe992ce, 0x61cfd6, 0xdcdce0, 0x888893,
        0xff888a, 0x94e6ac, 0xffdc95, 0x9bbcff, 0xf5ade3, 0x88e5ed, 0xffffff,
    ];
    let val = match c {
        Color::Default => return default,
        Color::Idx(i @ 0..=15) => palette[usize::from(i)],
        Color::Idx(i @ 16..=231) => {
            let i = u32::from(i - 16);
            let component = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
            component(i / 36) << 16 | component((i / 6) % 6) << 8 | component(i % 6)
        }
        Color::Idx(i) => u32::from(8 + (i - 232) * 10) * 0x010101,
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
    };
    rgb(val).into()
}

fn line(screen: &Screen, row: u16) -> StyledText {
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
        let mut fg = color(cell.fgcolor(), rgb(0xe5e5ea).into());
        let mut bg = color(cell.bgcolor(), rgb(0x121216).into());
        if cell.inverse()
            ^ (!screen.hide_cursor() && screen.scrollback() == 0 && cursor == (row, col))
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

impl Session {
    pub fn terminal_view(&self, _viewport: Size<Pixels>, cx: &Context<'_, MainView>) -> AnyElement {
        let screen = self.terminal.as_ref().expect("terminal session").screen();
        let view = cx.entity();
        let id = self.id;
        let dims = screen.size();
        let focus = self.terminal_focus.clone();
        let terminal = v_flex()
            .id(("agent-terminal", id))
            .key_context("AgentTerminal")
            .track_focus(&self.terminal_focus)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .aria_label("Interactive agent terminal")
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(13.))
            .line_height(px(LINE))
            .bg(rgb(0x121216))
            .on_mouse_down(MouseButton::Left, move |_, w, cx| focus.focus(w, cx))
            .on_key_down(cx.listener(|main, event: &gpui_kit::KeyDownEvent, w, cx| {
                if let Some(s) = main.coding_agents.current()
                    && s.terminal_focus.is_focused(w)
                {
                    s.terminal_key(&event.keystroke, cx);
                    cx.stop_propagation();
                    w.prevent_default();
                    cx.notify();
                }
            }))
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
                    .child(line(screen, r))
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
        let has_draft = !self.input.read(cx).value().is_empty();
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .p(px(8.))
                    .bg(rgb(0x121216))
                    .flex_1()
                    .min_h_0()
                    .child(terminal),
            )
            .child(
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
                            .child(format!("{} × {}", dims.1, dims.0)),
                    )
                    .when(has_draft, |row| {
                        row.child(render::button(
                            "terminal-draft",
                            "Copy draft",
                            false,
                            true,
                            cx,
                            |main, _, cx| {
                                if let Some(s) = main.coding_agents.session() {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        s.input.read(cx).value().to_string(),
                                    ));
                                }
                            },
                        ))
                    })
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
                    )),
            )
            .into_any_element()
    }

    fn terminal_key(&mut self, key: &Keystroke, cx: &mut App) {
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
            .unwrap_or(if k.chars().count() == 1 { k } else { "" }),
    }
    .as_bytes()
    .to_vec();
    if mods.alt {
        data.insert(0, 27);
    }
    data
}
