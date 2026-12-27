mod drafts;
mod monitor;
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
    stop_focus: FocusHandle,
    open_focus: FocusHandle,
    // A row can move between groups and between two different element trees.
    row_focus: std::collections::HashMap<(&'static str, u64), FocusHandle>,
    return_focus: Option<FocusHandle>,
    following: Option<SessionTarget>,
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
    const fn conversation(self) -> Option<ConversationId> {
        match self {
            Self::Tab { conversation, .. } => conversation,
            Self::Conversation(id) => Some(id),
            Self::Review(t) => Some(t.conversation),
            Self::Agent(_) => None,
        }
    }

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

impl SessionRow {
    const fn open_label(&self) -> &'static str {
        if matches!(self.target, SessionTarget::Agent(_)) {
            "Open agent"
        } else {
            "Open conversation"
        }
    }

    fn name(&self, project: Option<&str>) -> String {
        format!("{} · {}", project.unwrap_or("No project"), self.title)
    }

    fn status_line(&self, status: impl IntoElement, cx: &App) -> gpui_kit::Div {
        use crate::components::sidebar::{ConversationActivity, activity_icon};
        h_flex()
            .items_center()
            .gap(px(6.))
            .when(self.group == SessionGroup::InProgress, |line| {
                line.child(activity_icon(ConversationActivity::Running, cx))
            })
            .child(div().min_w_0().truncate().child(status))
    }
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
        let rows = self.session_rows(cx);
        let following = rows
            .iter()
            .find(|r| r.status == runs::ReviewState::Running.label())
            .or_else(|| rows.iter().find(|r| r.group == SessionGroup::InProgress))
            .or_else(|| rows.first())
            .map(|r| r.target);
        self.tabs.sessions = Some(SessionBoard {
            focus: cx.focus_handle(),
            entry_focus,
            stop_focus: cx.focus_handle(),
            open_focus: cx.focus_handle(),
            row_focus: rows
                .iter()
                .map(|r| (r.target.row_id(), cx.focus_handle()))
                .collect(),
            return_focus,
            following,
            draft: None,
            notice: None,
        });
        if drafts {
            self.begin_multi_chat_drafts(window, cx);
        }
        cx.notify();
    }

    pub(in crate::app) fn bind_preparing_session(&mut self, id: ConversationId) {
        let Some(board) = &mut self.tabs.sessions else {
            return;
        };
        let old = SessionTarget::tab(&self.tab).row_id();
        let saved = SessionTarget::Tab {
            key: self.tab.key(),
            conversation: Some(id),
        };
        if board.following.is_some_and(|target| target.row_id() == old) {
            board.following = Some(saved);
        }
        if let Some(focus) = board.row_focus.remove(&old) {
            board.row_focus.insert(saved.row_id(), focus);
        }
    }

    pub(in crate::app) fn close_session_board(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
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

    // Resolve each distinct folder once per render, including saved chats with
    // no open tab. The row, reader and action labels all use the same suffix.
    fn session_project_labels(
        &self,
        rows: &[SessionRow],
        cx: &App,
    ) -> Vec<Option<gpui_kit::SharedString>> {
        let sidebar = self.sidebar.read(cx);
        let paths = rows.iter().map(|row| {
            row.project.as_deref().or_else(|| {
                let chat = sidebar.saved_chat(row.target.conversation()?)?;
                chat.workspace_root.as_deref()
            })
        });
        let roots = paths
            .clone()
            .flatten()
            .chain(sidebar.projects().iter().map(|p| p.root.as_path()))
            .collect::<HashSet<_>>();
        let mut labels = std::collections::HashMap::new();
        paths
            .map(|path| {
                path.map(|root| {
                    labels
                        .entry(root)
                        .or_insert_with(|| {
                            let suffix = crate::app::runs::ReviewItem::project_suffix(
                                root,
                                &roots.iter().copied(),
                            );
                            gpui_kit::SharedString::from(suffix.display().to_string())
                        })
                        .clone()
                })
            })
            .collect()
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
                title: item.with_operation(self.session_title(id, item.title, cx)),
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
