use super::*;
use crate::components::prompt_input::StarterSet;
use gpui_kit::assets::IconName;

const fn suggestions(
    mode: &ConversationMode,
    alternate: StarterSet,
) -> [(IconName, &'static str, &'static str); 3] {
    match (mode, alternate) {
        (ConversationMode::Agent, StarterSet::Second) => [
            (
                IconName::Network,
                "Trace a feature",
                "Ask which feature I want to trace, then follow it through the project and explain how the pieces connect.",
            ),
            (
                IconName::FlaskConical,
                "Find test gaps",
                "Review this project’s tests and suggest three missing cases. Tell me which behavior each case protects.",
            ),
            (
                IconName::BookMarked,
                "Write a guide",
                "Draft a setup guide based on this project’s files. Flag any steps you cannot verify.",
            ),
        ],
        (ConversationMode::Chat, StarterSet::Second) => [
            (
                IconName::PenLine,
                "Improve writing",
                "Ask me for a draft and its audience. Help me make it clearer while keeping my voice.",
            ),
            (
                IconName::Scale,
                "Compare options",
                "Help me choose between options. Ask which ones I’m considering and what matters most to me.",
            ),
            (
                IconName::ScanText,
                "Summarize text",
                "Ask for the text, then summarize its main point, supporting evidence and open questions.",
            ),
        ],
        (ConversationMode::Agent, StarterSet::First) => [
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
        ],
        (ConversationMode::Chat, StarterSet::First) => [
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
        ],
    }
}

pub(super) fn render(
    mode: &ConversationMode,
    composer: &Entity<PromptComposer>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let prompts = suggestions(mode, composer.read(cx).starters);
    let change_view = composer.clone();
    let colors = [cx.theme().yellow, cx.theme().blue, cx.theme().magenta];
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
                                .child(Icon::new(icon).size(px(16.)).text_color(colors[index]))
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
        .child(
            Button::new("cycle-starters")
                .debug_selector(|| "cycle-starters".into())
                .ghost()
                .size(px(32.))
                .p_0()
                .rounded(px(7.))
                .disabled(drafting)
                .icon(IconName::RefreshCw)
                .text_color(cx.theme().muted_foreground)
                .accessibility_label("Show other suggestions")
                .tooltip("Show other suggestions")
                .on_click(move |_, _, cx| {
                    change_view.update(cx, |composer, cx| {
                        if !composer.has_draft(cx) {
                            composer.starters = match composer.starters {
                                StarterSet::First => StarterSet::Second,
                                StarterSet::Second => StarterSet::First,
                            };
                            cx.notify();
                        }
                    });
                }),
        )
        .into_any_element()
}
