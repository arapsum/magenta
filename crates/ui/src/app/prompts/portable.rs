use gpui_kit::{PathPromptOptions, component::Disableable as _};
use magenta_application::{
    PromptImportStatus, prompt_import_statuses, read_prompt_library, save_prompt_library,
};

use super::{render::button, *};
use crate::components::tabbable_button;

pub(super) struct ImportReview {
    incoming: Vec<PromptTemplate>,
    statuses: Vec<PromptImportStatus>,
    inspected: Option<usize>,
    stale: bool,
}

impl ImportReview {
    fn new(saved: &[PromptTemplate], incoming: Vec<PromptTemplate>) -> Self {
        let statuses = prompt_import_statuses(saved, &incoming);
        Self {
            incoming,
            statuses,
            inspected: None,
            stale: false,
        }
    }

    fn additions(&self) -> impl Iterator<Item = &PromptTemplate> {
        self.incoming
            .iter()
            .zip(&self.statuses)
            .filter_map(|(template, status)| {
                (*status == PromptImportStatus::New).then_some(template)
            })
    }
}

impl PromptLibrary {
    fn import_file(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() || !matches!(self.screen, Screen::Browse) {
            return;
        }
        self.error = None;
        self.notice = None;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a Magenta prompt library".into()),
        });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = match picker.await {
                Ok(Ok(Some(mut paths))) if paths.len() == 1 => {
                    let path = paths.remove(0);
                    window
                        .background_executor()
                        .spawn(async move {
                            read_prompt_library(&path)
                                .map(Some)
                                .map_err(|error| error.to_string())
                        })
                        .await
                }
                Ok(Err(_)) => Err("Could not open the file picker.".to_owned()),
                _ => Ok(None),
            };
            _ = view.update_in(window, |library, window, cx| {
                library.task = None;
                match result {
                    Ok(Some(incoming)) => {
                        library.screen =
                            Screen::ReviewImport(ImportReview::new(&library.prompts, incoming));
                        library.focus.focus(window, cx);
                    }
                    Ok(None) => library.search.focus_handle(cx).focus(window, cx),
                    Err(error) => {
                        library.error = Some(error);
                        library.search.focus_handle(cx).focus(window, cx);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn export_file(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() || !matches!(self.screen, Screen::Browse) {
            return;
        }
        self.error = None;
        self.notice = None;
        let store = self.store.clone();
        let folder = std::env::home_dir().unwrap_or_default();
        let picker = cx.prompt_for_new_path(&folder, Some("magenta-prompt-library.json"));
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = match picker.await {
                Ok(Ok(Some(path))) => {
                    window
                        .background_executor()
                        .spawn(async move {
                            let saved = store.load().map_err(|error| error.to_string())?;
                            save_prompt_library(&path, &saved)
                                .map_err(|error| error.to_string())?;
                            Ok(true)
                        })
                        .await
                }
                Ok(Err(_)) => Err("Could not open the file picker.".to_owned()),
                _ => Ok(false),
            };
            _ = view.update_in(window, |library, window, cx| {
                library.task = None;
                match result {
                    Ok(true) => library.notice = Some("Saved the prompt library JSON file.".into()),
                    Ok(false) => {}
                    Err(error) => library.error = Some(error),
                }
                library.search.focus_handle(cx).focus(window, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn confirm_import(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::ReviewImport(review) = &self.screen else {
            return;
        };
        if self.task.is_some() || review.stale {
            return;
        }
        let count = review.additions().count();
        if count == 0 {
            return;
        }
        let additions = review.additions().cloned().collect::<Vec<_>>();
        self.error = None;
        let expected = self.prompts.clone();
        let store = self.store.clone();
        let write = cx.background_executor().spawn(async move {
            let mut merged = expected.as_ref().clone();
            merged.extend(additions);
            store.save(&expected, &merged)?;
            Ok::<_, PromptStoreError>(merged)
        });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = write.await;
            _ = view.update_in(window, |library, window, cx| {
                library.task = None;
                match result {
                    Ok(merged) => {
                        library.replace_prompts(merged,cx);
                        library.browse(window, cx);
                        library.notice = Some(if count == 1 { "Imported 1 prompt.".into() } else { format!("Imported {count} prompts.") });
                    }
                    Err(PromptStoreError::Conflict) => {
                        if let Screen::ReviewImport(review) = &mut library.screen {
                            review.stale = true;
                        }
                        library.error = Some("The library changed elsewhere. Reload and review the updated import before confirming.".into());
                    }
                    Err(error) => library.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn refresh_import(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some()
            || !matches!(&self.screen, Screen::ReviewImport(review) if review.stale)
        {
            return;
        }
        self.error = None;
        let store = self.store.clone();
        let read = cx.background_executor().spawn(async move { store.load() });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = read.await;
            _ = view.update_in(window, |library, _, cx| {
                library.task = None;
                match result {
                    Ok(saved) => {
                        if let Screen::ReviewImport(review) = &mut library.screen {
                            review.statuses = prompt_import_statuses(&saved, &review.incoming);
                            review.stale = false;
                        }
                        library.replace_prompts(saved, cx);
                    }
                    Err(error) => library.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn portable_actions(
        &self,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let ready = self.task.is_none();
        let action = |id: &'static str, label: &'static str, icon| {
            Button::new(id)
                .debug_selector(move || id.into())
                .accessibility_id(id)
                .accessibility_label(label)
                .tooltip(label)
                .ghost()
                .small()
                .h(px(30.))
                .icon(icon)
                .text_color(cx.theme().secondary_foreground)
                .when(compact, |button| button.w(px(29.)).p_0())
                .when(!compact, |button| button.label(label))
                .disabled(!ready)
        };
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(tabbable_button(
                action("library-import-json", "Import JSON…", IconName::ArrowDown).on_click(
                    cx.listener(|library, _, window, cx| library.import_file(window, cx)),
                ),
                ready,
            ))
            .child(tabbable_button(
                action("library-export-json", "Export JSON…", IconName::ArrowUp).on_click(
                    cx.listener(|library, _, window, cx| library.export_file(window, cx)),
                ),
                ready,
            ))
    }

    pub(super) fn import_panel(&self, review: &ImportReview, cx: &Context<'_, Self>) -> AnyElement {
        let busy = self.task.is_some();
        let count = review.additions().count();
        let skipped = review.incoming.len() - count;
        let theme = cx.theme();
        v_flex()
            .id("library-import-review")
            .debug_selector(|| "library-import-review".into())
            .min_h_0()
            .flex_1()
            .child(v_flex()
                .gap(px(4.))
                .px(px(16.))
                .py(px(10.))
                .child(div().font_medium().child(format!("{count} new · {skipped} skipped")))
                .child(div().text_size(px(12.)).text_color(theme.muted_foreground)
                    .child("Names already in the library keep their saved prompts. Select an entry to inspect its text.")))
            .child(v_flex()
                .id("library-import-entries")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .gap(px(6.))
                .px(px(16.))
                .pb(px(8.))
                .children(review.incoming.iter().enumerate().map(|(index, template)| {
                    Self::import_row(review, index, template, cx)
                })))
            .child(Self::footer(cx)
                .child(tabbable_button(self.cancel(cx), !busy))
                .when(review.stale, |row| row.child(tabbable_button(button("library-import-refresh", "Reload and review").outline().disabled(busy)
                    .on_click(cx.listener(|library, _, window, cx| library.refresh_import(window, cx))), !busy)))
                .when(!review.stale, |row| row.child(tabbable_button(button("library-confirm-import", "Import new prompts").primary().disabled(busy || count == 0)
                    .on_click(cx.listener(|library, _, window, cx| library.confirm_import(window, cx))), !busy && count != 0))))
            .into_any_element()
    }

    fn import_row(
        review: &ImportReview,
        index: usize,
        template: &PromptTemplate,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let status = match review.statuses[index] {
            PromptImportStatus::New => "New",
            PromptImportStatus::Identical => "Already saved",
            PromptImportStatus::NameInUse => "Name in use",
        };
        let open = review.inspected == Some(index);
        v_flex()
            .min_w_0()
            .gap(px(4.))
            .child(tabbable_button(
                Button::new(("library-import-entry", index))
                    .debug_selector(move || format!("library-import-entry-{index}"))
                    .accessibility_label(format!(
                        "{} {} · {status}",
                        if open { "Hide" } else { "Inspect" },
                        template.name
                    ))
                    .outline()
                    .small()
                    .w_full()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(template.name.clone()),
                            )
                            .child(div().flex_none().text_size(px(11.)).child(status))
                            .child(
                                Icon::new(if open {
                                    IconName::ChevronUp
                                } else {
                                    IconName::ChevronDown
                                })
                                .xsmall(),
                            ),
                    )
                    .on_click(cx.listener(move |library, _, _, cx| {
                        if let Screen::ReviewImport(review) = &mut library.screen {
                            review.inspected = (review.inspected != Some(index)).then_some(index);
                            cx.notify();
                        }
                    })),
                true,
            ))
            .when(open, |row| {
                row.child(
                    div()
                        .id(("library-import-body", index))
                        .debug_selector(|| "library-import-body".into())
                        .min_w_0()
                        .w_full()
                        .p(px(8.))
                        .rounded(px(6.))
                        .bg(cx.theme().secondary)
                        .text_size(px(12.))
                        .child(template.body.clone()),
                )
            })
    }
}
