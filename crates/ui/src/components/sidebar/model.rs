pub use magenta_core::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConversationPeriod {
    Today,
    Yesterday,
    PreviousSevenDays,
    Older,
}

impl ConversationPeriod {
    pub const ALL: [Self; 4] = [
        Self::Today,
        Self::Yesterday,
        Self::PreviousSevenDays,
        Self::Older,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::PreviousSevenDays => "Previous 7 days",
            Self::Older => "Older",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSummary {
    pub id: ConversationId,
    pub title: String,
    pub title_pending: bool,
    pub preview: String,
    pub updated: String,
    pub period: ConversationPeriod,
    pub pinned: bool,
    pub mode: magenta_core::ConversationMode,
    pub workspace_root: Option<std::path::PathBuf>,
    pub provider: magenta_core::ProviderId,
    pub activity: Option<ConversationActivity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationActivity {
    Running,
    AwaitingApproval,
    AwaitingReply,
    Unsaved,
    NewReply,
    FailedReply,
}

impl ConversationActivity {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Running => "Responding",
            Self::AwaitingApproval => "Needs review",
            Self::AwaitingReply => "Waiting for your reply",
            Self::Unsaved => "Unsaved response",
            Self::NewReply => "New reply",
            Self::FailedReply => "Reply failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidebarEvent {
    CodingAgents,
    Configuration,
    VisitAgent(u64),
    NewChat,
    OpenConversation(ConversationId),
    RenameConversation(ConversationId, String),
    GenerateTitle(ConversationId),
    OpenSettings,
    OpenSetup,
    Account(crate::app::AccountAction),
    ToggleTheme,
    SetPinned(ConversationId, bool),
    SetArchived(ConversationId, bool),
    ExportConversation(ConversationId),
    DeleteConversation(ConversationId),
    RetryHistory,
    OpenReviewInbox,
    AddProject,
    OpenProjectSwitcher,
    AttachProject(magenta_core::Project),
    ForgetProject(std::path::PathBuf),
    NewProjectChat(magenta_core::Project),
    SearchProject(magenta_core::Project),
    ProjectWorktrees(magenta_core::Project),
    ProjectAgents(magenta_core::Project),
    ProjectChanges,
}

#[cfg(test)]
pub fn demo_conversations() -> Vec<ConversationSummary> {
    [
        (1, "Designing Magenta's provider boundary", "3d", true),
        (2, "Native Markdown rendering", "5d", true),
        (3, "Reducing idle memory usage", "2h", false),
        (4, "Streaming responses in GPUI", "5h", false),
        (5, "SQLite conversation schema", "1d", false),
        (6, "Keyboard shortcut map", "1d", false),
        (7, "Cross-provider model mapping", "3d", false),
        (8, "Accessible code blocks", "5d", false),
        (9, "Linux window integration", "8d", false),
        (10, "Conversation persistence boundaries", "12d", false),
    ]
    .into_iter()
    .map(|(id, title, updated, pinned)| ConversationSummary {
        id: ConversationId(id),
        title: title.to_owned(),
        title_pending: false,
        preview: String::new(),
        updated: updated.to_owned(),
        period: if updated.ends_with('h') {
            ConversationPeriod::Today
        } else {
            ConversationPeriod::PreviousSevenDays
        },
        pinned,
        mode: magenta_core::ConversationMode::Chat,
        workspace_root: None,
        provider: magenta_core::ProviderId::new("openai"),
        activity: None,
    })
    .collect()
}

impl From<magenta_core::ConversationSummary> for ConversationSummary {
    fn from(summary: magenta_core::ConversationSummary) -> Self {
        let now = chrono::Local::now();
        let updated_at = chrono::DateTime::from_timestamp_millis(summary.updated_at.0)
            .map(|time| time.with_timezone(&chrono::Local));
        let days = updated_at.as_ref().map_or(i64::MAX, |updated_at| {
            now.date_naive()
                .signed_duration_since(updated_at.date_naive())
                .num_days()
        });
        let period = match days {
            ..=0 => ConversationPeriod::Today,
            1 => ConversationPeriod::Yesterday,
            2..=7 => ConversationPeriod::PreviousSevenDays,
            _ => ConversationPeriod::Older,
        };
        let elapsed_minutes = updated_at.as_ref().map_or(i64::MAX, |updated_at| {
            now.signed_duration_since(*updated_at).num_minutes().max(0)
        });
        let updated = match elapsed_minutes {
            0 => "now".to_owned(),
            1..=59 => format!("{elapsed_minutes}m"),
            60..=1439 => format!("{}h", elapsed_minutes / 60),
            _ => format!("{}d", elapsed_minutes / 1_440),
        };
        Self {
            id: summary.id,
            title: summary.title,
            title_pending: summary.title_pending,
            preview: summary
                .preview
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            updated,
            period,
            pinned: summary.pinned,
            mode: summary.mode,
            workspace_root: summary.workspace_root,
            provider: summary.provider,
            activity: None,
        }
    }
}

pub(super) fn title_matches(title: &str, search_term: &str) -> bool {
    let search_term = search_term.trim();
    search_term.is_empty() || title.to_lowercase().contains(&search_term.to_lowercase())
}

#[cfg(test)]
#[path = "../../../test/components/sidebar/model.rs"]
mod tests;
