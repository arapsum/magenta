mod drafts;
mod render;

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::App;
use magenta_core::ConversationId;

use super::*;
use crate::app::runs::{ReviewState, ReviewTarget};

pub(super) struct SessionBoard {
    focus: FocusHandle,
    entry_focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    draft: Option<drafts::MultiChatDraft>,
    notice: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SessionTarget {
    Tab {
        key: u64,
        conversation: Option<ConversationId>,
    },
    Agent(u64),
    Review(ReviewTarget),
    Conversation(ConversationId),
}

impl SessionTarget {
    const fn row_id(self) -> (&'static str, u64) {
        match self {
            Self::Tab {
                key,
                conversation: None,
            } => ("session-tab", key),
            Self::Tab {
                conversation: Some(id),
                ..
            }
            | Self::Conversation(id) => ("session-conversation", id.0),
            Self::Agent(id) => ("session-agent", id),
            Self::Review(target) => ("session-conversation", target.conversation.0),
        }
    }

    fn tab(tab: &ConversationTab) -> Self {
        Self::Tab {
            key: tab.key(),
            conversation: tab.id,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SessionGroup {
    Attention,
    InProgress,
    Unread,
    Idle,
}

struct SessionRow {
    title: String,
    project: Option<PathBuf>,
    target: SessionTarget,
    group: SessionGroup,
    status: &'static str,
    active: bool,
    closed: bool,
}

impl MainView {
    pub(in crate::app) const fn session_board_is_open(&self) -> bool {
        self.tabs.sessions.is_some()
    }

    pub(in crate::app) fn has_attention(&self) -> bool {
        self.coding_agents.attention().is_some()
            || (self.storage_ready.is_ready() && self.response_runs.has_attention())
    }

    pub(in crate::app) fn can_prepare_multi_chat_drafts(&self, cx: &App) -> bool {
        self.can_edit_history()
            && self
                .open_tabs()
                .any(|tab| self.draft_blocker(tab, cx).is_none())
    }

    pub(super) fn open_session_board(
        &mut self,
        drafts: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) {
            return;
        }
        let entry_focus = cx.focus_handle().tab_stop(true);
        let return_focus = window.focused(cx);
        entry_focus.focus(window, cx);
        self.tabs.sessions = Some(SessionBoard {
            focus: cx.focus_handle(),
            entry_focus,
            return_focus,
            draft: None,
            notice: None,
        });
        if drafts {
            self.begin_multi_chat_drafts(window, cx);
        }
        cx.notify();
    }

    pub(super) fn close_session_board(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(board) = self.tabs.sessions.take() {
            board
                .return_focus
                .unwrap_or_else(|| self.focus_handle.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn jump_from_session_board(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .tabs
            .sessions
            .as_ref()
            .is_some_and(|board| board.draft.is_none())
            && self.has_attention()
        {
            self.close_session_board(window, cx);
            self.jump_to_attention(window, cx);
        }
    }

    pub(super) fn jump_to_attention(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) || !self.has_attention() {
            return;
        }
        let mut pending = self
            .coding_agents
            .rows()
            .filter(|s| s.attention)
            .map(|s| SessionTarget::Agent(s.id))
            .chain(
                self.response_runs
                    .inbox_items()
                    .into_iter()
                    .filter(|item| item.state.needs_attention())
                    .map(|item| SessionTarget::Review(item.target)),
            );
        let first = pending.next();
        let item = if let Some(last) = self.tabs.last_attention
            && (first == Some(last) || pending.any(|target| target == last))
        {
            pending.next().or(first)
        } else {
            first
        };
        drop(pending);
        if let Some(target) = item {
            self.tabs.last_attention = Some(target);
            match target {
                SessionTarget::Agent(id) => self.visit_agent(id, window, cx),
                SessionTarget::Review(review) => self.visit_review_target(review, window, cx),
                _ => (),
            }
        }
    }

    fn open_session_target(
        &mut self,
        target: SessionTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .tabs
            .sessions
            .as_ref()
            .is_none_or(|board| board.draft.is_some())
        {
            return;
        }
        self.close_session_board(window, cx);
        match target {
            SessionTarget::Agent(id) => self.visit_agent(id, window, cx),
            SessionTarget::Review(target) => self.visit_review_target(target, window, cx),
            SessionTarget::Tab { key, .. } => {
                self.start_navigation(Navigation::SelectTab(key), window, cx);
            }
            SessionTarget::Conversation(id) => self.navigate(Some(id), window, cx),
        }
    }

    fn session_rows(&self, cx: &App) -> Vec<SessionRow> {
        let mut rows = Vec::new();
        let agents = self.coding_agents.visible();
        rows.extend(self.coding_agents.rows().map(|s| SessionRow {
            title: format!(
                "{} · {}{}",
                s.name,
                s.folder.file_name().unwrap_or_default().to_string_lossy(),
                s.suffix()
            ),
            project: Some(s.folder.to_owned()),
            target: SessionTarget::Agent(s.id),
            group: if s.attention {
                SessionGroup::Attention
            } else if s.busy {
                SessionGroup::InProgress
            } else if s.unread {
                SessionGroup::Unread
            } else {
                SessionGroup::Idle
            },
            status: s.status,
            active: agents && self.coding_agents.active_id() == Some(s.id),
            closed: false,
        }));
        let mut seen = HashSet::new();
        for item in self.response_runs.inbox_items() {
            let id = item.target.conversation;
            if !seen.insert(id) {
                continue;
            }
            rows.push(SessionRow {
                title: self.session_title(id, item.title, cx),
                project: item.project.map(std::path::Path::to_owned),
                target: if item.state == ReviewState::Waiting {
                    SessionTarget::Conversation(id)
                } else {
                    SessionTarget::Review(item.target)
                },
                group: if item.state.needs_attention() {
                    SessionGroup::Attention
                } else {
                    SessionGroup::InProgress
                },
                status: item.state.label(),
                active: !agents && self.tab.id == Some(id),
                closed: self.tab_for_conversation(id).is_none(),
            });
        }
        for id in self.response_runs.unread_conversations() {
            if !seen.insert(id) {
                continue;
            }
            let tab = self.tab_for_conversation(id);
            rows.push(SessionRow {
                title: self.session_title(id, "Conversation", cx),
                project: tab.and_then(|tab| tab.composer.read(cx).workspace_root()),
                target: tab.map_or(SessionTarget::Conversation(id), SessionTarget::tab),
                group: SessionGroup::Unread,
                status: self
                    .response_runs
                    .indicator(id)
                    .map_or("Unread reply", super::super::runs::RunIndicator::label),
                active: !agents && self.tab.id == Some(id),
                closed: tab.is_none(),
            });
        }
        rows.extend(self.open_tabs().filter_map(|tab| {
            if tab.id.is_some_and(|id| !seen.insert(id)) {
                return None;
            }
            let composer = tab.composer.read(cx);
            let has_draft = composer.has_draft(cx);
            let preparing = tab.key() == self.tab.key()
                && matches!(
                    self.operation,
                    crate::app::history::Operation::Preparing
                        | crate::app::history::Operation::OpeningProject
                );
            Some(SessionRow {
                title: self.tab_title(tab, cx),
                project: composer.workspace_root(),
                target: SessionTarget::tab(tab),
                group: if preparing {
                    SessionGroup::InProgress
                } else {
                    SessionGroup::Idle
                },
                status: if preparing {
                    "Preparing message"
                } else if has_draft {
                    "Unsent draft"
                } else {
                    "Ready"
                },
                active: !agents && tab.key() == self.tab.key(),
                closed: false,
            })
        }));
        rows
    }

    #[cfg(all(test, unix))]
    pub(in crate::app) fn focused_agent_rows(&self, cx: &App) -> Vec<Option<u64>> {
        self.session_rows(cx)
            .into_iter()
            .filter(|row| row.active)
            .map(|row| match row.target {
                SessionTarget::Agent(id) => Some(id),
                _ => None,
            })
            .collect()
    }

    fn session_title(&self, id: ConversationId, fallback: &str, cx: &App) -> String {
        crate::components::conversation::polished_conversation_title(
            self.sidebar
                .read(cx)
                .title_for(id)
                .as_deref()
                .unwrap_or(fallback),
        )
    }
}
