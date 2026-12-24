//! Keep an explicitly started pair working while the owner uses other tabs.
use super::*;
use gpui_kit::component::tooltip::Tooltip;

impl MainView {
    pub(in crate::app) const fn visible_task_board(&self) -> Option<&TaskPanel> {
        match &self.project_tasks {
            Some(panel) if !panel.minimized() => Some(panel),
            _ => None,
        }
    }

    pub(super) fn minimize_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| panel.run.as_ref().is_some_and(AgentRun::active))
        else {
            return;
        };
        panel.placement = Placement::Background;
        let focus = panel.return_focus.take();
        self.update_composer_availability(cx);
        focus
            .as_ref()
            .unwrap_or(&self.focus_handle)
            .focus(window, cx);
        cx.notify();
    }

    pub(super) fn restore_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) {
            return;
        }
        // Only an explicit return to the board can change tabs. A provider
        // response must never move focus away from work in another tab.
        if let Some(panel) = self
            .project_tasks
            .as_ref()
            .filter(|panel| panel.minimized())
            && self.tab.key() != panel.origin.0
            && self.operation == history::Operation::Idle
            && self.loading_conversation.is_none()
            && self.open_tabs().any(|tab| {
                tab.key() == panel.origin.0
                    && tab.composer.read(cx).workspace_root().as_ref() == Some(&panel.origin.1)
            })
        {
            self.start_navigation(history::Navigation::SelectTab(panel.origin.0), window, cx);
        }
        self.close_thread_find(false, window, cx);
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| panel.minimized())
        else {
            return;
        };
        panel.placement = Placement::Dialog;
        if panel.view.page == Page::Board {
            panel.view.page = Page::Detail;
        }
        panel.return_focus = window.focused(cx);
        panel.focus.focus(window, cx);
        self.update_composer_availability(cx);
        cx.notify();
    }

    pub(in crate::app) fn background_task_bar(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let panel = self
            .project_tasks
            .as_ref()
            .filter(|panel| panel.minimized())?;
        let task = panel.selected_task()?;
        let name = panel
            .origin
            .1
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let label = if panel.error.is_some() {
            "Needs attention"
        } else if panel.saving.is_some() {
            "Saving…"
        } else if panel.run.as_ref().is_some_and(AgentRun::active) {
            if task.stage() == Stage::NeedsPlan {
                "Planning…"
            } else {
                "Reviewing…"
            }
        } else if task.stage() == Stage::NeedsDecision {
            "Ready for your decision"
        } else {
            "Task paused"
        };
        let prompt = panel.placement == Placement::ReturnPrompt(self.tab.key());
        let summary = if prompt {
            format!(
                "Close the task in {} to open this project’s tasks.",
                panel.origin.1.display()
            )
        } else {
            format!(
                "{name}  /  {}",
                task.brief().lines().next().unwrap_or_default()
            )
        };
        Some(
            h_flex()
                .id("background-project-task")
                .role(Role::Status)
                .h(px(38.))
                .px(px(12.))
                .gap(px(10.))
                .items_center()
                .flex_none()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().magenta.opacity(0.045))
                .child(
                    Icon::new(gpui_kit::assets::IconName::ListTodo)
                        .size(px(15.))
                        .text_color(cx.theme().magenta),
                )
                .child(div().font_medium().text_size(px(13.)).child(label))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .when(prompt, |text| text.text_color(cx.theme().foreground))
                        .child(summary.clone())
                        .id("background-task-summary")
                        .tooltip(move |window, cx| Tooltip::new(summary.clone()).build(window, cx)),
                )
                .child(controls::button(
                    "task-restore",
                    "View task",
                    false,
                    self.can_open_dialog(cx),
                    cx,
                    Self::restore_task,
                ))
                .into_any_element(),
        )
    }
}
