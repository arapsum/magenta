//! Render only code and quoted passages as rich text in a user's question.
//! The message remains the source of truth for copy, edit and resubmission.
use super::{
    MessageMarkdown,
    code_fence::{self, ContentSegment},
    inline_code, tabbable_button,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _,
        button::{Button, ButtonVariants as _},
        clipboard::Clipboard,
        h_flex,
        text::{TextView, TextViewState, TextViewStyle},
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, rems,
};

pub enum RenderedUserSegment {
    Text(String),
    Quote(Entity<SentQuote>),
    Code {
        source_start: usize,
        markdown: Entity<TextViewState>,
    },
}

impl RenderedUserSegment {
    pub fn parse(text: &str, cx: &mut App) -> Vec<Self> {
        code_fence::parse_segments(text)
            .into_iter()
            .map(|segment| match segment {
                ContentSegment::Text(text) => Self::Text(text),
                ContentSegment::Quote(source) => {
                    Self::Quote(cx.new(|cx| SentQuote::new(source, cx)))
                }
                ContentSegment::Code(block) => {
                    let markdown = code_fence::markdown_for_block(&block);
                    Self::Code {
                        source_start: block.source_start,
                        markdown: cx.new(|cx| TextViewState::markdown(&markdown, cx)),
                    }
                }
            })
            .collect()
    }

    pub const fn is_quote(&self) -> bool {
        matches!(self, Self::Quote(_))
    }

    pub fn render(&self, cx: &App) -> AnyElement {
        match self {
            Self::Text(text) => inline_code::render_plain_text(text, cx),
            Self::Quote(quote) => quote.clone().into_any_element(),
            Self::Code {
                source_start,
                markdown,
            } => {
                let code_id = markdown
                    .entity_id()
                    .as_u64()
                    .wrapping_add(*source_start as u64);
                let code_style = TextViewStyle {
                    paragraph_gap: rems(0.45),
                    is_dark: cx.theme().is_dark(),
                    ..Default::default()
                };
                TextView::new(markdown)
                    .selectable(true)
                    .style(code_style)
                    .w_full()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .code_block_actions(move |code_block, _window, app| {
                        let language = code_block.lang().unwrap_or_else(|| "Code".into());
                        h_flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(app.theme().muted_foreground)
                                    .child(language),
                            )
                            .child(
                                Clipboard::new(("copy-user-code", code_id))
                                    .value(code_block.code())
                                    .tooltip("Copy code"),
                            )
                    })
                    .into_any_element()
            }
        }
    }
}

pub struct SentQuote {
    source: SharedString,
    body: MessageMarkdown,
    folded: Option<bool>,
}

impl SentQuote {
    fn new(source: String, cx: &mut App) -> Self {
        let long = source.lines().nth(4).is_some() || source.chars().nth(240).is_some();
        Self {
            body: MessageMarkdown::new(&source, cx),
            source: source.into(),
            folded: long.then_some(true),
        }
    }
}

impl Render for SentQuote {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let folded = self.folded == Some(true);
        v_flex()
            .w_full()
            .min_w_0()
            .border_l_2()
            .border_color(cx.theme().magenta.opacity(0.75))
            .pl(px(11.))
            .gap(px(4.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(Icon::new(gpui_kit::assets::IconName::Quote).small())
                    .child(div().flex_1().child("Quote"))
                    .when_some(self.folded, |row, folded| {
                        let label = if folded { "Show more" } else { "Show less" };
                        let toggle = Button::new("toggle-quote")
                            .debug_selector(|| "toggle-quote".into())
                            .ghost()
                            .xsmall()
                            .icon(if folded {
                                IconName::ChevronRight
                            } else {
                                IconName::ChevronDown
                            })
                            .label(label)
                            .accessibility_label(if folded {
                                "Expand quote"
                            } else {
                                "Collapse quote"
                            })
                            .on_click(cx.listener(move |quote, _, _, cx| {
                                quote.folded = Some(!folded);
                                cx.notify();
                            }));
                        row.child(tabbable_button(toggle, true))
                    })
                    .child(
                        Clipboard::new("copy-quote")
                            .value(self.source.clone())
                            .tooltip("Copy quote as Markdown"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .debug_selector(move || {
                        if folded {
                            "quote-preview".into()
                        } else {
                            "quote-body".into()
                        }
                    })
                    .child(self.body.render(cx).when(folded, |body| body.max_lines(3))),
            )
    }
}
