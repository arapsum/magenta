//! Workspace management stays in the main pane. Session processes and chat
//! drafts keep their owners while this page is open.
mod agents;
mod providers;

use super::*;
use crate::components::{provider_icon, tabbable_button};
use gpui_kit::{App, Pixels, assets::IconName as Glyph, component::Disableable as _};
use magenta_agents::Profile;
use std::path::PathBuf;

const SPLIT_WIDTH: Pixels = px(720.);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct Back;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum CatalogAction {
    Previous,
    Next,
    Open,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let search = Some("AgentSearch > Input");
    cx.bind_keys([
        KeyBinding::new("up", CatalogAction::Previous, search),
        KeyBinding::new("down", CatalogAction::Next, search),
        KeyBinding::new("enter", CatalogAction::Open, search),
        KeyBinding::new(
            "escape",
            Back,
            Some("WorkspaceConfiguration || (AgentSearch > Input)"),
        ),
    ]);
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Page {
    Appearance,
    Agents,
    Providers,
    Prompts,
}

enum ReturnTo {
    Session(u64),
    Launcher,
    Chat(Option<FocusHandle>),
}

pub(super) struct Configuration {
    focus: FocusHandle,
    page: Page,
    search: Entity<InputState>,
    settings_search: Entity<InputState>,
    scroll: gpui_kit::ScrollHandle,
    profiles: Vec<(Profile, Option<PathBuf>)>,
    selected: usize,
    detail: bool,
    back: ReturnTo,
    _subscriptions: [Subscription; 3],
}

fn hint(text: impl Into<SharedString>, cx: &App) -> gpui_kit::Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

impl MainView {
    pub(super) fn open_configuration(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.configuration.is_some() || !self.can_open_dialog(cx) {
            return;
        }
        let back = if self.coding_agents.visible() {
            let target = self
                .coding_agents
                .active_id()
                .map_or(ReturnTo::Launcher, ReturnTo::Session);
            self.fold_agents(window, cx);
            target
        } else {
            ReturnTo::Chat(window.focused(cx))
        };
        self.close_thread_find(false, window, cx);
        let settings = self.ensure_settings_view(window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search agents"));
        let settings_search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find a setting"));
        let subscriptions = [
            cx.subscribe(&settings_search, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.observe(&settings, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |main, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(c) = main.configuration.as_mut()
                {
                    c.select_first(cx);
                    cx.notify();
                }
            }),
        ];
        let profiles = self.coding_agents.catalog(cx);
        search.focus_handle(cx).focus(window, cx);
        self.configuration = Some(Configuration {
            focus: cx.focus_handle(),
            page: Page::Agents,
            search,
            settings_search,
            scroll: gpui_kit::ScrollHandle::new(),
            profiles,
            selected: 0,
            detail: false,
            back,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Keep an in-progress prompt or import in front until its own editor
    /// saves, discards or unwinds the operation.
    pub(super) fn leave_configuration(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.configuration.is_none() {
            return true;
        }
        if !self.release_embedded_library(cx) {
            return false;
        }
        self.configuration = None;
        cx.notify();
        true
    }

    pub(super) const fn select_prompt_page(&mut self) {
        if let Some(c) = &mut self.configuration {
            c.page = Page::Prompts;
        }
    }

    pub(super) fn configuration_back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.release_embedded_library(cx) {
            return;
        }
        let Some(c) = self.configuration.take() else {
            return;
        };
        match c.back {
            ReturnTo::Session(id) => self.visit_agent(id, window, cx),
            ReturnTo::Launcher => self.open_coding_agents(window, cx),
            ReturnTo::Chat(previous) => {
                if let Some(focus) = previous {
                    focus.focus(window, cx);
                } else {
                    self.focus_conversation_input(window, cx);
                }
            }
        }
        cx.notify();
    }

    fn configuration_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.release_embedded_library(cx) {
            return;
        }
        let Some(c) = self.configuration.as_mut() else {
            return;
        };
        c.page = page;
        match page {
            Page::Agents => c.show_list(window, cx),
            Page::Providers | Page::Appearance => c.focus.focus(window, cx),
            Page::Prompts => self.open_prompt_library(None, window, cx),
        }
        cx.notify();
    }

    fn settings_nav_start(
        c: &Configuration,
        side: bool,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let back = Button::new("config-back")
            .debug_selector(|| "config-back".into())
            .small()
            .ghost()
            .icon(Icon::new(Glyph::ArrowLeft).small())
            .accessibility_label("Back to workspace")
            .tooltip("Back to workspace")
            .when(!compact, |b| b.label("Back"))
            .on_click(cx.listener(|main, _, w, cx| main.configuration_back(w, cx)));
        h_flex()
            .items_center()
            .flex_none()
            .border_b_1()
            .border_color(cx.theme().border)
            .px(px(if compact { 5. } else { 14. }))
            .h(px(46.))
            .gap(px(4.))
            .when(side, |v| {
                v.flex_col()
                    .items_stretch()
                    .w(px(272.))
                    .h_full()
                    .p(px(22.))
                    .gap(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_r_1()
                    .child(
                        gpui_kit::component::input::Input::new(&c.settings_search)
                            .aria_label("Find a setting")
                            .prefix(Icon::new(IconName::Search))
                            .cleanable(true)
                            .h(px(44.)),
                    )
                    .child(
                        div()
                            .py(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child("WORKSPACE"),
                    )
            })
            .when(!side, |v| v.child(tabbable_button(back, true)))
            .when(!compact && !side, |bar| {
                bar.child(div().mx(px(7.)).w(px(1.)).h(px(16.)).bg(cx.theme().border))
            })
    }

    fn configuration_navigation(
        c: &Configuration,
        compact: bool,
        side: bool,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let query = if side {
            c.settings_search.read(cx).value().trim().to_lowercase()
        } else {
            String::new()
        };
        let mut bar = Self::settings_nav_start(c, side, compact, cx);
        for (page, id, label, icon) in [
            (
                Page::Appearance,
                "config-appearance",
                "Appearance",
                Glyph::SlidersHorizontal,
            ),
            (Page::Agents, "config-agents", "Agents", Glyph::Bot),
            (
                Page::Providers,
                "config-providers",
                "Providers",
                Glyph::Globe,
            ),
            (Page::Prompts, "config-prompts", "Prompts", Glyph::BookOpen),
        ] {
            if side
                && !label.to_ascii_lowercase().contains(&query)
                && !(page == Page::Appearance
                    && [
                        "typography",
                        "fonts",
                        "theme",
                        "accent",
                        "motion",
                        "line spacing",
                        "code size",
                    ]
                    .iter()
                    .any(|term| term.contains(&query)))
            {
                continue;
            }
            let active = c.page == page;
            let tab = Button::new(id)
                .debug_selector(move || id.into())
                .small()
                .ghost()
                .selected(active)
                .accessibility_label(label)
                .when(!compact, |b| b.label(label))
                .when(compact, |b| b.tooltip(label))
                .when(true, |b| b.icon(Icon::new(icon).size(px(14.))))
                .when(active, |b| b.bg(cx.theme().tab_active))
                .when(side, |b| {
                    b.w_full()
                        .h(px(44.))
                        .text_size(px(16.))
                        .justify_start()
                        .when(active, |b| b.bg(cx.theme().sidebar_accent))
                })
                .when(!active, |b| {
                    b.on_click(
                        cx.listener(move |main, _, w, cx| main.configuration_page(page, w, cx)),
                    )
                });
            bar = bar.child(tabbable_button(tab, !active));
        }
        if side {
            bar = bar.child(div().flex_1()).child(tabbable_button(
                Button::new("config-back")
                    .debug_selector(|| "config-back".into())
                    .ghost()
                    .label("Close settings   Esc")
                    .on_click(cx.listener(|m, _, w, cx| m.configuration_back(w, cx))),
                true,
            ));
        }
        bar
    }
    pub(super) fn configuration_view(
        &self,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let c = self.configuration.as_ref()?;
        let side = c.page == Page::Appearance && width >= px(1360.);
        let compact = width < SPLIT_WIDTH;
        let bar = Self::configuration_navigation(c, compact, side, cx);
        let content = match c.page {
            Page::Appearance => settings_window::SettingsWindow::studio(
                self.settings_view.as_ref()?,
                if side { width - px(272.) } else { width },
                cx,
            ),
            Page::Agents => self.configuration_agents(c, compact, cx),
            Page::Providers => self.configuration_providers(compact, cx),
            Page::Prompts => self.library.as_ref()?.view.clone().into_any_element(),
        };
        Some(
            v_flex()
                .id("configuration")
                .debug_selector(|| "configuration".into())
                .role(Role::Group)
                .aria_label("Configuration")
                .key_context("WorkspaceConfiguration")
                .track_focus(&c.focus)
                .on_action(cx.listener(move |main, _: &Back, w, cx| {
                    if compact
                        && let Some(c) = &mut main.configuration
                        && c.page == Page::Agents
                        && c.detail
                    {
                        c.show_list(w, cx);
                        cx.notify();
                    } else {
                        main.configuration_back(w, cx);
                    }
                }))
                .size_full()
                .min_h_0()
                .min_w_0()
                .text_size(px(13.))
                .when(side, gpui_kit::Styled::flex_row)
                .child(bar.when(!compact && !side, |b| {
                    b.child(div().flex_1()).child(hint("Configuration", cx))
                }))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_hidden()
                        .child(content),
                )
                .into_any_element(),
        )
    }
}

impl Configuration {
    fn select_first(&mut self, cx: &App) {
        self.detail = false;
        let first = self.matches(cx).next().unwrap_or(0);
        self.selected = first;
        self.scroll.scroll_to_item(0);
    }

    #[cfg(test)]
    pub(super) fn use_sample_programs(&mut self) {
        // Keep local paths and custom profile arguments out of exported previews.
        self.profiles = magenta_agents::builtins()
            .into_iter()
            .map(|profile| {
                let path = matches!(profile.name.as_str(), "Codex" | "Oh My Pi")
                    .then(|| PathBuf::from("/opt/agents/bin").join(&profile.program));
                (profile, path)
            })
            .collect();
        self.profiles.sort_by_key(|(_, path)| path.is_none());
        self.selected = 0;
    }

    fn show_list(&mut self, w: &mut Window, cx: &mut App) {
        self.detail = false;
        self.search.focus_handle(cx).focus(w, cx);
    }

    fn show_profile(&mut self, index: usize, w: &mut Window, cx: &mut App) {
        self.selected = index;
        self.detail = true;
        self.focus.focus(w, cx);
    }

    fn matches(&self, cx: &App) -> impl Iterator<Item = usize> + '_ {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.profiles
            .iter()
            .enumerate()
            .filter_map(move |(i, (p, _))| {
                let text = format!("{} {} {}", p.name, p.transport.label(), p.program.display())
                    .to_lowercase();
                query
                    .split_whitespace()
                    .all(|word| text.contains(word))
                    .then_some(i)
            })
    }
}
