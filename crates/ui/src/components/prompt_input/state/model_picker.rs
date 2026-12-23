use gpui_kit::{
    FocusHandle, Global, KeyBinding, Point, ScrollHandle, base::actions::Cancel,
    component::input::InputState,
};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(in crate::components::prompt_input) enum ModelPickerAction {
    Previous,
    Next,
    Select,
}

struct ModelPickerBindings;

impl Global for ModelPickerBindings {}

pub(in crate::components::prompt_input) struct ModelPicker {
    pub search: Entity<InputState>,
    pub trigger: FocusHandle,
    pub scroll: ScrollHandle,
    highlighted: Option<usize>,
}

impl ModelPicker {
    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, PromptComposer>) -> Self {
        if !cx.has_global::<ModelPickerBindings>() {
            let search = Some("PromptModelPicker > Input");
            cx.bind_keys([
                KeyBinding::new("up", ModelPickerAction::Previous, search),
                KeyBinding::new("down", ModelPickerAction::Next, search),
                KeyBinding::new("enter", ModelPickerAction::Select, search),
                KeyBinding::new("escape", Cancel, search),
            ]);
            cx.set_global(ModelPickerBindings);
        }
        Self {
            search: cx
                .new(|cx| InputState::new(window, cx).placeholder("Search models by name or ID")),
            trigger: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            highlighted: None,
        }
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut App) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.reset_results();
    }

    pub(super) fn reset_results(&mut self) {
        self.highlighted = None;
        self.scroll.set_offset(Point::default());
    }

    pub fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    pub fn highlighted(&self, options: &[ModelOption<'_>], searching: bool) -> Option<usize> {
        self.highlighted
            .filter(|&index| options.get(index).is_some_and(|option| option.selectable()))
            .or_else(|| {
                if searching {
                    options.iter().position(|option| option.selectable())
                } else {
                    None
                }
            })
    }
}

#[derive(Clone, Copy)]
pub(in crate::components::prompt_input) enum ModelOption<'a> {
    Automatic,
    Catalog(&'a ModelDescriptor),
    Unavailable(&'a ModelDescriptor),
}

impl ModelOption<'_> {
    pub const fn selectable(self) -> bool {
        !matches!(self, Self::Unavailable(_))
    }
}

impl PromptComposer {
    pub(in crate::components::prompt_input) fn model_picker_options(
        &self,
        query: &str,
    ) -> Vec<ModelOption<'_>> {
        let matches = |model: &ModelDescriptor| {
            if query.is_empty() {
                return true;
            }
            let name = model.display_name.to_lowercase();
            let id = model.id.0.to_lowercase();
            query
                .split_whitespace()
                .all(|term| name.contains(term) || id.contains(term))
        };
        let automatic = query
            .split_whitespace()
            .all(|term| "automatic".contains(term))
            .then_some(ModelOption::Automatic);
        let unavailable = self.model.as_ref().filter(|model| {
            self.model_catalog_state.is_loaded() && !self.active_model_available() && matches(model)
        });

        automatic
            .into_iter()
            .chain(unavailable.map(ModelOption::Unavailable))
            .chain(
                self.models
                    .iter()
                    .filter(|model| matches(model))
                    .map(ModelOption::Catalog),
            )
            .collect()
    }

    pub(in crate::components::prompt_input) fn on_model_picker_action(
        &mut self,
        action: &ModelPickerAction,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let query = self.model_picker.query(cx);
        let options = self.model_picker_options(&query);
        let active = self.model_picker.highlighted(&options, !query.is_empty());
        if *action == ModelPickerAction::Select {
            match active.and_then(|index| options.get(index)) {
                Some(ModelOption::Automatic) => self.select_automatic(cx),
                Some(ModelOption::Catalog(model)) => self.select_model((*model).clone(), cx),
                _ => {}
            }
            return;
        }

        let mut selectable = options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| option.selectable().then_some(index));
        let next = if *action == ModelPickerAction::Next {
            selectable
                .clone()
                .find(|&index| active.is_none_or(|active| index > active))
                .or_else(|| selectable.next())
        } else {
            selectable
                .clone()
                .rfind(|&index| active.is_none_or(|active| index < active))
                .or_else(|| selectable.next_back())
        };
        if let Some(index) = next {
            self.model_picker.highlighted = Some(index);
            self.model_picker.scroll.scroll_to_item(index);
            cx.notify();
        }
    }
}
