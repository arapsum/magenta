use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::Arc,
};

use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    clipboard::Clipboard,
    h_flex,
    scroll::ScrollableElement as _,
    text::{
        MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView, TextViewState, TextViewStyle,
        markdown_ast,
    },
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px, rems,
};

use super::{
    conversation::ConversationView,
    inline_code::MarkdownInlineCodePlugin,
    math::{MarkdownMathPlugin, MathCache},
    motion, visual,
};

/// Keep parsed text and any rendered formulas with the turn or passage.
/// A provider-supplied image must never make a request on this user's behalf.
pub struct MessageMarkdown {
    markdown: Entity<TextViewState>,
    math: Arc<MathCache>,
}

impl MessageMarkdown {
    pub(crate) fn new(text: &str, cx: &mut App) -> Self {
        let source = super::markdown::normalize_for_text_view(text);
        Self {
            markdown: cx.new(|cx| TextViewState::markdown(&source, cx)),
            math: Arc::new(MathCache::default()),
        }
    }

    pub(crate) fn append(&self, text: &str, cx: &mut App) {
        self.markdown.update(cx, |view, cx| view.push_str(text, cx));
    }

    pub(crate) fn finish(&self, text: &str, cx: &mut App) {
        let source = super::markdown::normalize_for_text_view(text);
        self.markdown
            .update(cx, |view, cx| view.set_text(&source, cx));
    }

    pub(crate) fn render(&self, cx: &App) -> TextView {
        let id = self.markdown.entity_id().as_u64();
        TextView::new(&self.markdown)
            .image_source(|_| super::markdown::IMAGE_PLACEHOLDER.into())
            .selectable(true)
            .selection_format(gpui_kit::component::text::SelectionFormat::Source)
            .plugin(MarkdownMathPlugin::new(self.math.clone()))
            .plugin(MarkdownInlineCodePlugin)
            .style(conversation_text_style(cx))
            .blockquote_style(visual::quote_style(cx))
            .w_full()
            .text_size(px(14.))
            .line_height(px(22.))
            .code_block_actions(move |block, _, _| {
                let offset = block.span.map_or(0, |span| span.start as u64);
                Clipboard::new(("temporary-copy-code", id.wrapping_add(offset)))
                    .value(block.code())
                    .tooltip("Copy code")
            })
    }
}

const ORDERED_LIST_PLUGIN: &str = "magenta-premium-ordered-list";
const CODE_BLOCK_PLUGIN: &str = "magenta-premium-code-block";
const STEP_HEADING_PLUGIN: &str = "magenta-premium-step-heading";

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PremiumStepHeadingPlugin;

#[derive(Clone, Debug)]
struct StepHeadingData {
    number: usize,
    title: String,
}

impl MarkdownPlugin for PremiumStepHeadingPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        STEP_HEADING_PLUGIN
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Heading(heading) = node else {
            return None;
        };
        if !(2..=4).contains(&heading.depth) {
            return None;
        }

        let source = cx.node_source(node)?;
        let heading = source
            .trim()
            .trim_start_matches('#')
            .trim()
            .trim_end_matches('#')
            .trim();
        let (number, title) = parse_step_heading(heading)?;

        Some(
            MarkdownNode::new(
                STEP_HEADING_PLUGIN,
                StepHeadingData {
                    number,
                    title: title.to_owned(),
                },
            )
            .text(heading)
            .markdown(source),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(heading) = node.data::<StepHeadingData>() else {
            return div().child(node.as_text().to_owned()).into_any_element();
        };
        div()
            .w_full()
            .mt(px(12.))
            .mb(px(4.))
            .font_semibold()
            .text_size(visual::heading_size(3, visual::body_size(cx)))
            .line_height(visual::body_leading(cx) + px(2.))
            .text_color(cx.theme().foreground)
            .child(format!("{}. {}", heading.number, heading.title))
            .into_any_element()
    }
}

#[derive(Clone)]
pub(super) struct PremiumOrderedListPlugin {
    math_cache: Arc<MathCache>,
}

impl PremiumOrderedListPlugin {
    pub(super) const fn new(math_cache: Arc<MathCache>) -> Self {
        Self { math_cache }
    }
}

#[derive(Clone, Debug)]
struct OrderedListData {
    items: Vec<String>,
    source: String,
}

impl MarkdownPlugin for PremiumOrderedListPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        ORDERED_LIST_PLUGIN
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::List(list) = node else {
            return None;
        };
        // Keep fenced children in the original tree. Extracting their
        // Markdown loses the list-relative indent of the opening marker
        // and changes the copied bytes and fold offset.
        if !list.ordered
            || list.children.iter().any(|child| {
                matches!(child, markdown_ast::Node::ListItem(item)
                if item.children.iter().any(|node| matches!(node, markdown_ast::Node::Code(_))))
            })
        {
            return None;
        }

        let items = list
            .children
            .iter()
            .filter_map(|node| {
                let markdown_ast::Node::ListItem(item) = node else {
                    return None;
                };
                let body = item
                    .children
                    .iter()
                    .filter_map(|child| cx.node_source(child))
                    .collect::<Vec<_>>()
                    .join("\n\n");
                (!body.trim().is_empty()).then_some(body)
            })
            .collect::<Vec<_>>();
        if items.is_empty() {
            return None;
        }

        let source = cx.node_source(node).unwrap_or_default().to_owned();
        Some(
            MarkdownNode::new(
                ORDERED_LIST_PLUGIN,
                OrderedListData {
                    items,
                    source: source.clone(),
                },
            )
            .text(source.clone())
            .markdown(source),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(list) = node.data::<OrderedListData>() else {
            return div().child(node.as_text().to_owned()).into_any_element();
        };

        let mut content = v_flex().w_full().gap(visual::CONTROL_GAP).pb(rems(0.55));
        for (index, item) in list.items.iter().enumerate() {
            let id = content_id(&list.source, index);
            let text = TextView::markdown(("premium-list-item", id), item.clone())
                .image_source(|_| super::markdown::IMAGE_PLACEHOLDER.into())
                .selectable(true)
                .plugin(MarkdownMathPlugin::new(self.math_cache.clone()))
                .plugin(MarkdownInlineCodePlugin)
                .style(conversation_text_style(cx))
                .blockquote_style(visual::quote_style(cx))
                .w_full()
                .text_size(visual::body_size(cx))
                .line_height(visual::body_leading(cx));
            content = content.child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .w(visual::body_size(cx) + px(6.))
                            .text_right()
                            .font_medium()
                            .text_size(cx.theme().font_size)
                            .line_height(visual::body_leading(cx))
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{}.", index + 1)),
                    )
                    .child(div().min_w_0().flex_1().child(text)),
            );
        }
        content.into_any_element()
    }
}

pub(super) struct PremiumCodeBlockPlugin {
    view: gpui_kit::WeakEntity<ConversationView>,
    message: magenta_core::MessageId,
}

impl PremiumCodeBlockPlugin {
    pub(super) fn new(view: &Entity<ConversationView>, message: magenta_core::MessageId) -> Self {
        Self {
            view: view.downgrade(),
            message,
        }
    }
}

#[derive(Clone, Debug)]
struct CodeBlockData {
    offset: usize,
    content_id: u64,
    lines: usize,
    language: String,
    code: gpui_kit::SharedString,
}

const CODE_RADIUS: f32 = 10.;
const HEADER_RADIUS: f32 = CODE_RADIUS - 1.;

impl MarkdownPlugin for PremiumCodeBlockPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        CODE_BLOCK_PLUGIN
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Code(code) = node else {
            return None;
        };
        let source = cx.node_source(node).unwrap_or_default();
        let offset = cx.offset() + node.position().map_or(0, |p| p.start.offset);
        let text = gpui_kit::SharedString::from(code.value.clone());
        let language = code.lang.clone().unwrap_or_else(|| "text".to_owned());
        Some(
            MarkdownNode::new(
                CODE_BLOCK_PLUGIN,
                CodeBlockData {
                    offset,
                    content_id: content_id(source, offset),
                    lines: text.lines().count(),
                    language,
                    code: text.clone(),
                },
            )
            .text(text)
            .markdown(source.to_owned()),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(block) = node.data::<CodeBlockData>() else {
            return div().child(node.as_text().to_owned()).into_any_element();
        };
        let id = block.content_id.wrapping_add(self.message.0);
        let key = (self.message, block.offset);
        let folded = self
            .view
            .upgrade()
            .is_some_and(|view| view.read(cx).code_is_folded(key));
        let code_style = TextViewStyle {
            paragraph_gap: rems(0.),
            code_block: gpui_kit::StyleRefinement::default()
                .p(px(12.))
                .rounded(px(0.))
                .border_0()
                .bg(cx.theme().transparent),
            is_dark: cx.theme().is_dark(),
            ..Default::default()
        };
        v_flex()
            .w_full()
            .mb(rems(0.35))
            .overflow_hidden()
            .rounded(px(CODE_RADIUS))
            .border_1()
            .border_color(cx.theme().border)
            .bg(visual::surface(visual::SurfaceLevel::Editor, cx))
            .child(render_code_header(self, block, id, folded, window, cx))
            .when(!folded, |column| {
                let fenced = fenced_markdown(&block.language, &block.code);
                let offset = block.offset;
                column.child(
                    div()
                        .id(("reply-code", id))
                        .debug_selector(move || format!("code-body-{offset}"))
                        .w_full()
                        .min_w_0()
                        .overflow_x_scrollbar()
                        .child(
                            TextView::markdown(("premium-code-body", id), fenced)
                                .selectable(true)
                                // The surrounding header already labels the language and owns Copy.
                                .code_block_actions(|_, _, _| div())
                                .style(code_style)
                                .w_full()
                                .text_size(cx.theme().mono_font_size)
                                .line_height((cx.theme().mono_font_size * 1.55).round()),
                        ),
                )
            })
            .into_any_element()
    }
}

fn render_code_header(
    plugin: &PremiumCodeBlockPlugin,
    block: &CodeBlockData,
    id: u64,
    folded: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let copy = code_copy_button(block, id, window, cx);
    let lines = block.lines;
    let offset = block.offset;
    let key = (plugin.message, offset);
    let view = plugin.view.clone();
    let (language_icon, is_branded_icon) = language_icon(&block.language);
    h_flex()
        .h(px(34.))
        .rounded_t(px(HEADER_RADIUS))
        .when(folded, |header| header.rounded_b(px(HEADER_RADIUS)))
        .bg(visual::surface(visual::SurfaceLevel::Raised, cx))
        .flex_none()
        .items_center()
        .justify_between()
        .px(px(12.))
        .when(!folded, |header| {
            header.border_b_1().border_color(cx.theme().border)
        })
        .child(
            h_flex()
                .min_w_0()
                .items_center()
                .gap(px(7.))
                .when(lines >= 8, |row| {
                    let (icon, label) = if folded {
                        (gpui_kit::component::IconName::ChevronRight, "Expand code")
                    } else {
                        (gpui_kit::component::IconName::ChevronDown, "Fold code")
                    };
                    let toggle = Button::new(("fold-code", id))
                        .debug_selector(move || format!("fold-code-{offset}"))
                        .ghost()
                        .xsmall()
                        .size(px(22.))
                        .p_0()
                        .icon(icon)
                        .tooltip(label)
                        .accessibility_label(format!("{label}, {lines} lines"))
                        .on_click(move |_, _, cx| {
                            _ = view.update(cx, |view, cx| view.toggle_code(key, cx));
                        });
                    row.child(crate::components::tabbable_button(toggle, true))
                })
                .text_color(cx.theme().muted_foreground)
                .child(
                    super::language_art::language_art(language_icon, cx).unwrap_or_else(|| {
                        Icon::empty()
                            .path(language_icon)
                            .small()
                            .when(!is_branded_icon, |icon| icon.text_color(cx.theme().primary))
                            .into_any_element()
                    }),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().secondary_foreground)
                        .font_semibold()
                        .min_w_0()
                        .truncate()
                        .child(display_language(&block.language)),
                )
                .when(lines > 1, |row| {
                    row.child(
                        div()
                            .text_size(px(11.))
                            .flex_none()
                            .child(format!("·  {lines} lines")),
                    )
                }),
        )
        .child(copy)
        .into_any_element()
}

// Keep the entire labelled control clickable. The keyed task belongs to this
// block, so copying again restarts the timeout and unmounting cancels it.
fn code_copy_button(
    block: &CodeBlockData,
    id: u64,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let feedback =
        window.use_keyed_state(("code-feedback", id), cx, |_, _| None::<gpui_kit::Task<()>>);
    let copied = feedback.read(cx).is_some();
    let phase = motion::phase(
        (("copy-block", id), "confirmation"),
        copied,
        motion::CONFIRMATION,
        window,
        cx,
    );
    let offset = block.offset;
    let code = block.code.clone();
    let label = if copied { "Copied" } else { "Copy" };
    let icon = if copied {
        gpui_kit::component::IconName::Check
    } else {
        gpui_kit::component::IconName::Copy
    };
    let button = Button::new(("copy-premium-code", id))
        .debug_selector(move || format!("copy-block-{offset}"))
        .ghost()
        .xsmall()
        .flex_none()
        .w(px(70.))
        .h(px(24.))
        .px(px(4.))
        .rounded(px(5.))
        .icon(icon)
        .label(label)
        .text_size(visual::CAPTION_SIZE)
        .bg(cx.theme().success.opacity(0.11 * phase))
        .text_color(if copied {
            cx.theme().success
        } else {
            cx.theme().muted_foreground
        })
        .accessibility_label(if copied { "Code copied" } else { "Copy code" })
        .tooltip("Copy code")
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(code.to_string()));
            feedback.update(cx, |timer, cx| {
                *timer = Some(cx.spawn(async move |feedback, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(2))
                        .await;
                    _ = feedback.update(cx, |timer, cx| {
                        *timer = None;
                        cx.notify();
                    });
                }));
                cx.notify();
            });
        });
    visual::tabbable_button(button, true)
}

pub(super) fn conversation_text_style(cx: &App) -> TextViewStyle {
    TextViewStyle {
        paragraph_gap: rems(0.78),
        heading_base_font_size: visual::body_size(cx),
        heading_font_size: Some(Arc::new(visual::heading_size)),
        code_block: gpui_kit::StyleRefinement::default()
            .rounded(px(9.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(visual::surface(visual::SurfaceLevel::Editor, cx)),
        table: adaptive_table_style(),
        table_head: gpui_kit::StyleRefinement::default()
            .bg(cx.theme().table_head)
            .text_color(cx.theme().table_head_foreground)
            .font_weight(gpui_kit::FontWeight::SEMIBOLD),
        table_cell: gpui_kit::StyleRefinement::default()
            .px(px(12.))
            .py(px(7.))
            .line_height(visual::body_leading(cx) - px(3.)),
        inline_code: visual::inline_highlight(cx),
        is_dark: cx.theme().is_dark(),
        ..Default::default()
    }
}

fn adaptive_table_style() -> gpui_kit::StyleRefinement {
    let mut style = gpui_kit::StyleRefinement::default();
    style.overflow.x = Some(gpui_kit::Overflow::Scroll);
    style
}

fn display_language(language: &str) -> String {
    let language = language.trim();
    if language.is_empty() || language.eq_ignore_ascii_case("text") {
        "Code".to_owned()
    } else {
        let mut chars = language.chars();
        chars.next().map_or_else(
            || "Code".to_owned(),
            |first| first.to_uppercase().chain(chars).collect(),
        )
    }
}

fn language_icon(language: &str) -> (&'static str, bool) {
    match language.trim().to_ascii_lowercase().as_str() {
        "java" => ("icons/language-java.svg", true),
        "c#" | "cs" | "csharp" | "dotnet" => ("icons/language-csharp.svg", true),
        "bash" | "sh" | "shell" | "zsh" => ("icons/language-bash.svg", true),
        "rust" | "rs" => ("icons/language-rust.svg", true),
        "javascript" | "js" => ("icons/language-javascript.svg", true),
        "typescript" | "ts" => ("icons/language-typescript.svg", true),
        "tsx" | "jsx" => ("icons/language-react.svg", true),
        "kotlin" | "kt" | "kts" => ("icons/language-kotlin.svg", true),
        "c" => ("icons/language-c.svg", true),
        "c++" | "cpp" | "cxx" | "cc" | "hpp" => ("icons/language-cpp.svg", true),
        "zig" => ("icons/language-zig.svg", true),
        "json" | "jsonc" | "json5" => ("icons/language-json.svg", true),
        "python" | "py" | "py3" => ("icons/language-python.svg", true),
        _ => ("icons/code.svg", false),
    }
}

fn parse_step_heading(heading: &str) -> Option<(usize, &str)> {
    let (number, title) = heading.split_once('.')?;
    let number = number.trim().parse().ok()?;
    let title = title.trim();
    (!title.is_empty()).then_some((number, title))
}

fn content_id(source: &str, index: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    index.hash(&mut hasher);
    hasher.finish()
}

fn fenced_markdown(language: &str, code: &str) -> String {
    let longest_run = code
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let marker = "`".repeat(longest_run.saturating_add(1).max(3));
    format!("{marker}{language}\n{code}\n{marker}")
}

#[cfg(test)]
#[path = "../../test/components/premium_markdown.rs"]
mod tests;
