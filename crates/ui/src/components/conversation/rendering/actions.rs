use super::*;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::{Anchor, SharedString};

fn more_button(id: MessageId, kind: &'static str, label: &'static str) -> Button {
    Button::new((kind, id.0))
        .debug_selector(move || format!("{kind}-{}", id.0))
        .accessibility_id(format!("{kind}-{}", id.0))
        .accessibility_label(label)
        .tooltip(label)
        .ghost()
        .small()
        .icon(IconName::Ellipsis)
}

// Let the popup return focus before an action opens a dialog or switches tabs.
impl ConversationView {
    pub(super) fn question_menu(
        id: MessageId,
        text: SharedString,
        view: &Entity<Self>,
    ) -> impl IntoElement {
        let view = view.clone();
        more_button(id, "question-actions", "More question actions").dropdown_menu_with_anchor(
            Anchor::TopRight,
            move |menu, window, _| {
                let prompt = text.clone();
                let template = text.clone();
                menu.item(
                    PopupMenuItem::new("Reuse prompt in new tab")
                        .icon(Icon::new(Glyph::MessageSquarePlus))
                        .on_click(window.listener_for(&view, move |_, _, window, cx| {
                            let action = ConversationViewEvent::ReusePrompt(prompt.to_string());
                            cx.defer_in(window, move |_, _, cx| cx.emit(action));
                        })),
                )
                .item(
                    PopupMenuItem::new("Save to prompt library")
                        .icon(Icon::new(Glyph::BookmarkPlus))
                        .on_click(window.listener_for(&view, move |_, _, window, cx| {
                            let action = ConversationViewEvent::SavePrompt(template.to_string());
                            cx.defer_in(window, move |_, _, cx| cx.emit(action));
                        })),
                )
            },
        )
    }

    pub(super) fn reply_menu(rendered: &RenderedMessage, view: &Entity<Self>) -> AnyElement {
        let message = &rendered.message;
        let id = message.id;
        let chat = message.conversation_id;
        let complete = message.status == MessageStatus::Complete;
        let sequence = rendered
            .sequence
            .filter(|_| !message.content.trim().is_empty());
        let regenerate = if message.status == MessageStatus::Failed {
            "Retry response"
        } else {
            "Regenerate response"
        };
        let view = view.clone();
        let button = more_button(id, "reply-actions", "More reply actions");
        if !complete && sequence.is_none() {
            return Button::new(("regenerate-message", id.0))
                .ghost()
                .small()
                .icon(IconName::Redo2)
                .tooltip(regenerate)
                .accessibility_label(regenerate)
                .on_click(move |_, _, cx| {
                    view.update(cx, |view, cx| view.request_regenerate(id, cx));
                })
                .into_any_element();
        }
        button
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |mut menu, window, cx| {
                if let Some(sequence) = sequence {
                    menu = menu.item(
                        PopupMenuItem::new("Create note")
                            .icon(IconName::FileText)
                            .on_click(window.listener_for(&view, move |_, _, window, cx| {
                                let action =
                                    ConversationViewEvent::CreateNote(magenta_core::NoteSource {
                                        conversation_id: chat,
                                        message_id: id,
                                        message_sequence: sequence,
                                    });
                                cx.defer_in(window, move |_, _, cx| cx.emit(action));
                            })),
                    );
                }
                if complete {
                    menu = outline::Outline::add_headings(menu, &view, id, window, cx);
                    menu = menu.item(
                        PopupMenuItem::new("Branch in new chat")
                            .icon(Icon::new(Glyph::GitBranch))
                            .on_click(window.listener_for(&view, move |_, _, window, cx| {
                                let action = ConversationViewEvent::Branch(chat, id);
                                cx.defer_in(window, move |_, _, cx| cx.emit(action));
                            })),
                    );
                }
                menu.separator().item(
                    PopupMenuItem::new(regenerate)
                        .icon(IconName::Redo2)
                        .on_click(window.listener_for(&view, move |view, _, _, cx| {
                            view.request_regenerate(id, cx);
                        })),
                )
            })
            .into_any_element()
    }
}
