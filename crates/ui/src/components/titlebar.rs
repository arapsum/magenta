pub const TITLE_BAR_HEIGHT: gpui_kit::Pixels = gpui_kit::px(52.);

#[cfg(not(target_os = "linux"))]
use gpui_kit::component::h_flex;
#[cfg(not(target_os = "linux"))]
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled as _, div};
#[cfg(target_os = "linux")]
mod linux {
    use std::rc::Rc;

    use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex};
    use gpui_kit::{
        AnyElement, App, Context, Decorations, Entity, Hsla, InteractiveElement, IntoElement,
        MouseButton, ParentElement, Render, RenderOnce, StatefulInteractiveElement as _, Styled,
        Subscription, Window, WindowButton, WindowButtonLayout, WindowControls, div,
        prelude::FluentBuilder as _, px,
    };

    use super::TITLE_BAR_HEIGHT;
    type CloseWindowHandler = Rc<dyn Fn(&mut Window, &mut App)>;

    pub fn render(controls: impl IntoElement, tools: impl IntoElement) -> AnyElement {
        render_with_controls(controls, Some(tools.into_any_element()), None)
    }

    pub fn render_minimize_close(
        controls: impl IntoElement,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> AnyElement {
        render_with_controls(controls, None, Some(Rc::new(on_close)))
    }

    fn render_with_controls(
        controls: impl IntoElement,
        tools: Option<AnyElement>,
        on_close: Option<CloseWindowHandler>,
    ) -> AnyElement {
        LinuxTitleBar {
            controls: controls.into_any_element(),
            tools,
            on_close,
        }
        .into_any_element()
    }

    #[derive(IntoElement)]
    struct LinuxTitleBar {
        controls: AnyElement,
        tools: Option<AnyElement>,
        on_close: Option<CloseWindowHandler>,
    }
    struct TitleBarState {
        should_move: bool,
        button_layout_subscription: Subscription,
    }

    impl Render for TitleBarState {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut Context<'_, Self>,
        ) -> impl IntoElement {
            let _ = &self.button_layout_subscription;
            div()
        }
    }

    impl RenderOnce for LinuxTitleBar {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let state = title_bar_state(window, cx);
            if title_bar_hidden(window) {
                // Server decorations and fullscreen replace window controls,
                // but the conversation tabs must remain reachable.
                if let Some(tools) = self.tools {
                    return h_flex()
                        .id("title-bar")
                        .h(if window.viewport_size().height < px(520.) {
                            gpui_kit::px(44.)
                        } else {
                            TITLE_BAR_HEIGHT
                        })
                        .w_full()
                        .flex_shrink_0()
                        .bg(cx.theme().title_bar)
                        .border_b_1()
                        .border_color(title_bar_border(window, cx))
                        .child(self.controls)
                        .child(title_space())
                        .child(tools)
                        .into_any_element();
                }
                return hidden_title_bar();
            }

            render_title_bar(&state, self, window, cx)
        }
    }

    fn title_bar_state(window: &mut Window, cx: &mut App) -> Entity<TitleBarState> {
        window.use_state(cx, |window, _| TitleBarState {
            should_move: false,
            button_layout_subscription: window.observe_button_layout_changed(|window, _| {
                window.refresh();
            }),
        })
    }

    fn title_bar_hidden(window: &Window) -> bool {
        matches!(window.window_decorations(), Decorations::Server) || window.is_fullscreen()
    }

    fn hidden_title_bar() -> AnyElement {
        div()
            .id("title-bar")
            .h(px(0.0))
            .flex_shrink_0()
            .into_any_element()
    }

    fn render_title_bar(
        state: &Entity<TitleBarState>,
        title_bar: LinuxTitleBar,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let show_maximize = title_bar.tools.is_some();
        let on_close = title_bar.on_close.as_ref();
        let button_layout = cx
            .button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default);
        let supports_window_menu = window.window_controls().window_menu;
        let left_control_id = "left-window-controls";
        let left_controls = render_controls(
            left_control_id,
            button_layout.left,
            show_maximize,
            on_close,
            window,
            cx,
        );
        let right_controls = render_controls(
            "right-window-controls",
            button_layout.right,
            show_maximize,
            on_close,
            window,
            cx,
        );
        let drag_region = drag_region(state, supports_window_menu, window);

        div()
            .id("title-bar")
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(if window.viewport_size().height < px(520.) {
                gpui_kit::px(44.)
            } else {
                TITLE_BAR_HEIGHT
            })
            .flex_shrink_0()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(title_bar_border(window, cx))
            .when_some(left_controls, gpui_kit::ParentElement::child)
            .child(title_bar.controls)
            .child(drag_region)
            .children(title_bar.tools)
            .when_some(right_controls, gpui_kit::ParentElement::child)
            .into_any_element()
    }

    fn title_bar_border(window: &Window, cx: &App) -> Hsla {
        if window.is_window_active() {
            cx.theme().title_bar_border
        } else {
            cx.theme().title_bar_border.opacity(0.6)
        }
    }

    fn title_space() -> gpui_kit::Stateful<gpui_kit::Div> {
        // Window management must not move the text insertion point.
        div()
            .id("title-bar-drag-region")
            .debug_selector(|| "title-bar-drag-region".into())
            .flex_1()
            .h_full()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    fn drag_region(
        state: &Entity<TitleBarState>,
        supports_window_menu: bool,
        window: &Window,
    ) -> AnyElement {
        let mut drag_region = title_space()
            .min_w(px(30.))
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(state, |state, _, _, _| {
                    state.should_move = true;
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                window.listener_for(state, |state, _, _, _| {
                    state.should_move = false;
                }),
            )
            .on_mouse_down_out(window.listener_for(state, |state, _, _, _| {
                state.should_move = false;
            }))
            .on_mouse_move(window.listener_for(state, |state, _, window, _| {
                if state.should_move {
                    state.should_move = false;
                    window.start_window_move();
                }
            }))
            .on_click(|event, window, _| {
                if event.click_count() == 2
                    && window.window_controls().maximize
                    && window.is_resizable()
                {
                    window.zoom_window();
                }
            });

        if supports_window_menu {
            drag_region = drag_region.on_mouse_down(MouseButton::Right, |event, window, _| {
                window.show_window_menu(event.position);
            });
        }

        drag_region.into_any_element()
    }

    fn render_controls(
        id: &'static str,
        buttons: [Option<WindowButton>; 3],
        show_maximize: bool,
        on_close: Option<&CloseWindowHandler>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let supported_controls = window.window_controls();
        let is_minimizable = window.is_minimizable();
        let is_resizable = window.is_resizable();

        let buttons = buttons
            .into_iter()
            .flatten()
            .filter(|button| {
                is_supported_control(
                    *button,
                    supported_controls,
                    is_minimizable,
                    is_resizable,
                    show_maximize,
                )
            })
            .map(|button| render_control(button, on_close.cloned(), window, cx))
            .collect::<Vec<_>>();

        (!buttons.is_empty()).then(|| {
            h_flex()
                .id(id)
                .items_center()
                .gap(px(13.0))
                .px(px(12.0))
                .flex_shrink_0()
                .children(buttons)
                .into_any_element()
        })
    }

    const fn is_supported_control(
        button: WindowButton,
        supported_controls: WindowControls,
        is_minimizable: bool,
        is_resizable: bool,
        show_maximize: bool,
    ) -> bool {
        match button {
            WindowButton::Minimize => supported_controls.minimize && is_minimizable,
            WindowButton::Maximize => show_maximize && supported_controls.maximize && is_resizable,
            WindowButton::Close => true,
        }
    }

    fn render_control(
        button: WindowButton,
        on_close: Option<CloseWindowHandler>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let details = control_details(button, window.is_maximized());
        let colors = control_colors(details.is_close, cx);
        let foreground = control_foreground(window, cx);
        let focus_handle = window
            .use_keyed_state(button.id(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_index(0)
            .tab_stop(true);

        h_flex()
            .id(button.id())
            .size(px(24.))
            .border_1()
            .border_color(cx.theme().transparent)
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(cx.theme().foreground.opacity(0.10))
            .cursor_pointer()
            .text_color(foreground)
            .hover(|style| {
                style
                    .bg(colors.hover_background)
                    .text_color(colors.hover_foreground)
            })
            .active(|style| {
                style
                    .bg(colors.active_background)
                    .text_color(colors.hover_foreground)
            })
            .focus_visible(|style| style.border_color(cx.theme().ring))
            .role(gpui_kit::Role::Button)
            .aria_label(details.aria_label)
            .track_focus(&focus_handle)
            .tab_index(0)
            .tab_stop(true)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                activate_control(button, on_close.as_ref(), window, cx);
            })
            .child(Icon::new(details.icon).size(px(14.)))
            .into_any_element()
    }

    struct ControlDetails {
        icon: IconName,
        aria_label: &'static str,
        is_close: bool,
    }

    const fn control_details(button: WindowButton, is_maximised: bool) -> ControlDetails {
        match button {
            WindowButton::Minimize => ControlDetails {
                icon: IconName::WindowMinimize,
                aria_label: "Minimize window",
                is_close: false,
            },
            WindowButton::Maximize if is_maximised => ControlDetails {
                icon: IconName::WindowRestore,
                aria_label: "Restore window",
                is_close: false,
            },
            WindowButton::Maximize => ControlDetails {
                icon: IconName::WindowMaximize,
                aria_label: "Maximize window",
                is_close: false,
            },
            WindowButton::Close => ControlDetails {
                icon: IconName::WindowClose,
                aria_label: "Close window",
                is_close: true,
            },
        }
    }

    struct ControlColors {
        hover_background: Hsla,
        active_background: Hsla,
        hover_foreground: Hsla,
    }

    fn control_colors(is_close: bool, cx: &App) -> ControlColors {
        if is_close {
            ControlColors {
                hover_background: cx.theme().danger,
                active_background: cx.theme().danger_active,
                hover_foreground: cx.theme().danger_foreground,
            }
        } else {
            ControlColors {
                hover_background: cx.theme().secondary_hover,
                active_background: cx.theme().secondary_active,
                hover_foreground: cx.theme().secondary_foreground,
            }
        }
    }

    fn control_foreground(window: &Window, cx: &App) -> Hsla {
        cx.theme()
            .secondary_foreground
            .opacity(if window.is_window_active() { 1. } else { 0.55 })
    }

    fn activate_control(
        button: WindowButton,
        on_close: Option<&CloseWindowHandler>,
        window: &mut Window,
        cx: &mut App,
    ) {
        match button {
            WindowButton::Minimize => window.minimize_window(),
            WindowButton::Maximize => window.zoom_window(),
            WindowButton::Close => match on_close {
                Some(on_close) => on_close(window, cx),
                None => window.dispatch_action(Box::new(super::CloseWindow), cx),
            },
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{render, render_minimize_close};

#[cfg(not(target_os = "linux"))]
pub fn render(controls: impl IntoElement, tools: impl IntoElement) -> AnyElement {
    gpui_kit::component::TitleBar::new()
        .h(TITLE_BAR_HEIGHT)
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(controls)
                .child(div().flex_1())
                .child(tools),
        )
        .into_any_element()
}

#[cfg(not(target_os = "linux"))]
pub fn render_minimize_close(
    controls: impl IntoElement,
    on_close: impl Fn(&mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    gpui_kit::component::TitleBar::new()
        .h(TITLE_BAR_HEIGHT)
        .on_close_window(move |_, window, cx| on_close(window, cx))
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(controls),
        )
        .into_any_element()
}
#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub struct CloseWindow;
