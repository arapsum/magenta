use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use gpui_kit::component::{
    command::CommandState,
    input::{InputEvent, TextareaState},
    text::TextViewState,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, PathPromptOptions,
    SharedString, Subscription, Task, Window,
};
use magenta_application::ProjectExcerpt;
use magenta_core::{
    CommandCatalog, CommandId, ConversationMode, EffortLevel, GenerationConfig, GenerationSettings,
    MessageId, ModelDescriptor,
};

use crate::{ErrorPresentation, MagentaError, components::code_fence};

mod drafts;
pub use drafts::Draft;
mod generation;
pub(super) mod instructions;
mod lifecycle;
pub(super) mod model_picker;
mod project_excerpts;
mod quotes;
mod submission;
pub(super) mod text_files;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ReferenceImage {
    pub(super) id: u64,
    pub(super) path: PathBuf,
    pub(super) name: SharedString,
}

impl ReferenceImage {
    pub(super) fn new(path: PathBuf) -> Self {
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        let id = hasher.finish();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Reference image")
            .to_owned()
            .into();

        Self { id, path, name }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptRequest {
    pub retry_target: Option<MessageId>,
    pub prompt: SharedString,
    pub command_id: Option<CommandId>,
    pub generation: GenerationConfig,
    pub attachments: Vec<PathBuf>,
    pub workspace_root: Option<PathBuf>,
    pub project_excerpts: Vec<ProjectExcerpt>,
    pub project_instructions: Option<String>,
}

#[derive(Clone, Debug)]
pub enum PromptComposerEvent {
    ExplainError(ErrorPresentation),
    Submit(Box<PromptRequest>),
    Cancel,
    OpenPromptLibrary,
    CompareModels,
    WorkspaceChanged(Option<PathBuf>),
    OpenWorkspacePanel(PromptWorkspacePanel),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromptWorkspacePanel {
    Files,
    Changes,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AgentCapability {
    #[default]
    Unavailable,
    Files,
    Commands,
}

#[derive(Clone, Debug, Default)]
enum GenerationSelection {
    #[default]
    Default,
    Manual(GenerationConfig),
    Persisted(GenerationConfig),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ModelCatalogState {
    NotLoaded,
    Loaded,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum CommandPaletteState {
    #[default]
    Closed,
    Open,
}

impl CommandPaletteState {
    pub(super) const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

impl ModelCatalogState {
    pub(super) const fn is_loaded(self) -> bool {
        matches!(self, Self::Loaded)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ComposerThreadState {
    #[default]
    New,
    Active,
}

impl ComposerThreadState {
    pub(super) const fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ComposerGenerationState {
    #[default]
    Idle,
    Generating,
}

impl ComposerGenerationState {
    pub(super) const fn is_generating(self) -> bool {
        matches!(self, Self::Generating)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ComposerReadiness {
    #[default]
    NotReady,
    Ready,
}

impl ComposerReadiness {
    pub(super) const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmissionState {
    Ready,
    Blocked,
    OpeningProject,
    Preparing,
}

impl AgentCapability {
    pub(crate) const fn available(self) -> bool {
        !matches!(self, Self::Unavailable)
    }
}

#[derive(Default)]
pub(super) enum SlashMode {
    #[default]
    Commands,
    Literal(SharedString),
    Restorable(SharedString),
}

impl SlashMode {
    pub(super) fn for_prompt(text: &SharedString) -> Self {
        if text.starts_with('/') {
            Self::Literal(text.clone())
        } else {
            Self::Commands
        }
    }

    // Clearing a template and typing a new slash must open the command palette.
    // Undo and redo can also restore the entire literal in a single change.
    pub(super) fn sync(&mut self, text: &SharedString) {
        match self {
            Self::Literal(previous) if !text.starts_with('/') => {
                *self = Self::Restorable(previous.clone());
            }
            Self::Restorable(previous) if text.starts_with('/') => {
                *self = if text == previous {
                    Self::Literal(previous.clone())
                } else {
                    Self::Commands
                };
            }
            Self::Literal(previous) if text.as_ref() == "/" && previous != text => {
                *self = Self::Commands;
            }
            Self::Literal(previous) => previous.clone_from(text),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Reading,
    Dock,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ModelLabel {
    Icon,
    Full,
}

pub struct PromptComposer {
    pub(super) placement: Placement,
    pub(in crate::components) starters: super::StarterSet,
    pub(super) narrow_layout: bool,
    pub(super) model_label: ModelLabel,
    pub(super) input: Entity<TextareaState>,
    pub(super) quote_card: Option<quotes::QuoteCard>,
    pub(super) preview: Entity<TextViewState>,
    pub(super) preview_source: String,
    pub(super) preview_line_count: usize,
    pub(super) models: Vec<ModelDescriptor>,
    pub(super) model_catalog_state: ModelCatalogState,
    pub(super) model_picker: model_picker::ModelPicker,
    pub(super) model: Option<ModelDescriptor>,
    pub(super) effort: Option<EffortLevel>,
    selection: GenerationSelection,
    model_available: bool,
    effort_available: bool,
    pub(super) generation_settings: GenerationSettings,
    pub(super) thread_state: ComposerThreadState,
    pub(super) workspace_root: Option<PathBuf>,
    pub(super) workspace_display_name: Option<String>,
    pub(super) instructions: instructions::Instructions,
    pub(super) agent_capability: AgentCapability,
    pub(super) generation_status: ComposerGenerationState,
    storage_status: ComposerReadiness,
    submission_status: SubmissionState,
    pub(super) attachments: Vec<ReferenceImage>,
    pub(super) project_excerpts: Vec<ProjectExcerpt>,
    pub(super) project_excerpt_preview: Option<usize>,
    pub(super) project_excerpt_task: Option<Task<()>>,
    retry_target: Option<MessageId>,
    pub(super) inline_error: Option<ErrorPresentation>,
    blocking_error: Option<ErrorPresentation>,
    pub(super) attachment_task: Option<Task<()>>,
    pub(super) text_file_picker: Option<text_files::TextFilePicker>,
    workspace_task: Option<Task<()>>,
    preview_task: Option<Task<()>>,
    preview_generation: u64,
    pub(super) subscriptions: Vec<Subscription>,
    pub(super) command_catalog: Option<Arc<dyn CommandCatalog>>,
    pub(super) command_palette: Entity<CommandState>,
    pub(super) command_palette_state: CommandPaletteState,
    pub(super) selected_command: Option<CommandId>,
    pub(super) slash_mode: SlashMode,
}

impl EventEmitter<PromptComposerEvent> for PromptComposer {}
