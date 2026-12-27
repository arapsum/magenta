use super::*;
use gpui_kit::{
    RenderOnce, ScrollHandle,
    component::scroll::{Scrollbar, ScrollbarMode},
};

/// Keep context, the decision and the draft independently reachable on
/// short displays. Reveal a section only on entry so paging through the
/// command never drags the outer viewport back to the top.
#[derive(IntoElement)]
pub(super) struct ShortPermissionPane {
    pub(super) id: MessageId,
    pub(super) context: gpui_kit::Div,
    pub(super) decision: AnyElement,
    pub(super) composer: AnyElement,
}

impl RenderOnce for ShortPermissionPane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(("short-permission", self.id.0), cx, |window, cx| {
            let scroll = ScrollHandle::new();
            let first = scroll.clone();
            // GPUI needs the first layout before it can reveal a child.
            window.defer(cx, move |w, _| {
                first.scroll_to_item(1);
                w.refresh();
            });
            let sections: [_; 3] = std::array::from_fn(|index| {
                let focus = cx.focus_handle().tab_stop(false);
                let target = scroll.clone();
                let subscription = window.on_focus_in(&focus, cx, move |window, _| {
                    target.scroll_to_item(index);
                    window.refresh();
                });
                (focus, subscription)
            });
            (scroll, sections)
        });
        let (scroll, sections) = state.read(cx);
        let context = self.context.into_any_element();
        v_flex()
            .id("short-permission-pane")
            .size_full()
            .min_h_0()
            .px(px(14.))
            .gap(px(12.))
            .text_size(visual::body_size(cx))
            .line_height(visual::body_leading(cx))
            .font_family(crate::settings::reading_font(cx))
            .track_scroll(scroll)
            .overflow_y_scroll()
            .children(
                [context, self.decision, self.composer]
                    .into_iter()
                    .zip(sections)
                    .enumerate()
                    .map(|(index, (part, (focus, _)))| {
                        div()
                            .id(("section", index))
                            .track_focus(focus)
                            .w_full()
                            .flex_none()
                            .py(px(4.))
                            .child(part)
                    }),
            )
            .vertical_scrollbar(scroll)
    }
}

/// Each request owns its reading position. The compact summary and full
/// permission page must scroll independently when shown side by side.
#[derive(IntoElement)]
struct PermissionReader {
    id: gpui_kit::ElementId,
    name: &'static str,
    label: &'static str,
    body: gpui_kit::Div,
}

impl PermissionReader {
    fn new(
        run: &ResponseRun,
        request: &AgentApprovalRequest,
        name: &'static str,
        label: &'static str,
        body: gpui_kit::Div,
    ) -> Self {
        let message = gpui_kit::ElementId::from((name, run.assistant_id().0));
        Self {
            id: (message, request.request_id.clone()).into(),
            name,
            label,
            body,
        }
    }
}

impl RenderOnce for PermissionReader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window
            .use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let ring = cx.theme().ring;
        let scope_height =
            (MainView::content_size(window).height - px(424.)).clamp(px(68.), px(145.));
        self.body
            .when(self.name == "command-scope", |v| {
                v.max_h(scope_height).pr(px(10.))
            })
            .id(self.id)
            .debug_selector(move || self.name.into())
            .role(gpui_kit::Role::Group)
            .aria_label(self.label)
            .focusable()
            .tab_stop(true)
            .border_1()
            .border_color(cx.theme().transparent)
            .focus_visible(move |v| v.border_color(ring))
            .track_scroll(&scroll)
            .overflow_y_scroll()
            // The surrounding dock scrolls separately. Keep a thumb on the
            // request itself while there is more scope to inspect. Use the
            // scroll handle's viewport, which includes the focus border.
            .child(
                div().absolute().inset_0().child(
                    Scrollbar::vertical(&scroll)
                        .id("permission-scrollbar")
                        .mode(ScrollbarMode::Always),
                ),
            )
            .on_key_down(move |event, window, cx| {
                let before = scroll.offset();
                visual::page_scroll(event, &scroll, cx);
                if scroll.offset() != before {
                    window.refresh();
                }
            })
    }
}

impl MainView {
    pub(super) fn permission_beside_source(
        &self,
        request: &AgentApprovalRequest,
        cx: &App,
    ) -> bool {
        matches!(request.subject, AgentApprovalSubject::Command(_))
            && self.tab.workbench_open
            && self.tab.workbench.as_ref().is_some_and(|panel| {
                let panel = panel.read(cx);
                !panel.expanded_view()
                    && panel.section() == WorkbenchSection::Files
                    && panel.project_git().is_some_and(|(root, _)| {
                        Some(root) == self.tab.composer.read(cx).workspace_root()
                    })
            })
    }

    pub(super) fn permission_page(
        &self,
        run: &ResponseRun,
        request: &AgentApprovalRequest,
        link: &Connection,
        cx: &Context<'_, Self>,
    ) -> Option<(AnyElement, Option<AnyElement>, AnyElement)> {
        let folder = run.conversation.workspace_root.as_ref()?;
        let theme = cx.theme();
        let (detail, jump) = match &request.subject {
            AgentApprovalSubject::Workspace {
                path,
                diff,
                protected_read,
            } => {
                let heading = if *protected_read {
                    "Allow access to this protected file?"
                } else {
                    "Allow this workspace operation?"
                };
                let detail = v_flex()
                    .p(px(48.))
                    .gap(px(24.))
                    .text_size(px(18.))
                    .child(
                        h_flex()
                            .gap(px(12.))
                            .text_color(theme.warning)
                            .child(Icon::new(Glyph::ShieldAlert))
                            .child("Permission required"),
                    )
                    .child(div().text_size(px(33.)).font_semibold().child(heading))
                    .child(request.reason.clone())
                    .child(
                        visual::decision(cx)
                            .p(px(24.))
                            .gap(px(14.))
                            .child(request.tool_name.clone())
                            .child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .child(folder.display().to_string()),
                            )
                            .child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .font_semibold()
                                    .child(path.clone()),
                            ),
                    )
                    .when_some(diff.as_ref(), |v, d| {
                        v.child(
                            div()
                                .font_family(theme.mono_font_family.clone())
                                .p(px(18.))
                                .bg(theme.background)
                                .child(d.clone()),
                        )
                    });
                (detail.into_any_element(), None)
            }
            AgentApprovalSubject::Command(command) => (
                Self::command_detail(command, folder, request, link, cx),
                self.command_source(run.assistant_id(), command, folder, link, cx),
            ),
        };
        let main = v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(px(56.))
                    .items_center()
                    .gap(px(18.))
                    .px(px(18.))
                    .bg(theme.secondary)
                    .child(tabbable_button(
                        Button::new("permission-inbox")
                            .ghost()
                            .icon(IconName::ChevronLeft)
                            .label("Review inbox")
                            .on_click(cx.listener(|m, _, w, cx| m.open_review_inbox(w, cx))),
                        true,
                    ))
                    .child("/")
                    .child("Permission request"),
            )
            .child(PermissionReader::new(
                run,
                request,
                "permission-page",
                "Permission request details",
                div().flex_1().min_h_0().child(detail),
            ))
            .into_any_element();
        Some((main, jump, Self::permission_decision(run, request, cx)))
    }
    fn command_detail(
        command: &magenta_core::WorkspaceCommand,
        folder: &std::path::Path,
        request: &AgentApprovalRequest,
        link: &Connection,
        cx: &App,
    ) -> AnyElement {
        let cwd = if command.cwd == "." {
            folder.to_path_buf()
        } else {
            folder.join(&command.cwd)
        };
        let from = link.from.clone();
        let theme = cx.theme();
        let row = |key: &'static str, text: String| {
            h_flex()
                .gap(px(14.))
                .py(px(16.))
                .border_t_1()
                .border_color(theme.border)
                .items_start()
                .child(
                    div()
                        .w(px(222.))
                        .min_w_0()
                        .text_color(theme.muted_foreground)
                        .child(key),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .when(key == "Working directory", |e| {
                            e.font_family(theme.mono_font_family.clone()).font_medium()
                        })
                        .child(text),
                )
        };
        let detail=v_flex().w_full().px(px(40.)).py(px(24.)).gap(px(24.)).text_size(px(17.))
            .child(v_flex().p(px(22.)).gap(px(16.))
                .child(h_flex().gap(px(12.)).items_center().font_semibold().text_color(theme.warning).child(Icon::new(Glyph::ShieldAlert).size(px(26.))).child("Permission required"))
                .child(div().text_size(px(34.)).line_height(px(44.)).font_family(crate::settings::display_font(cx)).font_bold().child("Allow Magenta to run this command?"))
                .child(div().text_color(theme.muted_foreground).text_size(px(19.)).child("The agent is paused. This command hasn’t run yet.")))
            .child(h_flex().mx(px(22.)).items_center().p(px(28.)).gap(px(28.)).rounded(px(14.)).bg(theme.tab_bar_segmented).shadow(visual::inset(cx))
                .child(Icon::new(Glyph::Terminal).size(px(24.)))
                .child(div().min_w_0().font_family(theme.mono_font_family.clone()).text_size(px(22.)).line_height(px(32.)).child(command.display())
                  .on_prepaint(move|b,_,_|from.set(Some(b)))))
            .child(v_flex().p(px(24.)).rounded(px(14.)).bg(theme.tab_bar).shadow(visual::elevation(visual::Elevation::Composer,cx))
                .child(div().mb(px(16.)).font_semibold().text_size(px(21.)).child("Access for this run"))
                .child(row("Working directory",cwd.display().to_string()))
                .child(row("File access","No file restriction reported.".to_owned()))
                .child(row("Network","No network restriction reported.".to_owned()))
                .child(row("Duration",format!("Once, up to {} seconds. Future commands need approval.",command.timeout_seconds))))
            .child(div().debug_selector(|| "permission-warning".into()).mx(px(22.)).mt(px(20.)).text_size(px(16.)).text_color(theme.muted_foreground)
                .child(format!("{} This runs project code and imported modules. Inspect the command before allowing it.",request.reason)));
        detail.into_any_element()
    }

    fn command_source(
        &self,
        id: MessageId,
        command: &magenta_core::WorkspaceCommand,
        folder: &std::path::Path,
        link: &Connection,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let theme = cx.theme();
        let bench = self.tab.workbench.as_ref()?.read(cx);
        if bench.project_git()?.0 != folder {
            return None;
        }
        command
            .args
            .iter()
            .find(|arg| {
                bench.known_source(arg)
                    && !arg.starts_with('-')
                    && arg.contains('/')
                    && std::path::Path::new(arg)
                        .components()
                        .all(|p| matches!(p, std::path::Component::Normal(_)))
                    && command.cwd == "."
            })
            .map(|file| {
                let path = file.clone();
                let to = link.to.clone();
                let root = folder.to_path_buf();
                tabbable_button(
                    Button::new("inspect-command")
                        .ghost()
                        .p_0()
                        .child(
                            div()
                                .pl(px(20.))
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.magenta)
                                .text_size(px(16.))
                                .child(format!("Inspect {path} ↗"))
                                .on_prepaint(move |b, _, _| to.set(Some(b))),
                        )
                        .on_click(cx.listener(move |m, _, w, cx| {
                            if m.tab
                                .id
                                .and_then(|t| m.response_runs.run_for_conversation(t))
                                .is_some_and(|r| r.assistant_id() == id)
                                && let Some(bench) = &m.tab.workbench
                                && bench.update(cx, |b, cx| {
                                    b.quick_open(&root, path.clone(), None, w, cx)
                                })
                            {
                                m.dock.review.raw = Some(id);
                                m.tab.workbench_open = true;
                                cx.notify();
                            } else {
                                use gpui_kit::component::{
                                    WindowExt as _, notification::Notification,
                                };
                                w.push_notification(
                                    Notification::new()
                                        .title("Couldn’t open the referenced file")
                                        .message("Check the project folder and try again.")
                                        .autohide(true),
                                    cx,
                                );
                            }
                        })),
                    true,
                )
                .into_any_element()
            })
    }
    fn command_scope(
        run: &ResponseRun,
        request: &AgentApprovalRequest,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        let theme = cx.theme();
        match &request.subject {
            AgentApprovalSubject::Command(command) => {
                run.conversation.workspace_root.as_ref().map(|root| {
                    let cwd = if command.cwd == "." {
                        root.clone()
                    } else {
                        root.join(&command.cwd)
                    };
                    let content = v_flex()
                        .gap(px(6.))
                        .w_full()
                        .flex_none()
                        .child(
                            div()
                                .debug_selector(|| "requested-command".into())
                                .font_family(theme.mono_font_family.clone())
                                .text_size(px(15.))
                                .rounded(px(9.))
                                .px(px(12.))
                                .py(px(9.))
                                .bg(theme.tab_bar_segmented)
                                .shadow(visual::inset(cx))
                                .child(command.display()),
                        )
                        .child(
                            div()
                                .debug_selector(|| "requested-directory".into())
                                .text_size(px(14.))
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "{} · Up to {} seconds",
                                    cwd.display(),
                                    command.timeout_seconds
                                )),
                        );
                    PermissionReader::new(
                        run,
                        request,
                        "command-scope",
                        "Requested command and working directory",
                        div().child(content),
                    )
                })
            }
            AgentApprovalSubject::Workspace { .. } => None,
        }
    }

    pub(super) fn permission_decision(
        run: &ResponseRun,
        request: &AgentApprovalRequest,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = run.assistant_id();
        let theme = cx.theme();
        let (question, scope) = match request.subject {
            AgentApprovalSubject::Command(_) => (
                "Allow this command once?",
                "Runs project code and may write files. No network restriction reported. Deny skips this command.",
            ),
            AgentApprovalSubject::Workspace {
                protected_read: true,
                ..
            } => (
                "Allow this read once?",
                "The agent will receive the contents of this protected file.",
            ),
            AgentApprovalSubject::Workspace { .. } => (
                "Allow this operation?",
                "Allow once covers only the request shown. Deny skips this operation.",
            ),
        };
        let details = Self::command_scope(run, request, cx);
        let btn = |key: &'static str, label: &'static str, decision: AgentApprovalDecision| {
            let target = request.request_id.clone();
            let enabled = run.controller.is_some();
            let b = Button::new(key)
                .debug_selector(move || key.into())
                .label(label)
                .disabled(!enabled)
                .rounded(px(9.))
                .h(px(46.))
                .flex_1()
                .when(
                    decision == AgentApprovalDecision::Approve,
                    gpui_kit::component::button::ButtonVariants::primary,
                )
                .on_click(cx.listener(move |m, _, _, cx| {
                    m.decide_agent_approval(id, &target, decision, cx);
                }));
            tabbable_button(b, enabled).raised(true)
        };
        visual::decision(cx)
            .w_full()
            .flex_none()
            .min_h(px(208.))
            .p(px(16.))
            .gap(px(14.))
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap(px(7.))
                    .text_color(theme.warning)
                    .font_semibold()
                    .child(Icon::new(Glyph::ShieldAlert).size(px(17.)))
                    .child("Paused · Awaiting permission"),
            )
            .child(div().font_semibold().text_size(px(19.)).child(question))
            .children(details)
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .text_size(px(16.))
                    .child(scope),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(12.))
                    .child(btn("deny-command", "Deny", AgentApprovalDecision::Reject))
                    .child(btn(
                        "allow-once",
                        "Allow once",
                        AgentApprovalDecision::Approve,
                    )),
            )
            .when(
                request.can_approve_for_run
                    && matches!(
                        request.subject,
                        AgentApprovalSubject::Workspace {
                            protected_read: false,
                            ..
                        }
                    ),
                |v| {
                    v.child(btn(
                        "allow-run",
                        "Allow workspace edits for this run",
                        AgentApprovalDecision::ApproveWorkspaceEditsForRun,
                    ))
                },
            )
            .into_any_element()
    }

    pub(in crate::app) fn return_to_request(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let run = self.response_runs.run_for_conversation(self.tab.id?)?;
        let id = run.assistant_id();
        if self.dock.review.raw != Some(id)
            || run.pending_approval.is_none()
            || self.coding_agents.visible()
        {
            return None;
        }
        Some(
            tabbable_button(
                Button::new("return-to-request")
                    .label("Return to permission request")
                    .icon(IconName::ChevronLeft)
                    .on_click(cx.listener(move |m, _, _, cx| {
                        if m.dock.review.raw == Some(id) {
                            m.dock.review.raw = None;
                            cx.notify();
                        }
                    })),
                true,
            )
            .into_any_element(),
        )
    }
}
