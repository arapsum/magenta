use super::*;
use magenta_agents::Transport;

fn symbol(p: &Profile) -> Icon {
    Icon::new(if p.transport == Transport::Terminal {
        Glyph::Terminal
    } else {
        Glyph::Bot
    })
}

impl MainView {
    fn catalog_action(
        &mut self,
        action: CatalogAction,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(c) = &mut self.configuration else {
            return;
        };
        let matches: Vec<_> = c.matches(cx).collect();
        let Some(row) = matches.iter().position(|&i| i == c.selected) else {
            return;
        };
        match action {
            CatalogAction::Open => c.show_profile(c.selected, w, cx),
            CatalogAction::Previous | CatalogAction::Next => {
                let next = if action == CatalogAction::Next {
                    (row + 1).min(matches.len() - 1)
                } else {
                    row.saturating_sub(1)
                };
                c.selected = matches[next];
                c.scroll.scroll_to_item(next);
            }
        }
        cx.notify();
    }

    pub(super) fn configuration_agents(
        &self,
        c: &Configuration,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let selected = c.matches(cx).find(|&i| i == c.selected);
        let mut content = h_flex().size_full().items_stretch().min_w_0();
        if !compact || !c.detail || selected.is_none() {
            let list = v_flex()
                .key_context("AgentSearch")
                .on_action(cx.listener(|main, action: &CatalogAction, w, cx| {
                    main.catalog_action(*action, w, cx);
                }))
                .h_full()
                .min_h_0()
                .min_w_0()
                .when(compact, gpui_kit::Styled::flex_1)
                .when(!compact, |l| {
                    l.w(px(272.))
                        .flex_none()
                        .border_r_1()
                        .border_color(cx.theme().border)
                })
                .p(px(12.))
                .gap(px(10.))
                .child(
                    Input::new(&c.search)
                        .prefix(Icon::new(IconName::Search).small())
                        .aria_label("Search agents")
                        .w_full(),
                )
                .child(
                    v_flex()
                        .id("configuration-catalog")
                        .track_scroll(&c.scroll)
                        .flex_1()
                        .min_h_0()
                        .gap(px(3.))
                        .overflow_y_scroll()
                        .when(selected.is_none(), |list| {
                            list.child(hint("No agents match this search.", cx))
                        })
                        .children(c.matches(cx).map(|i| self.profile_row(c, i, compact, cx))),
                )
                .child(tabbable_button(
                    Button::new("config-rescan")
                        .debug_selector(|| "config-rescan".into())
                        .small()
                        .outline()
                        .label("Rescan agents")
                        .w_full()
                        .on_click(cx.listener(|main, _, _, cx| {
                            if let Some(c) = &mut main.configuration {
                                c.profiles = main.coding_agents.catalog(cx);
                                c.select_first(cx);
                                cx.notify();
                            }
                        })),
                    true,
                ));
            content = content.child(list);
        }
        if let Some(i) = selected.filter(|_| !compact || c.detail) {
            let (p, path) = &c.profiles[i];
            content = content.child(self.profile_details(p, path.as_ref(), compact, cx));
        }
        content.into_any_element()
    }

    fn profile_row(
        &self,
        c: &Configuration,
        i: usize,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (p, path) = &c.profiles[i];
        let mut detail = p.transport.label().to_string();
        if Some(p) == self.coding_agents.preferred() {
            detail.push_str(" · Default");
        }
        if path.is_none() {
            detail.push_str(" · Missing");
        }
        let active = i == c.selected;
        let button = Button::new(("config-agent", i))
            .debug_selector(move || format!("config-agent-{i}"))
            .ghost()
            .selected(active)
            .flex_none()
            .w_full()
            .h(px(52.))
            .px(px(8.))
            .when(active, |b| b.bg(cx.theme().tab_active))
            .accessibility_label(format!("{} · {detail}", p.name))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(symbol(p).size(px(17.)).text_color(if active {
                        cx.theme().magenta
                    } else {
                        cx.theme().muted_foreground
                    }))
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .child(div().font_medium().truncate().child(p.name.clone()))
                            .child(hint(detail, cx).truncate()),
                    )
                    .when(path.is_some(), |row| {
                        row.child(
                            Icon::new(Glyph::Check)
                                .size(px(14.))
                                .text_color(cx.theme().success),
                        )
                    }),
            )
            .on_click(cx.listener(move |main, _, w, cx| {
                if let Some(c) = &mut main.configuration {
                    if compact {
                        c.show_profile(i, w, cx);
                    } else {
                        c.selected = i;
                    }
                    cx.notify();
                }
            }));
        tabbable_button(button, true).into_any_element()
    }

    fn profile_actions(&self, p: &Profile, installed: bool, cx: &Context<'_, Self>) -> AnyElement {
        let preferred = self.coding_agents.preferred() == Some(p);
        let profile = p.clone();
        let launch = p.clone();
        let default_label = if preferred {
            "Clear default"
        } else {
            "Set as default"
        };
        let selection = Button::new("config-default")
            .debug_selector(|| "config-default".into())
            .small()
            .outline()
            .label(default_label)
            .accessibility_label(format!(
                "{default_label} · {} {}",
                p.name,
                p.transport.label()
            ))
            .on_click(cx.listener(move |main, _, _, cx| {
                main.coding_agents
                    .set_preference((!preferred).then_some(&profile), cx);
                cx.notify();
            }));
        let review = Button::new("config-launch")
            .debug_selector(|| "config-launch".into())
            .small()
            .primary()
            .label("Open launcher")
            .disabled(!installed)
            .on_click(
                cx.listener(move |main, _, window, cx| main.configure_launch(&launch, window, cx)),
            );
        h_flex()
            .gap(px(8.))
            .flex_wrap()
            .child(tabbable_button(selection, true))
            .child(tabbable_button(review, installed))
            .into_any_element()
    }

    fn profile_details(
        &self,
        p: &Profile,
        path: Option<&PathBuf>,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let info = if p.transport == Transport::Terminal {
            "Switch between a text composer and the live terminal. The CLI manages its own tools and permissions."
        } else {
            "Use native chat with streamed replies, tool activity and inline decisions."
        };
        let detail = v_flex()
            .w_full()
            .max_w(px(760.))
            .mx_auto()
            .p(px(if compact { 16. } else { 28. }))
            .gap(px(16.))
            .when(compact, |v| {
                v.child(tabbable_button(
                    Button::new("config-list")
                        .debug_selector(|| "config-list".into())
                        .small()
                        .ghost()
                        .icon(Icon::new(Glyph::ArrowLeft).small())
                        .label("All agents")
                        .on_click(cx.listener(|main, _, w, cx| {
                            if let Some(c) = &mut main.configuration {
                                c.show_list(w, cx);
                                cx.notify();
                            }
                        })),
                    true,
                ))
            })
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(symbol(p).size(px(22.)).text_color(cx.theme().magenta))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_semibold()
                            .text_size(px(19.))
                            .child(p.name.clone()),
                    )
                    .child(hint(
                        if path.is_some() {
                            "Installed"
                        } else {
                            "Not found"
                        },
                        cx,
                    )),
            )
            .child(div().line_height(px(20.)).child(info))
            .child(div().mt(px(6.)).font_semibold().child("Launch details"));
        let guidance =
            "Use this profile first for new sessions. Review the command and folder before launch.";
        let failed = "Couldn’t save the change. Check your local profile and restart.";
        let detail = detail
            .child(Self::profile_facts(p, path, cx))
            .child(hint(guidance, cx))
            .when(self.coding_agents.storage_failed(), |v| {
                v.child(hint(failed, cx).text_color(cx.theme().danger))
            })
            .child(self.profile_actions(p, path.is_some(), cx));
        div()
            .id("agent-details")
            .debug_selector(|| "agent-details".into())
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .child(detail)
            .into_any_element()
    }

    fn profile_facts(p: &Profile, path: Option<&PathBuf>, cx: &App) -> AnyElement {
        let mut facts = v_flex()
            .rounded(px(9.))
            .border_1()
            .border_color(cx.theme().border);
        for (name, value) in [
            ("Connection", p.transport.label().to_owned()),
            (
                "Executable",
                path.unwrap_or(&p.program).display().to_string(),
            ),
            (
                "Arguments",
                if p.arguments.is_empty() {
                    "None".into()
                } else {
                    p.arguments.join("  ·  ")
                },
            ),
            ("Account", format!("Managed by {}", p.name)),
        ] {
            facts = facts.child(
                v_flex()
                    .p(px(12.))
                    .gap(px(3.))
                    .when(name != "Connection", |f| {
                        f.border_t_1().border_color(cx.theme().border)
                    })
                    .child(hint(name, cx))
                    .child(div().child(value)),
            );
        }
        facts.into_any_element()
    }
}
