//! Compare the same unsent draft across a provider failure and recovery.
use super::*;
use crate::app::{AccountAction, AccountState};

fn save_feedback(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, name: &str) {
    // GPUI Kit toasts take 400 ms, longer than the standard preview wait.
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.advance_clock(std::time::Duration::from_millis(250));
    save(cx, handle, name);
}

#[test]
#[ignore = "Renders prompt errors without contacting a provider"]
fn export_prompt_feedback_previews() {
    for (appearance, width, name) in [
        (AppearanceMode::Dark, 1580., "dark"),
        (AppearanceMode::Light, 1080., "light"),
        (AppearanceMode::Dark, 360., "compact"),
    ] {
        let (mut cx, handle, view) = preview(appearance, (width, 760.), false);
        load_titled_turns(
            &mut cx,
            &view,
            "How does the JVM work?",
            &[
                (MessageRole::User, "What happens when I run a Java program?"),
                (
                    MessageRole::Assistant,
                    "## How Java code gets executed\n\nThe compiler turns Java source into **bytecode**. The runtime loads and verifies each class before executing its methods.\n\n```text\nHello.java\n    ↓\n  javac\n    ↓\nHello.class\n    ↓\n   JVM\n```\n\nThe same class file can run on any compatible JVM.",
                ),
            ],
        );
        let (account, models) = view.read_with(&cx, |main, _| {
            (main.account_state.clone(), main.models.clone())
        });
        view.update(&mut cx, |main, cx| {
            main.sidebar.update(cx, |sidebar, cx| {
                sidebar.set_history(vec![summary(1, "How does the JVM work?")], cx);
                sidebar.set_active(main.tab.id, cx);
            });
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.read(cx)
                .tab
                .composer
                .clone()
                .update(cx, |composer, cx| {
                    composer.insert_prompt("When does the JIT run?", window, cx);
                    composer.focus(window, cx);
                });
        })
        .unwrap();
        save_feedback(&mut cx, handle, &format!("{name}-prompt-ready"));
        let offline = AccountState::Failed {
            error: crate::provider_error_presentation(magenta_core::ProviderErrorKind::Transport),
            action: AccountAction::Connect,
        };
        for (state, step) in [(offline.clone(), "offline"), (account, "restored")] {
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.account_state = state.clone();
                    if step == "offline" {
                        main.clear_model_catalog(cx);
                    } else {
                        main.set_model_catalog(models.clone(), window, cx);
                    }
                    main.sidebar
                        .update(cx, |sidebar, cx| sidebar.set_account(state, cx));
                    main.update_composer_availability(cx);
                    cx.notify();
                });
            })
            .unwrap();
            save_feedback(&mut cx, handle, &format!("{name}-prompt-{step}"));
        }
        if name == "compact" {
            revised_image_preview(&mut cx, handle, &view);
        }
        view.update(&mut cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.set_inline_error(crate::error::PROJECT_CHANGED, cx);
            });
        });
        save_feedback(&mut cx, handle, &format!("{name}-prompt-project-error"));
        if name == "compact" {
            cx.update(|cx| crate::settings::update(|s| s.reduce_motion = true, cx));
            view.update(&mut cx, |main, cx| {
                main.account_state = offline;
                main.clear_model_catalog(cx);
                let picker = crate::MagentaError::AttachmentPicker {
                    source: anyhow::anyhow!("private picker diagnostic"),
                };
                main.present_composer_error(&picker, cx);
            });
            save_feedback(&mut cx, handle, "compact-prompt-alerts");
            cx.update_window(handle.into(), |_, window, cx| {
                use gpui_kit::component::WindowExt as _;
                assert!(cx.reduce_motion());
                assert_eq!(window.notifications(cx).len(), 1);
            })
            .unwrap();
        }
    }
}

fn revised_image_preview(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
) {
    let failure = crate::MagentaError::SendMessage {
        source: magenta_application::SendMessageError::Storage(magenta_core::StorageError::new(
            magenta_core::StorageErrorKind::AttachmentUnreadable,
            std::io::Error::other("removed.png"),
        )),
    };
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            let mut submitted = main.tab.composer.read(cx).request(cx).unwrap();
            submitted.attachments.push("removed.png".into());
            main.report_submit_failure(&failure, &submitted, window, cx);
            assert!(main.tab.composer.read(cx).inline_error().is_none());
        });
    })
    .unwrap();
    save_feedback(cx, handle, "compact-prompt-revised");
    cx.advance_clock(std::time::Duration::from_secs(6));
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
}
