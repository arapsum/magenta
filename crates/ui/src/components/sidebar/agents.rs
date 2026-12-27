//! Small snapshots keep terminal repaint traffic out of the sidebar.
use super::*;
use crate::components::tabbable_button;
use gpui_kit::assets::IconName as Glyph;

#[derive(PartialEq, Eq)]
pub struct AgentRow {
    pub id: u64,
    pub name: String,
    pub suffix: String,
    pub folder: PathBuf,
    pub status: &'static str,
    pub attention: bool,
    pub busy: bool,
    pub unread: bool,
}

impl AgentRow {
    pub(super) fn render(&self, active: bool, view: Entity<SidebarView>, cx: &App) -> AnyElement {
        let id = self.id;
        let label = format!(
            "{} · {}{} · {}",
            self.name,
            self.folder.display(),
            self.suffix,
            self.status
        );
        let folder = self
            .folder
            .file_name()
            .unwrap_or(self.folder.as_os_str())
            .to_string_lossy();
        let (glyph, color) = if self.attention {
            (Glyph::CircleAlert, cx.theme().warning)
        } else if self.unread {
            (Glyph::MessageSquare, cx.theme().magenta)
        } else if self.busy {
            (Glyph::Loader, cx.theme().magenta)
        } else {
            (Glyph::Terminal, cx.theme().muted_foreground)
        };
        let button = Button::new(("sidebar-agent", id))
            .debug_selector(move || format!("sidebar-agent-{id}"))
            .ghost()
            .w_full()
            .h(ROW_HEIGHT)
            .px(px(8.))
            .rounded(ROW_RADIUS)
            .selected(active)
            .accessibility_label(label.clone())
            .tooltip(label)
            .when(active, |b| b.bg(cx.theme().tab_active))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(7.))
                    .w_full()
                    .min_w_0()
                    .child(Icon::new(glyph).size(px(14.)).text_color(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_ellipsis_start()
                            .text_size(px(13.))
                            .child(format!("{} · {folder}{}", self.name, self.suffix)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(color)
                            .text_size(px(11.))
                            .child(self.status),
                    ),
            )
            .on_click(move |_, _, cx| {
                view.update(cx, |_, cx| cx.emit(SidebarEvent::VisitAgent(id)));
            });
        tabbable_button(button, true).into_any_element()
    }
}
