use std::path::{Path, PathBuf};

use gpui_kit::{Context, PathPromptOptions, Window};

use super::state::{PromptComposer, ReferenceImage};
use super::{MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS};
use crate::{ErrorPresentation, MagentaError};

impl PromptComposer {
    pub(super) fn choose_attachments(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.attachments.len() >= MAX_ATTACHMENTS {
            self.set_inline_error(
                ErrorPresentation {
                    code: "MAG-ATTACHMENT-COUNT",
                    severity: crate::ErrorSeverity::Warning,
                    title: "Four images already attached",
                    message: "Remove an image before adding another attachment.",
                },
                cx,
            );
            return;
        }

        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add images".into()),
        });
        self.attachment_task = Some(cx.spawn_in(window, async move |composer, window| {
            let selection = match picker.await {
                Ok(Ok(paths)) => paths,
                Ok(Err(source)) => {
                    _ = composer.update_in(window, |composer, _window, cx| {
                        composer.attachment_task = None;
                        let error = MagentaError::AttachmentPicker { source };
                        composer.set_inline_error(error.presentation(), cx);
                    });
                    return;
                }
                Err(_) => return,
            };
            let Some(paths) = selection else {
                _ = composer.update_in(window, |composer, _, _| composer.attachment_task = None);
                return;
            };

            let paths = window
                .background_executor()
                .spawn(async move {
                    paths
                        .into_iter()
                        .map(|path| {
                            let metadata = std::fs::metadata(&path).ok();
                            let readable =
                                metadata.as_ref().is_some_and(std::fs::Metadata::is_file)
                                    && std::fs::File::open(&path).is_ok();
                            let byte_size = metadata.map(|metadata| metadata.len());
                            (path, readable, byte_size)
                        })
                        .collect::<Vec<_>>()
                })
                .await;

            _ = composer.update_in(window, |composer, window, cx| {
                composer.clear_model_retry(cx);
                composer.add_attachments(paths, window, cx);
                composer.attachment_task = None;
            });
        }));
    }

    fn add_attachments(
        &mut self,
        paths: Vec<(PathBuf, bool, Option<u64>)>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let before = self.attachments.len();
        let mut unsupported = 0;
        let mut unreadable = 0;
        let mut too_large = 0;
        let mut duplicates = 0;
        let mut overflow = 0;

        for (path, readable, byte_size) in paths {
            if !is_supported_image(&path) {
                unsupported += 1;
            } else if !readable {
                unreadable += 1;
            } else if byte_size.is_none_or(|size| size > MAX_ATTACHMENT_BYTES) {
                too_large += 1;
            } else if self
                .attachments
                .iter()
                .any(|attachment| attachment.path == path)
            {
                duplicates += 1;
            } else if self.attachments.len() >= MAX_ATTACHMENTS {
                overflow += 1;
            } else {
                self.attachments.push(ReferenceImage::new(path));
            }
        }

        let skipped = unsupported + unreadable + too_large + duplicates + overflow;
        if skipped > 0 {
            let message = if skipped == unsupported {
                crate::error::SUPPORTED_IMAGE_GUIDANCE
            } else if skipped == unreadable {
                "Check that Magenta can read the selected files."
            } else if skipped == too_large {
                "Choose images of 10 MiB or less each."
            } else if skipped == duplicates {
                "The selected images are already attached."
            } else if skipped == overflow {
                "Remove an image first. Each message can include up to four."
            } else {
                "Choose up to four different, readable PNG, JPEG or WebP files of 10 MiB or less each."
            };
            self.set_inline_error(
                ErrorPresentation {
                    code: "MAG-ATTACHMENT-SKIPPED",
                    severity: crate::ErrorSeverity::Warning,
                    title: if skipped == 1 {
                        "Image not added"
                    } else {
                        "Some images were not added"
                    },
                    message,
                },
                cx,
            );
        } else if self.attachments.len() != before {
            self.images_changed(before, cx);
        } else {
            cx.notify();
        }
    }

    fn images_changed(&mut self, previous_count: usize, cx: &mut Context<'_, Self>) {
        // Adding a file can resolve a picker warning. Removing one also
        // invalidates the previous send result for the old set of files.
        // The next send validates the remaining images again.
        let removed = self.attachments.len() < previous_count;
        if self.inline_error.is_some_and(|error| {
            matches!(
                error.code,
                "MAG-ATTACHMENT-SKIPPED" | "MAG-ATTACHMENT-PICKER" | "MAG-ATTACHMENT-COUNT"
            ) || (removed && error.code.starts_with("MAG-ATTACHMENT-"))
        }) {
            self.inline_error = None;
        }
        cx.notify();
    }

    pub(super) fn remove_attachment(&mut self, path: &Path, cx: &mut Context<'_, Self>) {
        let before = self.attachments.len();
        self.attachments
            .retain(|attachment| attachment.path != *path);
        if self.attachments.len() != before {
            self.images_changed(before, cx);
        }
    }
}

pub(super) fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
}
