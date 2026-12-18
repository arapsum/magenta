use std::error::Error as _;

use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{
    AppContext as _, Context, IntoElement, Render, TestAppContext, Window, div, px, size,
};

use super::*;

struct EmptyView;

impl Render for EmptyView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn user_presentations_do_not_expose_sources_or_paths() {
    let secret_path = PathBuf::from("/home/example/private/logs");
    let error = MagentaError::Diagnostics {
        path: secret_path.clone(),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "token=secret"),
    };

    let presentation = error.presentation();
    assert_eq!(presentation.code, "MAG-DIAGNOSTICS");
    assert!(!presentation.message.contains("token=secret"));
    assert!(
        !presentation
            .message
            .contains(&secret_path.display().to_string())
    );
}

#[test]
fn technical_errors_preserve_their_source_chain() {
    let error = MagentaError::ThemeLoad {
        source: anyhow::anyhow!("invalid JSON at line 4"),
    };

    assert_eq!(error.to_string(), "failed to load theme definitions");
    assert_eq!(
        error.source().map(ToString::to_string),
        Some("invalid JSON at line 4".to_owned())
    );
}

#[test]
fn every_error_variant_has_a_stable_distinct_code() {
    let errors = [
        MagentaError::ThemeLoad {
            source: anyhow::anyhow!("parse"),
        },
        MagentaError::ThemeNotFound {
            name: "Missing".to_owned(),
        },
        MagentaError::WindowOpen {
            source: anyhow::anyhow!("platform"),
        },
        MagentaError::Diagnostics {
            path: PathBuf::from("logs"),
            source: std::io::Error::other("disk"),
        },
        MagentaError::AttachmentPicker {
            source: anyhow::anyhow!("portal unavailable"),
        },
        MagentaError::ProjectPicker {
            source: anyhow::anyhow!("portal unavailable"),
        },
        MagentaError::ProjectSelection {
            source: magenta_application::ProjectCatalogError::Workspace(
                magenta_core::WorkspaceError::new(std::io::Error::other("missing project")),
            ),
        },
        MagentaError::ProviderGeneration {
            provider: ProviderId::new("anthropic"),
            source: ProviderError::new(
                ProviderId::new("anthropic"),
                std::io::Error::other("connection closed"),
            ),
        },
        MagentaError::SendMessage {
            source: SendMessageError::EmptyPrompt,
        },
        MagentaError::RegenerateMessage {
            source: RegenerateMessageError::Storage(magenta_core::StorageError::new(
                magenta_core::StorageErrorKind::NotFound,
                std::io::Error::other("missing response"),
            )),
        },
        MagentaError::RetryMessage {
            source: RetryMessageError::AgentContinuation,
        },
    ];

    let mut codes = errors
        .iter()
        .map(|error| error.presentation().code)
        .collect::<Vec<_>>();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!(codes.len(), errors.len());
}

#[gpui_kit::test]
fn repeated_errors_replace_their_existing_notification(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window_handle = cx.open_window(size(px(480.), px(320.)), |window, cx| {
        let view = cx.new(|_| EmptyView);
        Root::new(view, window, cx)
    });

    gpui_kit::AnyWindowHandle::from(window_handle)
        .update(cx, |_, window, cx| {
            for _ in 0..2 {
                let error = MagentaError::ThemeNotFound {
                    name: "Missing".to_owned(),
                };
                window.push_notification(notification_for_error(&error), cx);
            }

            assert_eq!(window.notifications(cx).len(), 1);
        })
        .expect("the test window should remain open");
}

#[test]
fn newer_history_and_mixed_project_replays_have_specific_guidance() {
    use magenta_core::{StorageError, StorageErrorKind};
    let failure = |kind| StorageError::new(kind, std::io::Error::other("private path"));
    let history = MagentaError::StorageInitialize {
        source: failure(StorageErrorKind::UnsupportedVersion),
    };
    assert_eq!(history.presentation().code, "MAG-STORAGE-NEWER");
    let retry = MagentaError::RetryMessage {
        source: RetryMessageError::Storage(failure(StorageErrorKind::ProjectChanged)),
    };
    let regenerate = MagentaError::RegenerateMessage {
        source: RegenerateMessageError::Storage(failure(StorageErrorKind::ProjectChanged)),
    };
    assert_eq!(retry.presentation(), PROJECT_CHANGED);
    assert_eq!(regenerate.presentation(), PROJECT_CHANGED);
}
