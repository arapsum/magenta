use super::*;
use gpui_kit::assets::IconName;

pub(super) fn render(
    mode: &ConversationMode,
    composer: &Entity<PromptComposer>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let prompts = if *mode == ConversationMode::Agent {
        [
            (
                IconName::FolderOpen,
                "Explore project",
                "Explore this project and explain its structure, main entry points, and how the pieces fit together.",
            ),
            (
                IconName::GitBranch,
                "Review changes",
                "Review the changes in this project. Look for bugs, edge cases, and anything that needs a closer look.",
            ),
            (
                IconName::Search,
                "Investigate issue",
                "Help me investigate an issue in this project. Ask me what is going wrong before you start.",
            ),
        ]
    } else {
        [
            (
                IconName::Lightbulb,
                "Explore an idea",
                "Help me explore an idea. Start by asking what I have in mind.",
            ),
            (
                IconName::BookOpen,
                "Learn something",
                "Help me understand a concept. Ask me what I want to learn and what I already know.",
            ),
            (
                IconName::ListTodo,
                "Make a plan",
                "Help me make a practical plan. Ask me about my goal and any constraints first.",
            ),
        ]
    };

    let drafting = composer.read(cx).has_draft(cx);
    h_flex()
        .w_full()
        .justify_center()
        // Keep the composer steady when suggestions disappear on the first keystroke.
        .when(drafting, gpui_kit::Styled::invisible)
        .flex_wrap()
        .items_center()
        .gap(px(10.))
        .children(
            prompts
                .into_iter()
                .enumerate()
                .map(|(index, (icon, title, prompt))| {
                    let composer = composer.clone();
                    Button::new(("starter", index))
                        .ghost()
                        .accessibility_label(title)
                        .debug_selector(move || format!("prompt-starter-{index}"))
                        .disabled(drafting)
                        .tooltip(prompt)
                        .h(px(34.))
                        .px(px(11.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .text_color(cx.theme().secondary_foreground)
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Icon::new(icon)
                                        .size(px(15.))
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .child(div().text_size(px(13.)).child(title)),
                        )
                        .on_click(move |_, window, cx| {
                            composer.update(cx, |composer, cx| {
                                if !composer.has_draft(cx) {
                                    composer.prepare_continuation(prompt, window, cx);
                                }
                            });
                        })
                }),
        )
        .into_any_element()
}
