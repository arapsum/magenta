mod agent;
mod generation;
mod navigation;
mod outline;
pub use navigation::prompt_preview;
mod rendering;
mod state;
#[cfg(test)]
#[path = "../../../test/components/conversation/mod.rs"]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use futures_util::StreamExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, FocusTrapElement as _, Icon, IconName, Sizable as _,
    StyledExt as _,
    button::{Button, ButtonVariants as _},
    clipboard::Clipboard,
    h_flex,
    scroll::ScrollableElement as _,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, FollowMode,
    InteractiveElement as _, IntoElement, ListAlignment, ListSizingBehavior, ListState,
    MouseButton, ObjectFit, ParentElement as _, Render, Role, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, Window, div, img, list, prelude::FluentBuilder as _, px,
    rems,
};
use magenta_application::AgentApprovalController;
use magenta_core::{
    AgentApprovalRequest, AgentApprovalSubject, AgentOwnerQuestion, AgentWorkspaceChange,
    AssistantTextPhase, AssistantTraceEntry, AssistantTraceKind, AssistantTraceStatus,
    Conversation, GenerationConfig, GenerationEvent, GenerationOutcome, GenerationStream, Message,
    MessageId, MessageRole, MessageStatus, ProviderError, ProviderId, Timestamp,
    WorkspaceCommandResult, WorkspaceCommandStatus,
};

use crate::components::{
    RenderedUserSegment,
    inline_code::MarkdownInlineCodePlugin,
    markdown,
    math::{FormulaKey, MarkdownMathPlugin, MathCache},
    premium_markdown::{
        PremiumCodeBlockPlugin, PremiumOrderedListPlugin, PremiumStepHeadingPlugin,
        conversation_text_style,
    },
    prompt_input::PromptComposer,
};

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ConversationThread {
    pub conversation: Conversation,
    pub messages: Vec<Message>,
}

const MESSAGE_MAX_WIDTH: gpui_kit::Pixels = px(753.);
const COMPOSER_MAX_WIDTH: gpui_kit::Pixels = px(753.);
const USER_MESSAGE_MAX_WIDTH: gpui_kit::Pixels = px(753.);
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum AnnotationPlacement {
    Inline,
    Margin,
}

// Extra vertical space owned by the Jump to latest affordance.
const JUMP_SIZE: gpui_kit::Pixels = px(34.);
const FOOTER_GAP: gpui_kit::Pixels = px(10.);
const LIST_OVERDRAW: gpui_kit::Pixels = px(640.);
#[allow(dead_code)]
const GENERATION_CLOCK_INTERVAL: Duration = Duration::from_secs(1);
const MAX_RENDERED_MESSAGES: usize = 150;

pub fn polished_conversation_title(title: &str) -> String {
    let Some(prefix) = title.strip_suffix("...") else {
        return title.to_owned();
    };
    // Legacy prompt titles retained at least 43 characters before the
    // dots. A short name like "Repair #128..." is already complete.
    if prefix.chars().count() < 43 || prefix.split_whitespace().nth(5).is_none() {
        return title.to_owned();
    }
    let concise_prefix = prefix
        .split_whitespace()
        .take(5)
        .collect::<Vec<_>>()
        .join(" ");

    format!("{concise_prefix}…")
}

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct CloseAttachmentPreview;

#[derive(Debug, thiserror::Error)]
#[error("provider stream ended before completion")]
#[allow(dead_code)]
struct IncompleteGeneration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationPhase {
    Connecting,
    Thinking,
    Responding,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum PageLoadState {
    #[default]
    Idle,
    Earlier,
    Newer,
}

impl GenerationPhase {
    const fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Thinking => "Thinking",
            Self::Responding => "Responding",
        }
    }
}

#[derive(Clone)]
pub struct GenerationProgress {
    pub(crate) message_id: MessageId,
    pub(crate) provider: ProviderId,
    pub(crate) configuration: Option<GenerationConfig>,
    pub(crate) phase: GenerationPhase,
    pub(crate) started_at: Instant,
    pub(crate) provider_started_at: Option<Instant>,
    pub(crate) first_text_at: Option<Instant>,
    pub(crate) final_answer_started: bool,
    pub(crate) owner_question: Option<AgentOwnerQuestion>,
}

impl GenerationProgress {
    pub(crate) fn new(
        message_id: MessageId,
        provider: ProviderId,
        configuration: Option<GenerationConfig>,
    ) -> Self {
        Self {
            message_id,
            provider,
            configuration,
            phase: GenerationPhase::Connecting,
            started_at: Instant::now(),
            provider_started_at: None,
            first_text_at: None,
            final_answer_started: false,
            owner_question: None,
        }
    }

    fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }

    fn provider_started_ms(&self) -> Option<u64> {
        self.provider_started_at
            .map(|instant| duration_millis(instant.duration_since(self.started_at)))
    }

    fn first_text_ms(&self) -> Option<u64> {
        self.first_text_at
            .map(|instant| duration_millis(instant.duration_since(self.started_at)))
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum ConversationViewEvent {
    GenerationStarted,
    GenerationFinished(Message),
    StopGeneration(MessageId),
    AgentApproval(MessageId, String, magenta_core::AgentApprovalDecision),
    OpenAgentQuestion(MessageId),
    ResolveWorkspaceReview(MessageId, WorkspaceReviewAction),
    PreviewWorkspaceChange(MessageId, String),
    RevealChange(MessageId, String, usize),
    SetBookmark(magenta_core::ConversationId, MessageId, bool),
    AskOnSide(String),
    QuoteReply(String),
    ReusePrompt(String),
    SavePrompt(String),
    CompareModels(String),
    Branch(magenta_core::ConversationId, MessageId),
    EditBranch(magenta_core::ConversationId, MessageId),
    CreateNote(magenta_core::NoteSource),
    JumpToPrompt(MessageId),
    JumpWithinPage,
    LoadEarlier,
    LoadNewer,
    ReturnToLatest,
    Regenerate(MessageId),
    Retry(MessageId),
    PrepareContinue(MessageId),
    ChooseModelForRetry(MessageId),
    FocusComposer,
    OpenProviderSettings,
    WorkspaceChange(AgentWorkspaceChange),
    WorkspaceInvalidated,
}

#[derive(Clone, Debug)]
pub struct LiveCommand {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) result: Option<WorkspaceCommandResult>,
}

#[derive(Clone)]
pub struct LiveRunMessage {
    pub(crate) message: Message,
    pub(crate) sequence: Option<magenta_core::MessageSequence>,
    pub(crate) created_at: Timestamp,
    pub(crate) generation: GenerationConfig,
    pub(crate) omitted_context_messages: usize,
    pub(crate) replaces: Option<MessageId>,
}

#[derive(Clone)]
pub struct LiveRunSnapshot {
    pub(crate) conversation: Conversation,
    pub(crate) messages: Vec<LiveRunMessage>,
    pub(crate) streaming_message: Option<MessageId>,
    pub(crate) generation_progress: Option<GenerationProgress>,
    pub(crate) agent_controller: Option<AgentApprovalController>,
    pub(crate) workspace_review_status: Option<(MessageId, WorkspaceReviewStatus)>,
    pub(crate) pending_agent_approval: Option<(MessageId, AgentApprovalRequest)>,
    pub(crate) live_commands: HashMap<(MessageId, String), LiveCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceReviewAction {
    Finish,
    Apply,
    Discard,
}

impl WorkspaceReviewAction {
    pub(crate) const fn is_available(self, pending: bool, failed: bool) -> bool {
        match self {
            Self::Finish => !pending,
            Self::Apply => pending,
            Self::Discard => pending || failed,
        }
    }

    pub(crate) async fn execute(
        self,
        controller: &AgentApprovalController,
    ) -> Result<(), magenta_core::WorkspaceError> {
        match self {
            Self::Finish => controller.finish_workspace_review().await,
            Self::Apply => controller.apply_workspace_changes().await.map(|_| ()),
            Self::Discard => controller.discard_workspace_changes().await,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceReviewStatus {
    Running(WorkspaceReviewAction),
    Failed(WorkspaceReviewAction),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TraceTab {
    #[default]
    Steps,
    Reasoning,
    Search,
    Tools,
}

impl TraceTab {
    const ALL: [Self; 4] = [Self::Steps, Self::Reasoning, Self::Search, Self::Tools];

    const fn label(self) -> &'static str {
        match self {
            Self::Steps => "Steps",
            Self::Reasoning => "Reasoning",
            Self::Search => "Search",
            Self::Tools => "Tools",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ActivityView {
    Quiet,
    #[default]
    Standard,
    Expanded,
}

impl ActivityView {
    pub(crate) const ALL: [Self; 3] = [Self::Quiet, Self::Standard, Self::Expanded];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Quiet => "Quiet activity view",
            Self::Standard => "Standard activity view",
            Self::Expanded => "Expanded activity view",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TraceDisclosureOverride {
    Open,
    Closed,
}

struct RenderedMessage {
    outline: outline::Outline,
    message: Message,
    math_keys: Vec<FormulaKey>,
    created_at: magenta_core::Timestamp,
    markdown: Option<Entity<TextViewState>>,
    markdown_source: Option<String>,
    user_segments: Vec<RenderedUserSegment>,
    sequence: Option<magenta_core::MessageSequence>,
    omitted_context_messages: usize,
}

#[derive(Clone)]
struct AttachmentPreview {
    path: PathBuf,
    name: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModelMenu {
    Closed,
    Open,
}
impl ModelMenu {
    pub(crate) const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

pub struct ConversationView {
    reading_pane: bool,
    pub(crate) context_change: Option<(MessageId, String, Option<usize>)>,
    hovered_passage: Option<(MessageId, String)>,
    composer: Entity<PromptComposer>,
    conversation: Option<Conversation>,
    messages: Vec<RenderedMessage>,
    list_state: ListState,
    pub(super) annotation: AnnotationPlacement,
    prompts: navigation::PromptRail,
    pub(crate) model_menu: ModelMenu,
    generation: u64,
    streaming_message: Option<MessageId>,
    generation_task: Option<Task<()>>,
    generation_clock_task: Option<Task<()>>,
    generation_progress: Option<GenerationProgress>,
    agent_controller: Option<AgentApprovalController>,
    workspace_review_status: Option<(MessageId, WorkspaceReviewStatus)>,
    workspace_review_task: Option<Task<()>>,
    pending_agent_approval: Option<(MessageId, AgentApprovalRequest)>,
    live_commands: HashMap<(MessageId, String), LiveCommand>,
    activity_view: ActivityView,
    trace_disclosure_overrides: HashMap<MessageId, TraceDisclosureOverride>,
    trace_entry_overrides: HashMap<(MessageId, String), bool>,
    trace_tab_selections: HashMap<MessageId, TraceTab>,
    older_cursor: Option<magenta_core::MessageSequence>,
    has_older: bool,
    page_load: PageLoadState,
    newer_cursor: Option<magenta_core::MessageSequence>,
    has_newer: bool,
    origins: HashMap<MessageId, GenerationConfig>,
    math_cache: Arc<MathCache>,
    math_tasks: HashMap<FormulaKey, Task<()>>,
    attachment_preview: Option<AttachmentPreview>,
    attachment_preview_focus: FocusHandle,
    attachment_preview_return_focus: Option<FocusHandle>,
    find_hit: Option<MessageId>,
    question_cursor: Option<MessageId>,
    bookmarks: HashSet<MessageId>,
    open_reply_details: Option<MessageId>,
    folded_code: HashSet<(MessageId, usize)>,
}

#[allow(dead_code)]
type ConversationContext<'a> = Context<'a, ConversationView>;

impl EventEmitter<ConversationViewEvent> for ConversationView {}

fn duration_millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn format_elapsed(duration: Duration) -> String {
    let seconds = duration.as_secs();
    if seconds < 60 {
        return format!("{seconds}s");
    }

    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m {:02}s", seconds % 60);
    }

    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

fn trace_generation_terminal(progress: &GenerationProgress, status: &'static str) {
    let model = progress
        .configuration
        .as_ref()
        .map_or("unknown", |configuration| configuration.model.0.as_str());
    let effort = progress
        .configuration
        .as_ref()
        .map_or("unknown", |configuration| configuration.effort.label());
    tracing::info!(
        provider = %progress.provider.0,
        model,
        effort,
        phase = progress.phase.label(),
        status,
        elapsed_ms = duration_millis(progress.elapsed()),
        provider_started_ms = progress.provider_started_ms(),
        first_text_ms = progress.first_text_ms(),
        operation = "conversation.generate",
        "generation finished"
    );
}

impl ConversationView {
    /// A second visible tab shares the original list and live stream. Keep
    /// all operations that target the active composer on the focused side.
    pub(crate) fn set_reading_pane(&mut self, reading: bool, cx: &mut Context<'_, Self>) {
        if self.reading_pane != reading {
            self.hovered_passage = None;
            self.reading_pane = reading;
            self.list_state.remeasure();
            cx.notify();
        }
    }

    pub(super) fn code_is_folded(&self, key: (MessageId, usize)) -> bool {
        self.folded_code.contains(&key)
    }

    pub(super) fn toggle_code(&mut self, key: (MessageId, usize), cx: &mut Context<'_, Self>) {
        let Some(index) = self
            .messages
            .iter()
            .position(|item| item.message.id == key.0)
        else {
            return;
        };
        if !self.folded_code.remove(&key) {
            self.folded_code.insert(key);
        }
        self.list_state.remeasure_items(index..index + 1);
        cx.notify();
    }

    fn is_scrolled_up(&self) -> bool {
        self.list_state.max_offset_for_scrollbar().y > px(0.)
            && !self.list_state.is_scrolled_to_end().unwrap_or(false)
    }

    fn render_thread_footer(&self, cx: &Context<'_, Self>) -> AnyElement {
        if self.has_newer {
            h_flex()
                .flex_none()
                .w_full()
                .justify_center()
                .gap(px(8.))
                .px(px(24.))
                .pt(px(10.))
                .pb(px(18.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Viewing older messages"),
                )
                .child(
                    Button::new("load-newer-messages")
                        .ghost()
                        .small()
                        .label(if self.page_load == PageLoadState::Newer {
                            "Loading newer messages…"
                        } else {
                            "Load newer"
                        })
                        .disabled(self.page_load == PageLoadState::Newer)
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(ConversationViewEvent::LoadNewer);
                        })),
                )
                .child(
                    Button::new("return-to-latest")
                        .outline()
                        .small()
                        .label("Return to latest")
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(ConversationViewEvent::ReturnToLatest);
                        })),
                )
                .into_any_element()
        } else {
            let view = cx.entity();
            v_flex()
                .flex_none()
                .w_full()
                .items_center()
                .gap(FOOTER_GAP)
                .px(px(20.))
                .pt(px(12.))
                .pb(px(26.))
                .when(self.is_scrolled_up(), |this| {
                    this.child(
                        Button::new("jump-to-latest-message")
                            .ghost()
                            .small()
                            .size(JUMP_SIZE)
                            .rounded_full()
                            .border_1()
                            .border_color(cx.theme().border.opacity(0.72))
                            .bg(crate::components::visual::surface(
                                crate::components::visual::SurfaceLevel::Raised,
                                cx,
                            ))
                            .icon(IconName::ArrowDown)
                            .tooltip("Jump to latest")
                            .accessibility_label("Jump to latest")
                            .debug_selector(|| "jump-to-latest-message".into())
                            .accessibility_id("jump-to-latest-message")
                            .on_click(move |_, _, cx| {
                                view.update(cx, |conversation, cx| {
                                    conversation.question_cursor = None;
                                    conversation.list_state.set_follow_mode(FollowMode::Tail);
                                    conversation.list_state.scroll_to_end();
                                    cx.emit(ConversationViewEvent::JumpWithinPage);
                                    cx.notify();
                                });
                            }),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .max_w(COMPOSER_MAX_WIDTH)
                        .mx_auto()
                        .child(self.composer.clone()),
                )
                .into_any_element()
        }
    }
}

impl Render for ConversationView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        use gpui_kit::base::ElementExt as _;
        let layout = cx.entity();
        let previous = self.annotation;
        let view = cx.entity();
        let list_state = self.list_state.clone();
        v_flex()
            .relative()
            .size_full()
            .on_prepaint(move |b, _, cx| {
                // Leave an independent gutter for line notes and prompt navigation.
                // The message and composer always share the pane's centre.
                let placement = if b.size.width >= px(1280.) {
                    AnnotationPlacement::Margin
                } else {
                    AnnotationPlacement::Inline
                };
                if previous != placement {
                    layout.update(cx, |s, cx| {
                        s.annotation = placement;
                        s.list_state.remeasure();
                        cx.notify();
                    });
                }
            })
            .min_w_0()
            .bg(crate::components::visual::canvas(cx))
            .when(self.prompts.has_preview(), |column| {
                column.capture_key_down(cx.listener(Self::dismiss_prompt_hint))
            })
            .text_color(cx.theme().foreground)
            .when(self.has_older && !self.reading_pane, |this| {
                this.child(
                    Button::new("load-earlier-messages")
                        .ghost()
                        .small()
                        .label(if self.page_load == PageLoadState::Earlier {
                            "Loading earlier messages…"
                        } else {
                            "Load earlier messages"
                        })
                        .disabled(self.page_load == PageLoadState::Earlier)
                        .accessibility_id("load-earlier-messages")
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(ConversationViewEvent::LoadEarlier)),
                        ),
                )
            })
            .child(
                v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        list(list_state, move |index, window, cx| {
                            view.read(cx).render_message(index, window, cx, &view)
                        })
                        .relative()
                        .with_sizing_behavior(ListSizingBehavior::Auto)
                        .flex_grow_1()
                        .min_h_0()
                        .w_full()
                        .pt(px(16.))
                        .pb(px(10.)),
                    )
                    .children(self.prompt_rail(window, cx)),
            )
            .when(!self.reading_pane, |this| {
                this.child(self.render_thread_footer(cx))
            })
            .when_some(self.attachment_preview_overlay(cx), |this, overlay| {
                this.child(overlay)
            })
    }
}
