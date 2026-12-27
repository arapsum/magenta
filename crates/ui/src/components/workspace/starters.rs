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
                IconName::ArrowUpLeft,
                "Explain a concept",
                "Help me understand a concept. Ask me what I want to learn and what I already know.",
            ),
            (
                IconName::ArrowUpLeft,
                "Review a snippet",
                "Review the following code. Explain any problems and suggest a small fix.\n\n",
            ),
            (
                IconName::ArrowUpLeft,
                "Draft an email",
                "Help me draft an email. Ask about the audience and what the message should accomplish.",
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
    let drafting = composer.read(cx).has_draft(cx);
    let row = h_flex()
        .w_full()
        .justify_between()
        .min_h(px(78.))
        .flex_wrap()
        .items_center()
        .gap(px(10.));
    let contents = |icon, title: &'static str| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(Icon::new(icon).size(px(16.)).text_color(cx.theme().magenta))
            .child(div().text_size(px(16.)).child(title))
    };
    if drafting {
        // Reserve the same wrapped rows, without leaving invisible
        // controls in the accessibility tree or tab order.
        return row
            .invisible()
            .children(
                prompts.into_iter().map(|(icon, title, _)| {
                    div().h(px(34.)).px(px(12.)).child(contents(icon, title))
                }),
            )
            .child(div().size(px(32.)))
            .into_any_element();
    }
    let change_view = composer.clone();
    row.children(
        prompts
            .into_iter()
            .enumerate()
            .map(|(index, (icon, title, prompt))| {
                let composer = composer.clone();
                Button::new(("starter", index))
                    .ghost()
                    .accessibility_label(title)
                    .debug_selector(move || format!("prompt-starter-{index}"))
                    .tooltip(prompt)
                    .h(px(34.))
                    .px(px(11.))
                    .rounded(px(7.))
                    .text_color(cx.theme().secondary_foreground)
                    .child(contents(icon, title))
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
