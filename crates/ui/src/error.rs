use std::path::PathBuf;

use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::{
    InteractiveElement as _, IntoElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, div,
};
use magenta_application::{
    CommandResolutionError, ProjectExcerptError, RegenerateMessageError, RetryMessageError,
    SendMessageError,
};
use magenta_core::{ProviderError, ProviderId};

pub const SUPPORTED_IMAGE_GUIDANCE: &str = "Choose a PNG, JPEG or WebP image.";

/// The errors that can cross Magenta's subsystem boundaries.
///
/// Each variant preserves its technical source for diagnostics. User-facing
/// copy is intentionally provided by [`MagentaError::presentation`] instead of
/// exposing raw error messages in the interface.
#[derive(Debug, thiserror::Error)]
pub enum MagentaError {
    #[error("failed to initialize conversation storage")]
    StorageInitialize {
        #[source]
        source: magenta_core::StorageError,
    },
    #[error("failed to load conversation history")]
    StorageLoad {
        #[source]
        source: magenta_core::StorageError,
    },
    #[error("failed to save conversation history")]
    StorageWrite {
        #[source]
        source: magenta_core::StorageError,
    },
    #[error("failed to export a conversation")]
    Export {
        #[source]
        source: magenta_application::ExportError,
    },
    #[error("window lost focus before copying the transcript")]
    ExportFocus,
    #[error("failed to open the export file picker")]
    ExportPicker {
        #[source]
        source: anyhow::Error,
    },
    #[error("failed to load theme definitions")]
    ThemeLoad {
        #[source]
        source: anyhow::Error,
    },

    #[error("theme `{name}` was not found")]
    ThemeNotFound { name: String },

    #[error("failed to open the application window")]
    WindowOpen {
        #[source]
        source: anyhow::Error,
    },

    #[error("failed to initialize diagnostics at `{path}`")]
    Diagnostics {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to open the project picker")]
    ProjectPicker {
        #[source]
        source: anyhow::Error,
    },
    #[error("failed to attach the selected project")]
    ProjectSelection {
        #[source]
        source: magenta_application::ProjectCatalogError,
    },

    #[error("failed to open the reference image picker")]
    AttachmentPicker {
        #[source]
        source: anyhow::Error,
    },

    #[error("provider generation failed")]
    ProviderGeneration {
        provider: ProviderId,
        #[source]
        source: ProviderError,
    },

    #[error("send-message workflow failed")]
    SendMessage {
        #[source]
        source: SendMessageError,
    },

    #[error("regenerate-message workflow failed")]
    RegenerateMessage {
        #[source]
        source: RegenerateMessageError,
    },

    #[error("retry-message workflow failed")]
    RetryMessage {
        #[source]
        source: RetryMessageError,
    },
}

pub type Result<T> = std::result::Result<T, MagentaError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorSeverity {
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorPresentation {
    pub code: &'static str,
    pub severity: ErrorSeverity,
    pub title: &'static str,
    pub message: &'static str,
}

impl MagentaError {
    /// Returns stable, privacy-safe copy suitable for display to the user.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub const fn presentation(&self) -> ErrorPresentation {
        match self {
            Self::StorageInitialize { source }
                if matches!(source.kind, magenta_core::StorageErrorKind::Conflict) =>
            {
                ErrorPresentation {
                    code: "MAG-HISTORY-IN-USE",
                    severity: ErrorSeverity::Warning,
                    title: "History is open in another window",
                    message: "Use the other Magenta window, or close it and retry here.",
                }
            }
            Self::StorageInitialize { source }
                if matches!(
                    source.kind,
                    magenta_core::StorageErrorKind::UnsupportedVersion
                ) =>
            {
                ErrorPresentation {
                    code: "MAG-STORAGE-NEWER",
                    severity: ErrorSeverity::Error,
                    title: "History needs a newer Magenta",
                    message: "Open this history with the version that created it or a newer version.",
                }
            }
            Self::StorageInitialize { .. } => ErrorPresentation {
                code: "MAG-STORAGE-INIT",
                severity: ErrorSeverity::Error,
                title: "History unavailable",
                message: concat!(
                    "Magenta could not open local history. ",
                    "Retry from the sidebar before sending messages."
                ),
            },
            Self::Export { source } => export_error_presentation(source),
            Self::ExportFocus => ErrorPresentation {
                code: "MAG-EXPORT-FOCUS",
                severity: ErrorSeverity::Warning,
                title: "Copy interrupted",
                message: "Return to Magenta and choose Copy again.",
            },
            Self::ExportPicker { .. } => ErrorPresentation {
                code: "MAG-EXPORT-PICKER",
                severity: ErrorSeverity::Error,
                title: "Save dialog unavailable",
                message: "Check the desktop file picker or copy the transcript instead.",
            },
            Self::StorageLoad { .. } => ErrorPresentation {
                code: "MAG-STORAGE-LOAD",
                severity: ErrorSeverity::Error,
                title: "History could not be loaded",
                message: "Your current conversation was kept. Try opening the conversation again.",
            },
            Self::StorageWrite { .. } => ErrorPresentation {
                code: "MAG-STORAGE-WRITE",
                severity: ErrorSeverity::Error,
                title: "Changes could not be saved",
                message: concat!(
                    "Your response is still visible. ",
                    "Retry saving before leaving this conversation."
                ),
            },
            Self::ThemeLoad { .. } => ErrorPresentation {
                code: "MAG-THEME-LOAD",
                severity: ErrorSeverity::Warning,
                title: "Theme fallback enabled",
                message: concat!(
                    "Magenta could not load its bundled theme, ",
                    "so the default dark theme is in use."
                ),
            },
            Self::ThemeNotFound { .. } => ErrorPresentation {
                code: "MAG-THEME-NOT-FOUND",
                severity: ErrorSeverity::Error,
                title: "Theme unavailable",
                message: "The selected theme is no longer available. Your current theme was kept.",
            },
            Self::WindowOpen { .. } => ErrorPresentation {
                code: "MAG-WINDOW-OPEN",
                severity: ErrorSeverity::Error,
                title: "Magenta could not open",
                message: "The main window could not be created. Restart Magenta and try again.",
            },
            Self::Diagnostics { .. } => ErrorPresentation {
                code: "MAG-DIAGNOSTICS",
                severity: ErrorSeverity::Warning,
                title: "Local diagnostics unavailable",
                message: concat!(
                    "Magenta could not create its local log file. ",
                    "Diagnostics will be written to the console instead."
                ),
            },
            Self::ProjectPicker { .. } => ErrorPresentation {
                code: "MAG-PROJECT-PICKER",
                severity: ErrorSeverity::Warning,
                title: "Could not open the folder picker",
                message: "Try selecting a project from the sidebar.",
            },
            Self::ProjectSelection { .. } => ErrorPresentation {
                code: "MAG-PROJECT-SELECT",
                severity: ErrorSeverity::Warning,
                title: "Could not attach the project",
                message: "Check access to the folder and try again.",
            },
            Self::AttachmentPicker { .. } => ErrorPresentation {
                code: "MAG-ATTACHMENT-PICKER",
                severity: ErrorSeverity::Warning,
                title: "Images could not be selected",
                message: concat!(
                    "The system image picker could not be opened. ",
                    "Try adding the reference images again."
                ),
            },
            Self::ProviderGeneration { .. } => ErrorPresentation {
                code: "MAG-PROVIDER-GENERATION",
                severity: ErrorSeverity::Error,
                title: "Response could not be generated",
                message: concat!(
                    "The selected model could not finish the response. ",
                    "Try again or choose another model."
                ),
            },
            Self::SendMessage { source } => send_message_presentation(source),
            Self::RegenerateMessage { source } => match source {
                RegenerateMessageError::Storage(error) => match error.kind {
                    magenta_core::StorageErrorKind::ProjectChanged => PROJECT_CHANGED,
                    magenta_core::StorageErrorKind::ContextTooLarge => {
                        context_too_large_presentation()
                    }
                    _ => ErrorPresentation {
                        code: "MAG-REGENERATE-MESSAGE",
                        severity: ErrorSeverity::Error,
                        title: "Response could not be regenerated",
                        message: concat!(
                            "Magenta could not prepare this response. ",
                            "Try another completed response."
                        ),
                    },
                },
                RegenerateMessageError::Command(error) => command_error_presentation(error),
            },
            Self::RetryMessage { source } => match source {
                RetryMessageError::Storage(error) => match error.kind {
                    magenta_core::StorageErrorKind::ProjectChanged => PROJECT_CHANGED,
                    magenta_core::StorageErrorKind::ContextTooLarge => {
                        context_too_large_presentation()
                    }
                    _ => ErrorPresentation {
                        code: "MAG-RETRY-MESSAGE",
                        severity: ErrorSeverity::Error,
                        title: "Response could not be retried",
                        message: "Magenta kept the failed response. Try again or prepare a continuation.",
                    },
                },
                RetryMessageError::Command(error) => command_error_presentation(error),
                RetryMessageError::AgentContinuation => ErrorPresentation {
                    code: "MAG-RETRY-AGENT-CONTINUATION",
                    severity: ErrorSeverity::Warning,
                    title: "Continue from the completed work",
                    message: "This agent response may have changed files. Review the workspace, then continue manually.",
                },
                RetryMessageError::WorkspaceUnavailable => ErrorPresentation {
                    code: "MAG-RETRY-AGENT-WORKSPACE",
                    severity: ErrorSeverity::Warning,
                    title: "Workspace unavailable",
                    message: "Choose the conversation workspace again, then prepare a continuation.",
                },
                RetryMessageError::WorkspaceSession(_) => ErrorPresentation {
                    code: "MAG-RETRY-AGENT-SESSION",
                    severity: ErrorSeverity::Warning,
                    title: "Workspace is busy",
                    message: "Wait for the response to finish and review any staged changes before retrying.",
                },
            },
        }
    }
}

/// Maps provider failures to safe account/model-settings copy.
#[must_use]
pub const fn provider_error_presentation(
    kind: magenta_core::ProviderErrorKind,
) -> ErrorPresentation {
    match kind {
        magenta_core::ProviderErrorKind::AuthenticationTimeout => ErrorPresentation {
            code: "MAG-ACCOUNT-TIMEOUT",
            severity: ErrorSeverity::Warning,
            title: "Sign-in timed out",
            message: "Choose Connect ChatGPT again and finish in the new browser tab within five minutes.",
        },
        magenta_core::ProviderErrorKind::CredentialStore => ErrorPresentation {
            code: "MAG-ACCOUNT-KEYRING",
            severity: ErrorSeverity::Error,
            title: "Keyring unavailable",
            message: "Unlock your system keyring and retry. You may need to sign in again.",
        },
        magenta_core::ProviderErrorKind::AuthenticationRequired => ErrorPresentation {
            code: "MAG-ACCOUNT-AUTH",
            severity: ErrorSeverity::Error,
            title: "Sign-in required",
            message: "Reconnect the provider account to load models and generate responses.",
        },
        magenta_core::ProviderErrorKind::PermissionDenied => ErrorPresentation {
            code: "MAG-ACCOUNT-PERMISSION",
            severity: ErrorSeverity::Error,
            title: "Account access denied",
            message: "This account cannot access the requested provider resource.",
        },
        magenta_core::ProviderErrorKind::RateLimited => ErrorPresentation {
            code: "MAG-ACCOUNT-RATE-LIMIT",
            severity: ErrorSeverity::Warning,
            title: "Provider is temporarily busy",
            message: "Wait a moment, then reload the account or models.",
        },
        magenta_core::ProviderErrorKind::Transport => ErrorPresentation {
            code: "MAG-ACCOUNT-CONNECTION",
            severity: ErrorSeverity::Error,
            title: "Provider connection failed",
            message: "Check the connection and retry loading the account.",
        },
        magenta_core::ProviderErrorKind::ServiceUnavailable => ErrorPresentation {
            code: "MAG-ACCOUNT-SERVICE",
            severity: ErrorSeverity::Error,
            title: "Provider unavailable",
            message: "The provider is temporarily unavailable. Retry in a moment.",
        },
        _ => ErrorPresentation {
            code: "MAG-ACCOUNT-LOAD",
            severity: ErrorSeverity::Error,
            title: "Provider setup unavailable",
            message: "Magenta could not finish loading this provider. Retry from settings.",
        },
    }
}

const fn send_message_presentation(source: &SendMessageError) -> ErrorPresentation {
    use magenta_core::StorageErrorKind;

    match source {
        SendMessageError::EmptyPrompt => ErrorPresentation {
            code: "MAG-SEND-EMPTY",
            severity: ErrorSeverity::Warning,
            title: "Add a message or image",
            message: "Write a message or attach an image before sending.",
        },
        SendMessageError::Command(error) => command_error_presentation(error),
        SendMessageError::ProjectContext(error) => project_excerpt_presentation(error),
        SendMessageError::ProjectInstructionsTooLarge => ErrorPresentation {
            code: "MAG-PROJECT-INSTRUCTIONS-SIZE",
            severity: ErrorSeverity::Warning,
            title: "Project instructions are too large",
            message: "Shorten the project instructions to 8 KiB or less.",
        },
        SendMessageError::WorkspaceUnavailable => ErrorPresentation {
            code: "MAG-WORKSPACE-UNAVAILABLE",
            severity: ErrorSeverity::Warning,
            title: "Workspace unavailable",
            message: "Attach an existing project folder or detach the current project to continue.",
        },
        SendMessageError::WorkspaceSession(_) => ErrorPresentation {
            code: "MAG-WORKSPACE-SESSION",
            severity: ErrorSeverity::Warning,
            title: "Workspace is busy",
            message: "Wait for the response to finish and review any staged changes before sending another message.",
        },
        SendMessageError::Storage(error) => match error.kind {
            StorageErrorKind::TooManyAttachments => ErrorPresentation {
                code: "MAG-ATTACHMENT-COUNT",
                severity: ErrorSeverity::Warning,
                title: "Too many images",
                message: "Attach up to four images in one message.",
            },
            StorageErrorKind::AttachmentUnreadable => ErrorPresentation {
                code: "MAG-ATTACHMENT-READ",
                severity: ErrorSeverity::Warning,
                title: "Image unavailable",
                message: "Check that each image is still available, then try again.",
            },
            StorageErrorKind::UnsupportedAttachment => ErrorPresentation {
                code: "MAG-ATTACHMENT-TYPE",
                severity: ErrorSeverity::Warning,
                title: "Unsupported image",
                message: SUPPORTED_IMAGE_GUIDANCE,
            },
            StorageErrorKind::AnimatedImage => ErrorPresentation {
                code: "MAG-ATTACHMENT-ANIMATED",
                severity: ErrorSeverity::Warning,
                title: "Animated GIF not supported",
                message: SUPPORTED_IMAGE_GUIDANCE,
            },
            StorageErrorKind::AttachmentTooLarge => ErrorPresentation {
                code: "MAG-ATTACHMENT-SIZE",
                severity: ErrorSeverity::Warning,
                title: "Image is too large",
                message: "Each image must be 10 MiB or smaller.",
            },
            StorageErrorKind::ContextTooLarge => context_too_large_presentation(),
            _ => ErrorPresentation {
                code: "MAG-SEND-MESSAGE",
                severity: ErrorSeverity::Error,
                title: "Message could not be sent",
                message: "Magenta could not save this message. Try again.",
            },
        },
    }
}

pub const fn project_excerpt_presentation(error: &ProjectExcerptError) -> ErrorPresentation {
    let (title, message) = match error {
        ProjectExcerptError::Unavailable(_) => (
            "Project excerpt unavailable",
            "Choose a regular, unprotected UTF-8 file in the project. The file must be 1 MiB or smaller.",
        ),
        ProjectExcerptError::Changed | ProjectExcerptError::RangeUnavailable => (
            "Project excerpt changed",
            "Remove the excerpt, reopen the file, and attach the current text.",
        ),
        ProjectExcerptError::TooLarge => (
            "Project excerpt is too large",
            "Select a smaller range of lines. Each attachment must fit in 8 KiB.",
        ),
        ProjectExcerptError::WrongProject => (
            "Project selection changed",
            "Attach a file from the current project.",
        ),
        ProjectExcerptError::TooMany => (
            "Too many project excerpts",
            "Attach up to four project excerpts per message.",
        ),
    };
    ErrorPresentation {
        code: "MAG-PROJECT-EXCERPT",
        severity: ErrorSeverity::Warning,
        title,
        message,
    }
}

const fn command_error_presentation(error: &CommandResolutionError) -> ErrorPresentation {
    match error {
        CommandResolutionError::Unavailable { .. } => ErrorPresentation {
            code: "MAG-COMMAND-UNAVAILABLE",
            severity: ErrorSeverity::Warning,
            title: "Command unavailable",
            message: "This command is no longer supplied by the selected provider.",
        },
        CommandResolutionError::WrongMode { .. } => ErrorPresentation {
            code: "MAG-COMMAND-MODE",
            severity: ErrorSeverity::Warning,
            title: "Command needs a project",
            message: "Attach a project to use this command.",
        },
        CommandResolutionError::MissingSubject { .. } => ErrorPresentation {
            code: "MAG-COMMAND-SUBJECT",
            severity: ErrorSeverity::Warning,
            title: "Add a command subject",
            message: "This command needs text or an attachment before it can be sent.",
        },
    }
}

pub const PROJECT_CHANGED: ErrorPresentation = ErrorPresentation {
    code: "MAG-REPLAY-PROJECT",
    severity: ErrorSeverity::Warning,
    title: "Project selection changed",
    message: "This response used a different project selection. Send a new message to use the current selection.",
};

const fn context_too_large_presentation() -> ErrorPresentation {
    ErrorPresentation {
        code: "MAG-CONTEXT-TOO-LARGE",
        severity: ErrorSeverity::Warning,
        title: "Context limit reached",
        message: "Shorten this message or remove some images and context, then try again.",
    }
}

const fn export_error_presentation(error: &magenta_application::ExportError) -> ErrorPresentation {
    use magenta_application::ExportError;
    let (code, title, message) = match error {
        ExportError::Pending => {
            return ErrorPresentation {
                code: "MAG-EXPORT-PENDING",
                severity: ErrorSeverity::Warning,
                title: "Wait for this reply to save",
                message: "Finish or stop the reply and retry any failed save before exporting.",
            };
        }
        ExportError::AlreadyExists => (
            "MAG-EXPORT-EXISTS",
            "File already exists",
            "Choose a new filename. The existing file is unchanged.",
        ),
        ExportError::Write(_) => (
            "MAG-EXPORT-WRITE",
            "Couldn’t save the file",
            "Check disk space or choose another folder.",
        ),
        ExportError::Read(_) | ExportError::Encode(_) => (
            "MAG-EXPORT-READ",
            "Couldn’t prepare this transcript",
            "Check that the conversation is still in history and try again.",
        ),
    };
    ErrorPresentation {
        code,
        title,
        message,
        severity: ErrorSeverity::Error,
    }
}

struct ErrorNotification;

/// Builds a persistent, deduplicated notification from a typed application
/// error. Raw sources and local paths are never included in the notification.
#[must_use]
pub fn notification_for_error(error: &MagentaError) -> Notification {
    let presentation = error.presentation();
    let message = format!("{} Reference: {}", presentation.message, presentation.code);
    error_toast_with_message(presentation, message)
        .id1::<ErrorNotification>(presentation.code)
        .autohide(presentation.severity == ErrorSeverity::Warning)
}

pub fn error_toast(presentation: ErrorPresentation) -> Notification {
    error_toast_with_message(presentation, presentation.message)
}

pub fn error_toast_with_message(
    presentation: ErrorPresentation,
    message: impl Into<SharedString>,
) -> Notification {
    let notification_type = match presentation.severity {
        ErrorSeverity::Warning => NotificationType::Warning,
        ErrorSeverity::Error => NotificationType::Error,
    };

    let message = message.into();
    let label: SharedString = format!("{}. {message}", presentation.title).into();
    Notification::new()
        .title(presentation.title)
        .message(message)
        // GPUI exposes the alert and Close, but its text runs have no nodes.
        // Keep the native title and body for layout and system delivery.
        .content(move |_, _, _| {
            div()
                .id("error-guidance")
                .absolute()
                .inset_0()
                .role(Role::Label)
                // AccessKit derives a Label node’s name from its value.
                .aria_value(label.clone())
                .into_any_element()
        })
        .with_type(notification_type)
        .autohide(true)
}

#[cfg(test)]
#[path = "../test/error.rs"]
mod tests;
