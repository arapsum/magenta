use super::*;

impl ConversationView {
    pub(in crate::components::conversation) fn resolve_workspace_review(
        &mut self,
        message_id: MessageId,
        action: WorkspaceReviewAction,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(controller) = self.agent_controller.clone() else {
            return;
        };
        if self.streaming_message.is_some()
            || matches!(
                self.workspace_review_status,
                Some((_, WorkspaceReviewStatus::Running(_)))
            )
        {
            return;
        }
        let pending = controller.is_workspace_review_for(message_id);
        let failed = self.workspace_review_status.is_some_and(|(id, status)| {
            id == message_id && matches!(status, WorkspaceReviewStatus::Failed(_))
        });
        if (!pending && !failed) || !action.is_available(pending, failed) {
            return;
        }
        if self.generation_task.is_none() {
            cx.emit(ConversationViewEvent::ResolveWorkspaceReview(
                message_id, action,
            ));
            return;
        }

        self.set_workspace_review_status(
            message_id,
            Some(WorkspaceReviewStatus::Running(action)),
            cx,
        );
        self.workspace_review_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = action.execute(&controller).await;

            _ = view.update_in(window, |view, _, cx| {
                view.workspace_review_task.take();
                let status = match result {
                    Ok(()) => {
                        if !controller.has_pending_workspace_review() {
                            view.agent_controller.take();
                            view.generation_task.take();
                        }
                        if action != WorkspaceReviewAction::Finish {
                            cx.emit(ConversationViewEvent::WorkspaceInvalidated);
                        }
                        None
                    }
                    Err(error) => {
                        tracing::error!(message_id = message_id.0, ?action, %error, "workspace review failed");
                        Some(WorkspaceReviewStatus::Failed(action))
                    }
                };
                view.set_workspace_review_status(message_id, status, cx);
            });
        }));
    }

    fn set_workspace_review_status(
        &mut self,
        message_id: MessageId,
        status: Option<WorkspaceReviewStatus>,
        cx: &mut Context<'_, Self>,
    ) {
        self.workspace_review_status = status.map(|status| (message_id, status));
        self.remeasure_message(message_id);
        cx.notify();
    }

    pub(crate) fn start_agent_generation(
        &mut self,
        pending: PendingAgentGeneration,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let PendingAgentGeneration {
            conversation,
            user_message,
            assistant_message,
            stream,
            controller,
            user_sequence,
            assistant_sequence,
            context_report,
        } = pending;
        let provider_id = conversation.generation.provider.clone();

        self.cancel_generation(cx);

        let user = Self::rendered_message(user_message, cx);
        if self.conversation.is_some() {
            self.origins
                .insert(assistant_message.id, conversation.generation);
        }

        let assistant = Self::rendered_message(assistant_message, cx);
        let old_count = self.messages.len();
        let assistant_id = assistant.message.id;

        self.messages.push(user);
        self.messages.push(assistant);

        self.set_pending_metadata(
            self.messages[old_count].message.id,
            user_sequence,
            assistant_id,
            assistant_sequence,
            context_report.omitted_messages,
            cx,
        );

        if self.trim_oldest_to_limit(cx) == 0 {
            self.list_state.splice(old_count..old_count, 2);
        } else {
            self.list_state
                .reset_with_uniform_height(self.messages.len(), px(96.));
        }
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        self.agent_controller = Some(controller);
        self.begin_agent_stream(assistant_id, provider_id, stream, window, cx);
        cx.notify();
    }

    pub(crate) fn start_agent_retry(
        &mut self,
        pending: PendingAgentGeneration,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let PendingAgentGeneration {
            conversation,
            assistant_message,
            stream,
            controller,
            assistant_sequence,
            context_report,
            ..
        } = pending;

        self.cancel_generation(cx);
        self.conversation = Some(conversation.clone());
        self.origins
            .insert(assistant_message.id, conversation.generation.clone());

        let assistant = Self::rendered_message(assistant_message, cx);
        let old_count = self.messages.len();
        let assistant_id = assistant.message.id;

        self.messages.push(assistant);

        self.set_pending_metadata(
            MessageId(0),
            magenta_core::MessageSequence(0),
            assistant_id,
            assistant_sequence,
            context_report.omitted_messages,
            cx,
        );

        if self.trim_oldest_to_limit(cx) == 0 {
            self.list_state.splice(old_count..old_count, 1);
        } else {
            self.list_state
                .reset_with_uniform_height(self.messages.len(), gpui_kit::px(96.));
        }
        self.list_state.set_follow_mode(gpui_kit::FollowMode::Tail);
        self.list_state.scroll_to_end();
        self.agent_controller = Some(controller);
        self.begin_agent_stream(
            assistant_id,
            conversation.generation.provider,
            stream,
            window,
            cx,
        );
        cx.notify();
    }

    fn begin_agent_stream(
        &mut self,
        assistant_id: MessageId,
        provider_id: ProviderId,
        stream: AgentRunStream,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;

        self.streaming_message = Some(assistant_id);
        self.generation_progress = Some(GenerationProgress::new(
            assistant_id,
            provider_id.clone(),
            self.origins.get(&assistant_id).cloned(),
        ));

        self.start_generation_clock(generation, assistant_id, cx);
        self.generation_task = Some(cx.spawn_in(window, async move |view, window| {
            let mut completed = None;
            let mut stream = stream;

            while let Some(event) = stream.next().await {
                let event = match event {
                    Ok(event) => event,
                    Err(error) => {
                        _ = view.update_in(window, |view, window, cx| {
                            view.fail_stream(generation, assistant_id, &error, window, cx);
                        });
                        return;
                    }
                };
                let Ok(control) = view.update_in(window, |view, _, cx| {
                    view.apply_agent_event(generation, assistant_id, event, cx)
                }) else {
                    return;
                };
                if let AgentStreamControl::Completed(outcome) = control {
                    completed = Some(outcome);
                    break;
                }
            }

            if let Some(outcome) = completed {
                _ = view.update_in(window, |view, _, cx| {
                    view.finish_stream(generation, assistant_id, outcome, cx);
                });
            } else {
                let error = ProviderError::with_kind(
                    provider_id,
                    magenta_core::ProviderErrorKind::IncompleteResponse,
                    IncompleteGeneration,
                );
                _ = view.update_in(window, |view, window, cx| {
                    view.fail_stream(generation, assistant_id, &error, window, cx);
                });
            }
        }));
        cx.emit(ConversationViewEvent::GenerationStarted);
    }

    fn apply_agent_event(
        &mut self,
        generation: u64,
        assistant_id: MessageId,
        event: AgentRunEvent,
        cx: &mut Context<'_, Self>,
    ) -> AgentStreamControl {
        match event {
            AgentRunEvent::Started => self.mark_provider_started(generation, assistant_id, cx),
            AgentRunEvent::TextDelta(chunk) => {
                self.push_stream_chunk_phase(generation, assistant_id, &chunk, None, cx);
            }
            AgentRunEvent::TextDeltaWithPhase { delta, phase } => {
                self.push_stream_chunk_phase(generation, assistant_id, &delta, Some(phase), cx);
            }
            AgentRunEvent::ReasoningSummaryStarted { key, title } => {
                self.update_reasoning_trace(generation, assistant_id, key, title, None, cx);
            }
            AgentRunEvent::ReasoningSummaryDelta { key, delta } => {
                self.update_reasoning_trace(
                    generation,
                    assistant_id,
                    key,
                    "Thinking",
                    Some(delta),
                    cx,
                );
            }
            AgentRunEvent::ReasoningSummaryCompleted { key, text } => {
                self.complete_reasoning_trace(generation, assistant_id, key, text, cx);
            }
            AgentRunEvent::ToolCall(call) => {
                self.update_tool_trace(
                    generation,
                    assistant_id,
                    ToolTraceUpdate {
                        call_id: call.id,
                        tool_name: call.name,
                        status: AssistantTraceStatus::Requested,
                        input: Some(call.arguments),
                        output: None,
                    },
                    cx,
                );
            }
            AgentRunEvent::ApprovalRequired(approval) => {
                self.apply_approval_event(generation, assistant_id, approval, cx);
            }
            // Live project turns route owner questions through ResponseRunCoordinator.
            AgentRunEvent::OwnerQuestion(_) => {}
            AgentRunEvent::ToolResult(result) => {
                self.apply_tool_result_event(generation, assistant_id, &result, cx);
            }
            AgentRunEvent::WorkspaceChange(change) => {
                cx.emit(ConversationViewEvent::WorkspaceChange(change));
            }
            AgentRunEvent::CommandStarted { call_id, command } => {
                self.live_commands.insert(
                    (assistant_id, call_id.clone()),
                    LiveCommand {
                        stdout: String::new(),
                        stderr: String::new(),
                        result: None,
                    },
                );
                self.update_tool_trace(
                    generation,
                    assistant_id,
                    ToolTraceUpdate {
                        call_id,
                        tool_name: "run_command".to_owned(),
                        status: AssistantTraceStatus::Running,
                        input: Some(command.display()),
                        output: None,
                    },
                    cx,
                );
                self.list_state.remeasure_items(0..self.messages.len());
                cx.notify();
            }
            AgentRunEvent::CommandOutput {
                call_id,
                stream,
                chunk,
            } => {
                let updated = if let Some(command) =
                    self.live_commands.get_mut(&(assistant_id, call_id.clone()))
                {
                    let output = match stream {
                        WorkspaceCommandOutputStream::Stdout => &mut command.stdout,
                        WorkspaceCommandOutputStream::Stderr => &mut command.stderr,
                    };
                    super::trace::append_bounded(output, &chunk);
                    true
                } else {
                    false
                };
                if updated {
                    self.append_tool_trace_output(generation, assistant_id, &call_id, &chunk, cx);
                    self.list_state.remeasure_items(0..self.messages.len());
                    cx.notify();
                }
            }
            AgentRunEvent::WorkspaceInvalidated => {
                cx.emit(ConversationViewEvent::WorkspaceInvalidated);
            }
            AgentRunEvent::Completed(outcome) => return AgentStreamControl::Completed(outcome),
        }
        AgentStreamControl::Continue
    }

    fn apply_approval_event(
        &mut self,
        generation: u64,
        assistant_id: MessageId,
        approval: magenta_core::AgentApprovalRequest,
        cx: &mut Context<'_, Self>,
    ) {
        self.pending_agent_approval = Some((assistant_id, approval.clone()));

        let detail = match &approval.subject {
            AgentApprovalSubject::Workspace { diff, .. } => diff.clone().unwrap_or_default(),
            AgentApprovalSubject::Command(command) => command.display(),
        };
        self.update_tool_trace(
            generation,
            assistant_id,
            ToolTraceUpdate {
                call_id: approval.tool_call_id,
                tool_name: approval.tool_name,
                status: AssistantTraceStatus::AwaitingApproval,
                input: Some(detail),
                output: Some(approval.reason),
            },
            cx,
        );
    }

    fn apply_tool_result_event(
        &mut self,
        generation: u64,
        assistant_id: MessageId,
        result: &AgentToolOutput,
        cx: &mut Context<'_, Self>,
    ) {
        let tool_name = self.tool_name_for_result(assistant_id, &result.call_id);

        if tool_name == "run_command"
            && let Ok(command_result) =
                serde_json::from_str::<WorkspaceCommandResult>(&result.output)
            && let Some(command) = self
                .live_commands
                .get_mut(&(assistant_id, result.call_id.clone()))
        {
            command.stdout.clone_from(&command_result.stdout);
            command.stderr.clone_from(&command_result.stderr);
            command.result = Some(command_result);
        }

        self.pending_agent_approval = None;
        let output = if tool_name == "run_command" {
            self.live_commands
                .get(&(assistant_id, result.call_id.clone()))
                .map_or_else(
                    || result.output.clone(),
                    |command| match (command.stdout.is_empty(), command.stderr.is_empty()) {
                        (false, false) => format!("{}\n{}", command.stdout, command.stderr),
                        (false, true) => command.stdout.clone(),
                        (true, false) => command.stderr.clone(),
                        (true, true) => result.output.clone(),
                    },
                )
        } else {
            result.output.clone()
        };
        let status = if result.is_error {
            if result.output.to_ascii_lowercase().contains("reject") {
                AssistantTraceStatus::Rejected
            } else {
                AssistantTraceStatus::Failed
            }
        } else {
            AssistantTraceStatus::Completed
        };
        self.update_tool_trace(
            generation,
            assistant_id,
            ToolTraceUpdate {
                call_id: result.call_id.clone(),
                tool_name,
                status,
                input: None,
                output: Some(output),
            },
            cx,
        );
    }
}
