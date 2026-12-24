use gpui_kit::component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use gpui_kit::{Context, Task, Window};
use magenta_application::TitleConversationError;
use magenta_core::{ConversationId, GenerationConfig, PendingTitle};

use super::MainView;

pub(in crate::app) enum TitleRequest {
    Opening(PendingTitle),
    AfterReply(GenerationConfig),
    Manual,
}

pub(in crate::app) struct TitleTask {
    _worker: Task<()>,
    after_reply: Option<GenerationConfig>,
}

impl MainView {
    pub(in crate::app) fn request_title(
        &mut self,
        id: ConversationId,
        request: TitleRequest,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.close_requested.is_requested() || self.account_state.connected().is_none() {
            return;
        }
        if let Some(active) = self.title_tasks.get_mut(&id) {
            // The reply and the first title stream run concurrently. If the
            // reply wins, keep one retry in reserve until the title finishes.
            if let TitleRequest::AfterReply(generation) = request {
                active.after_reply = Some(generation);
            }
            return;
        }
        if !matches!(request, TitleRequest::Opening(_))
            && self.sidebar.read(cx).title_pending(id) == Some(false)
        {
            return;
        }
        let manual = matches!(request, TitleRequest::Manual);
        let history = self.history.clone();
        let workflow = self.send_message.clone();
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_naming(id, true, cx));
        let worker = cx.spawn_in(window, async move |view, window| {
            let result = async {
                let pending = if let TitleRequest::Opening(pending) = request {
                    pending
                } else {
                    let Some(mut pending) = history.pending_title(id).await? else {
                        return Ok(None);
                    };
                    if let TitleRequest::AfterReply(generation) = request {
                        if generation.provider != pending.generation.provider {
                            return Ok(None);
                        }
                        pending.generation = generation;
                    }
                    pending
                };
                let allowed = view
                    .update_in(window, |main, _, cx| {
                        main.account_state
                            .connected()
                            .is_some_and(|account| account.provider == pending.generation.provider)
                            && main.generation_available(&pending.generation, cx)
                    })
                    .unwrap_or(false);
                if !allowed || pending.opening_prompt.trim().is_empty() {
                    return Ok(None);
                }
                workflow
                    .generate_title(
                        id,
                        &pending.opening_prompt,
                        pending.current,
                        pending.generation,
                    )
                    .await
            }
            .await;
            _ = view.update_in(window, |main, window, cx| {
                main.finish_title(id, manual, result, window, cx);
            });
        });
        self.title_tasks.insert(
            id,
            TitleTask {
                _worker: worker,
                after_reply: None,
            },
        );
    }

    fn finish_title(
        &mut self,
        id: ConversationId,
        manual: bool,
        result: Result<Option<String>, TitleConversationError>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let retry = self
            .title_tasks
            .remove(&id)
            .and_then(|task| task.after_reply);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_naming(id, false, cx));
        if let Ok(Some(title)) = result {
            self.apply_conversation_title(id, title, cx);
            self.refresh_summaries(window, cx);
            return;
        }
        if let Err(error) = &result {
            tracing::debug!(operation = "conversation.generate_title", %error, "title remains pending");
            if let Some(generation) = retry {
                self.request_title(id, TitleRequest::AfterReply(generation), window, cx);
                return;
            }
        }
        if manual {
            let message = if result.is_err() {
                "Your chat is unchanged. Try again when the connection is available or use Rename."
            } else {
                "Check that the original model is available and the chat still needs a title."
            };
            window.push_notification(
                Notification::new()
                    .title("Couldn’t generate a title")
                    .message(message)
                    .with_type(NotificationType::Warning)
                    .autohide(true),
                cx,
            );
        }
    }

    pub(super) fn apply_conversation_title(
        &mut self,
        id: ConversationId,
        title: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.response_runs.rename_conversation(id, &title);
        if let Some(tab) = self.tab_for_conversation(id) {
            tab.conversation.update(cx, |conversation, cx| {
                conversation.rename(id, title.clone(), cx);
            });
        }
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.apply_title(id, title, cx);
        });
        cx.notify();
    }
}
