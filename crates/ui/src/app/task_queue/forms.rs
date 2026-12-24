use std::collections::BTreeSet;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Window,
    component::{
        Disableable as _, StyledExt as _,
        checkbox::Checkbox,
        h_flex,
        input::{Input, InputState, Textarea, TextareaState},
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use magenta_core::task_queue::{Definition, Item, ItemVersion, TestOutcome, TestResult};

use super::{
    QueueWindow, Screen,
    render::{button, hint},
};

pub(super) struct EditItem {
    pub(super) version: Option<ItemVersion>,
    title: Entity<InputState>,
    instructions: Entity<TextareaState>,
    prerequisites: BTreeSet<u64>,
}

pub(super) struct ClaimName {
    pub(super) version: ItemVersion,
    pub(super) name: Entity<InputState>,
    pub(super) destination: Entity<InputState>,
}

pub(super) struct TestForm {
    pub(super) version: ItemVersion,
    command: Entity<InputState>,
    notes: Entity<TextareaState>,
}

impl EditItem {
    pub(super) fn new(
        item: Option<&Item>,
        window: &mut Window,
        cx: &mut Context<'_, QueueWindow>,
    ) -> Self {
        let title = input(
            "e.g. Validate update requests",
            item.map_or("", |item| &item.definition().title),
            window,
            cx,
        );
        let instructions = textarea(
            item.map_or("", |item| &item.definition().instructions),
            window,
            cx,
        );
        title.read(cx).focus_handle(cx).focus(window, cx);
        Self {
            version: item.map(Item::version),
            title,
            instructions,
            prerequisites: item.map_or_else(BTreeSet::new, |item| {
                item.definition().prerequisites.clone()
            }),
        }
    }

    pub(super) fn definition(&self, cx: &App) -> Definition {
        Definition {
            title: self.title.read(cx).value().trim().to_owned(),
            instructions: self.instructions.read(cx).value().trim().to_owned(),
            prerequisites: self.prerequisites.clone(),
        }
    }

    pub(super) fn render(&self, view: &QueueWindow, cx: &Context<'_, QueueWindow>) -> AnyElement {
        let prerequisites = view
            .queue()
            .into_iter()
            .flat_map(magenta_core::task_queue::Queue::items)
            .filter(|item| self.version.is_none_or(|version| version.id != item.id()));
        v_flex()
            .w_full()
            .gap(px(16.))
            .child(heading(if self.version.is_some() {
                "Edit work item"
            } else {
                "Add work item"
            }))
            .child(field(
                "Title",
                single_line(&self.title, "Work item title", view.busy()),
            ))
            .child(field(
                "Implementation notes and acceptance checks",
                div()
                    .debug_selector(|| "queue-instructions".into())
                    .child(multi_line(
                        &self.instructions,
                        "Implementation notes and acceptance checks",
                        view.busy(),
                    ))
                    .into_any_element(),
            ))
            .when(prerequisites.clone().next().is_some(), |form| {
                form.child(field(
                    "Prerequisites",
                    v_flex()
                        .gap(px(8.))
                        .child(hint(
                            "This item becomes ready once these items are integrated.",
                            cx,
                        ))
                        .children(prerequisites.map(|item| {
                            let id = item.id();
                            div()
                                .debug_selector(move || format!("queue-prerequisite-{id}"))
                                .child(
                                    Checkbox::new(("queue-dependency", id))
                                        .label(item.definition().title.clone())
                                        .checked(self.prerequisites.contains(&id))
                                        .disabled(view.busy())
                                        .on_change(cx.listener(
                                            move |view, checked: &bool, _, cx| {
                                                if let Screen::Edit(form) = &mut view.screen {
                                                    if *checked {
                                                        form.prerequisites.insert(id);
                                                    } else {
                                                        form.prerequisites.remove(&id);
                                                    }
                                                    cx.notify();
                                                }
                                            },
                                        )),
                                )
                        })),
                ))
            })
            .child(h_flex().gap(px(8.)).child(button(
                "queue-save-item",
                "Save work item",
                true,
                !view.busy(),
                cx,
                |view, window, cx| view.save_item(window, cx),
            )))
            .into_any_element()
    }
}

impl ClaimName {
    pub(super) fn new(
        version: ItemVersion,
        window: &mut Window,
        cx: &mut Context<'_, QueueWindow>,
    ) -> Self {
        let name = input("e.g. Jamie or Build agent", "Me", window, cx);
        let destination = input("Next to the project folder", "", window, cx);
        name.read(cx).focus_handle(cx).focus(window, cx);
        Self {
            version,
            name,
            destination,
        }
    }

    pub(super) fn render(&self, view: &QueueWindow, cx: &Context<'_, QueueWindow>) -> AnyElement {
        v_flex()
            .gap(px(16.))
            .child(heading("Claim work item"))
            .child(field(
                "Claimant",
                single_line(&self.name, "Claimant", view.busy()),
            ))
            .child(field(
                "Worktree folder · optional",
                single_line(&self.destination, "Worktree folder", view.busy()),
            ))
            .child(button(
                "queue-prepare-claim",
                "Review worktree",
                true,
                !view.busy(),
                cx,
                |view, window, cx| view.prepare_claim(window, cx),
            ))
            .into_any_element()
    }
}

impl TestForm {
    pub(super) fn new(
        version: ItemVersion,
        test: Option<&TestResult>,
        window: &mut Window,
        cx: &mut Context<'_, QueueWindow>,
    ) -> Self {
        let command = input(
            "e.g. cargo test --lib",
            test.map_or("", |test| &test.command),
            window,
            cx,
        );
        let notes = textarea(test.map_or("", |test| &test.notes), window, cx);
        command.read(cx).focus_handle(cx).focus(window, cx);
        Self {
            version,
            command,
            notes,
        }
    }

    pub(super) fn result(&self, outcome: TestOutcome, cx: &App) -> TestResult {
        TestResult {
            command: self.command.read(cx).value().trim().to_owned(),
            notes: self.notes.read(cx).value().trim().to_owned(),
            outcome,
        }
    }

    pub(super) fn render(&self, view: &QueueWindow, cx: &Context<'_, QueueWindow>) -> AnyElement {
        let tip = view
            .item()
            .and_then(|item| item.state().review())
            .map_or("", |review| super::render::short_oid(&review.tip));
        v_flex()
            .gap(px(16.))
            .child(heading("Record test result"))
            .child(hint(
                format!("Record a check you ran on worktree commit {tip}."),
                cx,
            ))
            .child(field(
                "Test command or check",
                single_line(&self.command, "Test command or check", view.busy()),
            ))
            .child(field(
                "Notes",
                multi_line(&self.notes, "Test notes", view.busy()),
            ))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(button(
                        "queue-test-pass",
                        "Record pass",
                        true,
                        !view.busy(),
                        cx,
                        |view, window, cx| view.save_test(TestOutcome::Passed, window, cx),
                    ))
                    .child(button(
                        "queue-test-fail",
                        "Record failure",
                        false,
                        !view.busy(),
                        cx,
                        |view, window, cx| view.save_test(TestOutcome::Failed, window, cx),
                    )),
            )
            .into_any_element()
    }
}

fn input(
    placeholder: &'static str,
    value: &str,
    window: &mut Window,
    cx: &mut Context<'_, QueueWindow>,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx).placeholder(placeholder);
        input.set_value(value, window, cx);
        input
    })
}

fn textarea(
    value: &str,
    window: &mut Window,
    cx: &mut Context<'_, QueueWindow>,
) -> Entity<TextareaState> {
    cx.new(|cx| {
        let mut input = TextareaState::new(window, cx).rows(4);
        input.set_value(value, window, cx);
        input
    })
}

fn single_line(state: &Entity<InputState>, label: &'static str, disabled: bool) -> AnyElement {
    Input::new(state)
        .aria_label(label)
        .disabled(disabled)
        .w_full()
        .into_any_element()
}

fn multi_line(state: &Entity<TextareaState>, label: &'static str, disabled: bool) -> AnyElement {
    Textarea::new(state)
        .aria_label(label)
        .disabled(disabled)
        .w_full()
        .into_any_element()
}

fn field(label: &'static str, content: impl IntoElement) -> AnyElement {
    v_flex()
        .w_full()
        .gap(px(6.))
        .child(div().text_size(px(13.)).font_medium().child(label))
        .child(content)
        .into_any_element()
}

fn heading(label: &'static str) -> gpui_kit::Div {
    div().text_size(px(21.)).font_semibold().child(label)
}
