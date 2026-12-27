//! Headings and fenced-code notes share the transcript's scroll owner.
//! Anchors come from the shaped block, never an estimated line count.
use super::*;
use crate::components::visual;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{
    Pixels,
    base::ElementExt as _,
    component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast},
};
use parking_lot::Mutex;

#[derive(Default, Clone)]
pub(super) struct Outline(Arc<Mutex<std::collections::BTreeMap<usize, Anchor>>>);

struct Anchor {
    title: gpui_kit::SharedString,
    top: Pixels,
}

impl Outline {
    pub(super) fn headings(&self) -> Vec<(usize, gpui_kit::SharedString)> {
        self.0
            .lock()
            .iter()
            .map(|(offset, anchor)| (*offset, anchor.title.clone()))
            .collect()
    }

    // The Markdown renderer supplies both the label and the real block
    // position. No second parser, text search or heading count limit.
    pub(super) fn add_headings(
        mut menu: PopupMenu,
        view: &Entity<ConversationView>,
        id: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, PopupMenu>,
    ) -> PopupMenu {
        let Some(rendered) = view.read(cx).messages.iter().find(|r| r.message.id == id) else {
            return menu;
        };
        let headings = rendered.outline.headings();
        if !headings.is_empty() {
            let target = view.clone();
            menu = menu.submenu("Jump to heading", window, cx, move |mut list, window, _| {
                list = list.scrollable(true).max_w(px(340.));
                for (offset, title) in &headings {
                    let offset = *offset;
                    list = list.item(PopupMenuItem::new(title.clone()).on_click(
                        window.listener_for(&target, move |view, _, window, cx| {
                            let Some(index) = view.messages.iter().position(|r| r.message.id == id)
                            else {
                                return;
                            };
                            let Some(item) = view.list_state.bounds_for_item(index) else {
                                return;
                            };
                            let Some(top) = view.messages[index]
                                .outline
                                .0
                                .lock()
                                .get(&offset)
                                .map(|entry| entry.top)
                            else {
                                return;
                            };
                            view.list_state.set_follow_mode(FollowMode::Normal);
                            view.list_state.scroll_to(gpui_kit::ListOffset {
                                item_ix: index,
                                offset_in_item: (top - item.top() - px(20.)).max(px(0.)),
                            });
                            // Let the submenu restore focus before dismissing Find.
                            cx.defer_in(window, |_, _, cx| {
                                cx.emit(ConversationViewEvent::JumpWithinPage);
                            });
                            cx.notify();
                        }),
                    ));
                }
                list
            });
        }
        menu
    }
}
#[derive(Clone, Debug)]
struct Heading {
    offset: usize,
    depth: u8,
}
impl MarkdownPlugin for Outline {
    fn name(&self) -> &'static str {
        "magenta-outline-heading"
    }
    fn is_block(&self) -> bool {
        true
    }
    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Heading(heading) = node else {
            return None;
        };
        let source = cx.node_source(node)?;
        if heading.children.is_empty() {
            return None;
        }
        let offset = cx.offset() + node.position()?.start.offset;
        Some(
            MarkdownNode::new(
                self.name(),
                Heading {
                    offset,
                    depth: heading.depth,
                },
            )
            .text(node.to_string())
            .markdown(source),
        )
    }
    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(heading) = node.data::<Heading>() else {
            return div().child(node.as_text().to_owned()).into_any_element();
        };
        let key = heading.offset;
        let positions = self.0.clone();
        let title = gpui_kit::SharedString::from(node.as_text().to_owned());
        div()
            .id(("reply-heading", key))
            .role(gpui_kit::Role::Heading)
            .aria_label(title.clone())
            .aria_level(usize::from(heading.depth))
            .debug_selector(move || format!("reply-heading-{key}"))
            .w_full()
            .mt(px(12.))
            .mb(px(4.))
            .font_semibold()
            .text_size(visual::heading_size(heading.depth, visual::body_size(cx)))
            .child(title.clone())
            .on_prepaint(move |b, _, _| {
                positions.lock().insert(
                    key,
                    Anchor {
                        title: title.clone(),
                        top: b.top(),
                    },
                );
            })
            .into_any_element()
    }
}

impl ConversationView {
    pub(crate) fn latest_answer(&self) -> Option<&str> {
        let last = &self.messages.last()?.message;
        (last.role == MessageRole::Assistant && last.status == MessageStatus::Complete)
            .then_some(last.content.as_str())
    }
}
