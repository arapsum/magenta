mod generation;
mod math;
mod questions;

use super::*;

#[allow(dead_code)]
impl ConversationView {
    pub(crate) fn set_bookmarks(&mut self, ids: Vec<MessageId>, cx: &mut Context<'_, Self>) {
        self.bookmarks = ids.into_iter().collect();
        cx.notify();
    }

    pub(crate) fn mark_bookmark(
        &mut self,
        id: MessageId,
        marked: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if marked {
            self.bookmarks.insert(id);
        } else {
            self.bookmarks.remove(&id);
        }
        cx.notify();
    }

    pub(crate) fn load_page(
        &mut self,
        loaded: magenta_core::ConversationPage,
        cx: &mut Context<'_, Self>,
    ) {
        self.reset_local_generation();
        self.prompts.reset();
        self.question_cursor = None;
        self.open_reply_details = None;
        self.folded_code.clear();
        self.live_commands.clear();
        self.trace_disclosure_overrides.clear();
        self.trace_entry_overrides.clear();
        self.trace_tab_selections.clear();
        if self
            .conversation
            .as_ref()
            .is_none_or(|previous| previous.id != loaded.conversation.id)
        {
            self.bookmarks.clear();
        }
        self.conversation = Some(loaded.conversation);
        self.composer
            .update(cx, |composer, cx| composer.set_thread_active(true, cx));
        self.origins = loaded
            .page
            .messages
            .iter()
            .map(|item| (item.message.id, item.generation.clone()))
            .collect();
        self.messages = loaded
            .page
            .messages
            .into_iter()
            .map(|item| Self::rendered_stored_message(item, cx))
            .collect();
        self.has_older = loaded.page.has_older;
        self.older_cursor = loaded.page.older_cursor;
        self.has_newer = loaded.page.has_newer;
        self.newer_cursor = loaded.page.newer_cursor;
        self.page_load = PageLoadState::Idle;
        self.release_unloaded_resources(cx);
        self.list_state
            .reset_with_uniform_height(self.messages.len(), px(96.));
        self.list_state.set_follow_mode(FollowMode::Normal);
        if self.has_newer {
            self.list_state.scroll_to(gpui_kit::ListOffset {
                item_ix: self.messages.len().saturating_sub(1) / 2,
                offset_in_item: px(0.),
            });
        } else {
            self.list_state.scroll_to_end();
        }
        cx.notify();
    }

    /// Projects the coordinator's live state over the currently loaded page.
    ///
    /// The coordinator owns the stream and keeps producing snapshots while the
    /// conversation is hidden. This method only updates the render projection;
    /// it never starts or stops provider work.
    pub(crate) fn apply_live_run(&mut self, snapshot: LiveRunSnapshot, cx: &mut Context<'_, Self>) {
        if self
            .conversation
            .as_ref()
            .is_some_and(|conversation| conversation.id != snapshot.conversation.id)
        {
            return;
        }

        let old_count = self.messages.len();
        let previous_streaming = self.streaming_message;
        let was_streaming = previous_streaming.is_some();
        let mut changed_indices = Vec::new();

        self.conversation = Some(snapshot.conversation);
        self.composer
            .update(cx, |composer, cx| composer.set_thread_active(true, cx));
        for live in snapshot.messages {
            self.origins
                .insert(live.message.id, live.generation.clone());
            let index = live
                .replaces
                .and_then(|id| self.messages.iter().position(|item| item.message.id == id))
                .or_else(|| {
                    self.messages
                        .iter()
                        .position(|item| item.message.id == live.message.id)
                });

            if let Some(index) = index {
                let created_at = self.messages[index].created_at;
                let sequence = live.sequence.or(self.messages[index].sequence);
                let omitted_context_messages = if live.omitted_context_messages == 0 {
                    self.messages[index].omitted_context_messages
                } else {
                    live.omitted_context_messages
                };
                Self::update_rendered_live_message(
                    &mut self.messages[index],
                    live.message,
                    created_at,
                    sequence,
                    omitted_context_messages,
                    cx,
                );
                changed_indices.push(index);
            } else {
                let mut rendered = Self::rendered_message(live.message, cx);
                rendered.sequence = live.sequence;
                rendered.created_at = live.created_at;
                rendered.omitted_context_messages = live.omitted_context_messages;
                self.messages.push(rendered);
            }
        }

        self.streaming_message = snapshot.streaming_message;
        self.generation_progress = snapshot.generation_progress;
        let clock_message = self.streaming_message.filter(|id| {
            self.generation_progress.as_ref().is_some_and(|progress| {
                progress.message_id == *id
                    && !progress.final_answer_started
                    && progress.owner_question.is_none()
            })
        });
        if previous_streaming != clock_message || clock_message.is_none() {
            self.generation_clock_task.take();
        }
        if self.generation_clock_task.is_none()
            && let Some(message_id) = clock_message
        {
            self.start_generation_clock(self.generation, message_id, cx);
        }
        // A locally streamed response can be saved through the coordinator
        // while the view still owns its review controller.
        let keep_local_review = self.generation_task.is_some()
            && (self.workspace_review_task.is_some()
                || self
                    .agent_controller
                    .as_ref()
                    .is_some_and(AgentApprovalController::has_pending_workspace_review));
        if !keep_local_review || snapshot.agent_controller.is_some() {
            self.agent_controller = snapshot.agent_controller;
            self.workspace_review_status = snapshot.workspace_review_status;
        }
        self.pending_agent_approval = snapshot.pending_agent_approval;
        self.live_commands = snapshot.live_commands;
        if self.messages.len() > old_count {
            self.list_state
                .splice(old_count..old_count, self.messages.len() - old_count);
            self.list_state
                .remeasure_items(old_count..self.messages.len());
        }
        changed_indices.sort_unstable();
        changed_indices.dedup();
        // A live snapshot only owns the current turn. Keep history out of
        // the parser even if the formula render cache already has its keys.
        self.queue_math_for_messages(
            changed_indices
                .iter()
                .copied()
                .filter(|&index| index < old_count)
                .chain(old_count..self.messages.len()),
            cx,
        );
        for index in changed_indices {
            self.list_state.remeasure_items(index..index + 1);
        }

        self.follow_live_run(was_streaming);
        cx.notify();
    }

    fn follow_live_run(&mut self, was_streaming: bool) {
        if !was_streaming && self.streaming_message.is_some() {
            self.question_cursor = None;
        }
        let follow_stream = self.question_cursor.is_none()
            && self.find_hit.is_none()
            && self.streaming_message.is_some();
        self.list_state.set_follow_mode(if follow_stream {
            FollowMode::Tail
        } else {
            FollowMode::Normal
        });
        if follow_stream && !was_streaming {
            self.list_state.scroll_to_end();
        }
    }

    pub(crate) fn earlier_cursor(&self) -> Option<magenta_core::MessageSequence> {
        self.has_older.then_some(self.older_cursor).flatten()
    }

    pub(crate) fn later_cursor(&self) -> Option<magenta_core::MessageSequence> {
        self.has_newer.then_some(self.newer_cursor).flatten()
    }

    pub(crate) const fn is_viewing_older_messages(&self) -> bool {
        self.has_newer
    }

    pub(crate) fn reveal_review_actions(&self, id: MessageId, cx: &mut Context<'_, Self>) {
        let Some(index) = self.messages.iter().position(|item| item.message.id == id) else {
            return;
        };
        if index + 1 == self.messages.len() {
            // The composer may reflow again at the compact breakpoint.
            // Follow the bottom until the user scrolls or a new snapshot arrives.
            self.list_state.set_follow_mode(FollowMode::Tail);
        } else if let Some(bounds) = self.list_state.bounds_for_item(index) {
            let overflow = bounds.bottom() - self.list_state.viewport_bounds().bottom();
            self.list_state.scroll_by(overflow.max(px(0.)));
        }
        cx.notify();
    }

    pub(crate) fn scroll_to_message(&self, id: MessageId, cx: &mut Context<'_, Self>) {
        if let Some(item_ix) = self
            .messages
            .iter()
            .position(|rendered| rendered.message.id == id)
        {
            self.list_state.scroll_to(gpui_kit::ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
            cx.notify();
        }
    }

    pub(crate) const fn attachment_preview_is_open(&self) -> bool {
        self.attachment_preview.is_some()
    }

    pub(crate) fn mark_find_hit(
        &mut self,
        id: Option<MessageId>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        self.question_cursor = None;
        self.find_hit = id.filter(|id| self.messages.iter().any(|item| item.message.id == *id));
        if let Some(id) = self.find_hit {
            self.list_state.set_follow_mode(FollowMode::Normal);
            self.scroll_to_message(id, cx);
        }
        cx.notify();
        self.find_hit.is_some()
    }

    pub(crate) fn cancel_page_load(&mut self, cx: &mut Context<'_, Self>) {
        self.page_load = PageLoadState::Idle;
        cx.notify();
    }

    pub(crate) fn set_loading_earlier(&mut self, loading: bool, cx: &mut Context<'_, Self>) {
        self.page_load = if loading {
            PageLoadState::Earlier
        } else {
            PageLoadState::Idle
        };
        cx.notify();
    }

    pub(crate) fn set_loading_newer(&mut self, loading: bool, cx: &mut Context<'_, Self>) {
        self.page_load = if loading {
            PageLoadState::Newer
        } else {
            PageLoadState::Idle
        };
        cx.notify();
    }

    pub(crate) fn prepend_page(
        &mut self,
        page: magenta_core::MessagePage,
        cx: &mut Context<'_, Self>,
    ) {
        let had_newer = self.has_newer;
        let mut anchor = self.list_state.logical_scroll_top();
        let mut earlier = Vec::new();
        for item in page.messages {
            if self
                .messages
                .iter()
                .any(|loaded| loaded.message.id == item.message.id)
            {
                continue;
            }
            self.origins
                .insert(item.message.id, item.generation.clone());
            earlier.push(Self::rendered_stored_message(item, cx));
        }
        let count = earlier.len();
        earlier.append(&mut self.messages);
        self.messages = earlier;
        let overflow = self.messages.len().saturating_sub(MAX_RENDERED_MESSAGES);
        if overflow > 0 {
            self.messages.truncate(MAX_RENDERED_MESSAGES);
        }
        self.release_unloaded_resources(cx);
        self.list_state
            .reset_with_uniform_height(self.messages.len(), px(96.));
        anchor.item_ix += count;
        anchor.item_ix = anchor.item_ix.min(self.messages.len().saturating_sub(1));
        self.list_state.scroll_to(anchor);
        self.has_older = page.has_older;
        self.older_cursor = page.older_cursor;
        self.has_newer = had_newer || overflow > 0;
        self.newer_cursor = self.messages.last().and_then(|message| message.sequence);
        self.page_load = PageLoadState::Idle;
        cx.notify();
    }

    pub(crate) fn append_page(
        &mut self,
        page: magenta_core::MessagePage,
        cx: &mut Context<'_, Self>,
    ) {
        let had_older = self.has_older;
        let mut anchor = self.list_state.logical_scroll_top();
        for item in page.messages {
            if self
                .messages
                .iter()
                .any(|loaded| loaded.message.id == item.message.id)
            {
                continue;
            }
            self.origins
                .insert(item.message.id, item.generation.clone());
            self.messages.push(Self::rendered_stored_message(item, cx));
        }
        let overflow = self.messages.len().saturating_sub(MAX_RENDERED_MESSAGES);
        if overflow > 0 {
            self.messages.drain(..overflow);
            anchor.item_ix = anchor.item_ix.saturating_sub(overflow);
        }
        self.release_unloaded_resources(cx);
        self.list_state
            .reset_with_uniform_height(self.messages.len(), px(96.));
        self.list_state.scroll_to(anchor);
        self.has_older = had_older || overflow > 0;
        self.older_cursor = self.messages.first().and_then(|message| message.sequence);
        self.has_newer = page.has_newer;
        self.newer_cursor = page.newer_cursor;
        self.page_load = PageLoadState::Idle;
        cx.notify();
    }

    pub(crate) fn new(
        composer: Entity<PromptComposer>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        struct PreviewKeysBound;
        impl gpui_kit::Global for PreviewKeysBound {}
        if !cx.has_global::<PreviewKeysBound>() {
            cx.set_global(PreviewKeysBound);
            cx.bind_keys([gpui_kit::KeyBinding::new(
                "escape",
                CloseAttachmentPreview,
                Some("AttachmentPreview"),
            )]);
        }
        let list_state =
            ListState::new(0, ListAlignment::Top, LIST_OVERDRAW).with_uniform_item_height(px(96.));
        let weak_view = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, cx| {
            let weak_view = weak_view.clone();
            cx.defer(move |cx| {
                let _ = weak_view.update(cx, |view, cx| {
                    view.reveal_prompts(cx);
                    cx.notify();
                });
            });
        });

        Self {
            reading_pane: false,
            context_change: None,
            hovered_passage: None,
            composer,
            conversation: None,
            messages: Vec::new(),
            list_state,
            annotation: AnnotationPlacement::Inline,
            prompts: navigation::PromptRail::new(window, cx),
            model_menu: ModelMenu::Closed,
            generation: 0,
            streaming_message: None,
            generation_task: None,
            generation_clock_task: None,
            generation_progress: None,
            agent_controller: None,
            workspace_review_status: None,
            workspace_review_task: None,
            pending_agent_approval: None,
            live_commands: HashMap::new(),
            activity_view: ActivityView::default(),
            trace_disclosure_overrides: HashMap::new(),
            trace_entry_overrides: HashMap::new(),
            trace_tab_selections: HashMap::new(),
            older_cursor: None,
            has_older: false,
            page_load: PageLoadState::Idle,
            newer_cursor: None,
            has_newer: false,
            origins: HashMap::new(),
            math_cache: Arc::new(MathCache::default()),
            math_tasks: HashMap::new(),
            attachment_preview: None,
            attachment_preview_focus: cx.focus_handle(),
            attachment_preview_return_focus: None,
            find_hit: None,
            question_cursor: None,
            bookmarks: HashSet::new(),
            open_reply_details: None,
            folded_code: HashSet::new(),
        }
    }

    pub(crate) fn load(&mut self, thread: ConversationThread, cx: &mut Context<'_, Self>) {
        self.reset_local_generation();
        self.open_reply_details = None;
        self.folded_code.clear();
        self.live_commands.clear();
        self.trace_disclosure_overrides.clear();
        self.trace_entry_overrides.clear();
        self.trace_tab_selections.clear();
        self.older_cursor = None;
        self.has_older = false;
        self.page_load = PageLoadState::Idle;
        self.newer_cursor = None;
        self.has_newer = false;
        self.origins.clear();
        self.conversation = Some(thread.conversation);
        self.composer
            .update(cx, |composer, cx| composer.set_thread_active(true, cx));
        self.messages = thread
            .messages
            .into_iter()
            .map(|message| Self::rendered_message(message, cx))
            .collect();
        self.queue_math_for_messages(0..self.messages.len(), cx);
        self.list_state
            .reset_with_uniform_height(self.messages.len(), px(96.));
        self.list_state.set_follow_mode(FollowMode::Normal);
        self.list_state.scroll_to_end();
        cx.notify();
    }

    fn reset_local_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.generation_task.take();
        self.generation_clock_task.take();
        self.workspace_review_task.take();
        self.streaming_message = None;
        self.generation_progress = None;
        self.agent_controller = None;
        self.workspace_review_status = None;
        self.pending_agent_approval = None;
        self.live_commands.clear();
    }

    pub(crate) fn set_generation(
        &mut self,
        generation: GenerationConfig,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(conversation) = &mut self.conversation {
            conversation.generation = generation;
            cx.notify();
        }
    }

    pub(crate) fn rename(
        &mut self,
        id: magenta_core::ConversationId,
        title: String,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(conversation) = &mut self.conversation
            && conversation.id == id
        {
            conversation.title = title;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> Option<ConversationThread> {
        Some(ConversationThread {
            conversation: self.conversation.clone()?,
            messages: self
                .messages
                .iter()
                .map(|message| message.message.clone())
                .collect(),
        })
    }

    pub(crate) const fn is_streaming(&self) -> bool {
        self.streaming_message.is_some()
    }

    pub(crate) fn request_regenerate(&self, message_id: MessageId, cx: &mut Context<'_, Self>) {
        if !self.is_streaming()
            && self.messages.iter().any(|message| {
                message.message.id == message_id
                    && message.message.status != MessageStatus::Streaming
            })
        {
            let Some(message) = self
                .messages
                .iter()
                .find(|message| message.message.id == message_id)
            else {
                return;
            };
            let failed = message.message.status == MessageStatus::Failed;
            let has_side_effects = message.message.assistant_trace.entries.iter().any(|entry| {
                entry.kind == AssistantTraceKind::Tool
                    && matches!(
                        entry.tool_name.as_deref(),
                        Some("create_file" | "apply_patch" | "run_command")
                    )
            });
            cx.emit(if has_side_effects && failed {
                ConversationViewEvent::PrepareContinue(message_id)
            } else if failed {
                ConversationViewEvent::Retry(message_id)
            } else {
                ConversationViewEvent::Regenerate(message_id)
            });
        }
    }

    pub(crate) fn request_choose_model(&self, message_id: MessageId, cx: &mut Context<'_, Self>) {
        if !self.is_streaming() {
            cx.emit(ConversationViewEvent::ChooseModelForRetry(message_id));
        }
    }

    pub(crate) fn generation_for_message(
        &self,
        message_id: MessageId,
    ) -> Option<magenta_core::GenerationConfig> {
        self.origins.get(&message_id).cloned()
    }

    pub(crate) fn conversation_generation(&self) -> Option<magenta_core::GenerationConfig> {
        self.conversation
            .as_ref()
            .map(|conversation| conversation.generation.clone())
    }

    pub(crate) fn conversation_details(&self) -> Option<Conversation> {
        self.conversation.clone()
    }

    pub(crate) fn is_agent_conversation(&self) -> bool {
        self.conversation
            .as_ref()
            .is_some_and(|conversation| conversation.mode == magenta_core::ConversationMode::Agent)
    }

    pub(super) fn rendered_message(
        message: Message,
        cx: &mut Context<'_, Self>,
    ) -> RenderedMessage {
        let (markdown, markdown_source, user_segments) = match message.role {
            MessageRole::Assistant => {
                let source = markdown::normalize_for_text_view(&message.content);
                (
                    Some(cx.new(|cx| TextViewState::markdown(&source, cx))),
                    Some(source),
                    Vec::new(),
                )
            }
            MessageRole::User => {
                let segments = RenderedUserSegment::parse(&message.content, cx);
                for segment in &segments {
                    if let RenderedUserSegment::Quote(quote) = segment {
                        let id = message.id;
                        cx.observe(quote, move |view, _, cx| {
                            if let Some(index) =
                                view.messages.iter().position(|item| item.message.id == id)
                            {
                                view.list_state.remeasure_items(index..index + 1);
                                cx.notify();
                            }
                        })
                        .detach();
                    }
                }
                (None, None, segments)
            }
        };
        RenderedMessage {
            outline: super::outline::Outline::default(),
            message,
            math_keys: Vec::new(),
            created_at: magenta_core::Timestamp(chrono::Local::now().timestamp_millis()),
            markdown,
            markdown_source,
            user_segments,
            sequence: None,
            omitted_context_messages: 0,
        }
    }

    fn update_rendered_live_message(
        rendered: &mut RenderedMessage,
        message: Message,
        created_at: Timestamp,
        sequence: Option<magenta_core::MessageSequence>,
        omitted_context_messages: usize,
        cx: &mut Context<'_, Self>,
    ) {
        let can_update_in_place = rendered.message.role == message.role
            && (message.role == MessageRole::Assistant
                || rendered.message.content == message.content);

        if can_update_in_place {
            if message.role == MessageRole::Assistant {
                let normalized = markdown::normalize_for_text_view(&message.content);
                let previous = rendered.markdown_source.as_deref().unwrap_or_default();
                let appended = normalized.strip_prefix(previous);
                // Regeneration reuses the text view, but a replacement must
                // never inherit anchors measured for the previous answer.
                if message.id != rendered.message.id || appended.is_none() {
                    rendered.outline = super::outline::Outline::default();
                }
                if rendered.markdown.is_none()
                    || rendered.markdown_source.as_deref() != Some(normalized.as_str())
                {
                    if let Some(markdown) = rendered.markdown.as_ref() {
                        markdown.update(cx, |state, cx| {
                            if let Some(delta) = appended {
                                state.push_str(delta, cx);
                            } else {
                                state.set_text(&normalized, cx);
                            }
                        });
                    } else {
                        rendered.markdown =
                            Some(cx.new(|cx| TextViewState::markdown(&normalized, cx)));
                    }
                    rendered.markdown_source = Some(normalized);
                }
            }
            rendered.message = message;
            rendered.created_at = created_at;
            rendered.sequence = sequence;
            rendered.omitted_context_messages = omitted_context_messages;
            return;
        }

        let mut replacement = Self::rendered_message(message, cx);
        replacement.created_at = created_at;
        replacement.sequence = sequence;
        replacement.omitted_context_messages = omitted_context_messages;
        *rendered = replacement;
    }

    fn rendered_stored_message(
        item: magenta_core::StoredMessage,
        cx: &mut Context<'_, Self>,
    ) -> RenderedMessage {
        let sequence = item.sequence;
        let created_at = item.created_at;
        let omitted_context_messages = item.omitted_context_messages;
        let mut rendered = Self::rendered_message(item.message, cx);
        rendered.sequence = Some(sequence);
        rendered.created_at = created_at;
        rendered.omitted_context_messages = omitted_context_messages;
        rendered
    }

    fn release_unloaded_resources(&mut self, cx: &Context<'_, Self>) {
        if self
            .open_reply_details
            .is_some_and(|id| !self.messages.iter().any(|message| message.message.id == id))
        {
            self.open_reply_details = None;
        }
        self.question_cursor = self
            .question_cursor
            .filter(|id| self.messages.iter().any(|item| item.message.id == *id));
        self.folded_code
            .retain(|(id, _)| self.messages.iter().any(|item| item.message.id == *id));
        self.origins.retain(|id, _| {
            self.messages
                .iter()
                .any(|message| message.message.id == *id)
        });
        self.trace_entry_overrides.retain(|(message_id, _), _| {
            self.messages
                .iter()
                .any(|message| message.message.id == *message_id)
        });
        self.trace_disclosure_overrides.retain(|message_id, _| {
            self.messages
                .iter()
                .any(|message| message.message.id == *message_id)
        });
        self.trace_tab_selections.retain(|message_id, _| {
            self.messages
                .iter()
                .any(|message| message.message.id == *message_id)
        });
        self.reset_math(cx);
    }

    pub(super) fn trim_oldest_to_limit(&mut self, cx: &Context<'_, Self>) -> usize {
        let overflow = self.messages.len().saturating_sub(MAX_RENDERED_MESSAGES);
        if overflow == 0 {
            return 0;
        }
        self.messages.drain(..overflow);
        self.has_older = true;
        self.older_cursor = self.messages.first().and_then(|message| message.sequence);
        self.release_unloaded_resources(cx);
        overflow
    }
}
