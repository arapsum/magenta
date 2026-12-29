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
    Confirm,
}

struct ModelPickerBindings;

impl Global for ModelPickerBindings {}

pub(in crate::components::prompt_input) struct ModelPicker {
    pub search: Entity<InputState>,
    pub trigger: FocusHandle,
    // Last committed geometry only. The trigger can move when a draft
    // wraps, the project rail changes, or a large font is selected.
    pub surface_top: std::rc::Rc<std::cell::Cell<gpui_kit::Pixels>>,
    pub controls_top: std::rc::Rc<std::cell::Cell<gpui_kit::Pixels>>,
    pub open: bool,
    pub scroll: ScrollHandle,
    highlighted: Option<usize>,
    pub pending: Option<ModelDescriptor>,
    pub automatic: bool,
    pub effort: Option<EffortLevel>,
}

impl ModelPicker {
    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, PromptComposer>) -> Self {
        if !cx.has_global::<ModelPickerBindings>() {
            let search = Some("PromptModelPicker > Input");
            cx.bind_keys([
                KeyBinding::new("up", ModelPickerAction::Previous, search),
                KeyBinding::new("down", ModelPickerAction::Next, search),
                KeyBinding::new("enter", ModelPickerAction::Select, search),
                KeyBinding::new(
                    "ctrl-enter",
                    ModelPickerAction::Confirm,
                    Some("PromptModelPicker"),
                ),
                KeyBinding::new("escape", Cancel, search),
            ]);
            cx.set_global(ModelPickerBindings);
        }
        Self {
            search: cx
                .new(|cx| InputState::new(window, cx).placeholder("Search models by name or ID")),
            trigger: cx.focus_handle(),
            surface_top: std::rc::Rc::default(),
            controls_top: std::rc::Rc::default(),
            scroll: ScrollHandle::new(),
            highlighted: None,
            pending: None,
            open: false,
            automatic: false,
            effort: None,
        }
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut App) {
        self.pending = None;
        self.automatic = false;
        self.effort = None;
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
    pub(crate) const fn reset_model_menu(&mut self) {
        self.model_picker.open = false;
    }
    pub(crate) const fn model_menu_open(&self) -> bool {
        self.model_picker.open
    }
    pub(super) fn filter_changed(&mut self, cx: &App) {
        self.model_picker.reset_results();
        let query = self.model_picker.query(cx);
        let eligible = self
            .model_picker_options(&query)
            .into_iter()
            .any(|item| match item {
                ModelOption::Automatic => self.model_picker.automatic,
                ModelOption::Catalog(m) => self
                    .model_picker
                    .pending
                    .as_ref()
                    .is_some_and(|p| m.provider == p.provider && m.id == p.id),
                ModelOption::Unavailable(_) => false,
            });
        if !eligible {
            self.model_picker.pending = None;
            self.model_picker.effort = None;
            self.model_picker.automatic = false;
        }
    }

    pub(in crate::components::prompt_input) fn preview_choice(
        &mut self,
        model: Option<ModelDescriptor>,
        cx: &mut Context<'_, Self>,
    ) {
        self.model_picker.automatic = model.is_none();
        self.model_picker.effort = model.as_ref().map(|m| m.default_effort.clone());
        self.model_picker.pending = model;
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn preview_effort(
        &mut self,
        effort: EffortLevel,
        cx: &mut Context<'_, Self>,
    ) {
        // Pin the preview to the displayed model. A later catalog refresh
        // must not apply this choice to a different default.
        if self.model_picker.pending.is_none() {
            let Some(model) = self.model.clone() else {
                return;
            };
            self.model_picker.pending = Some(model);
        }
        self.model_picker.effort = Some(effort);
        cx.notify();
    }

    // The catalog can resolve a concrete model without pinning it to the
    // draft. Choosing an effort explicitly switches to a manual choice.
    pub(in crate::components::prompt_input) const fn picker_is_automatic(&self) -> bool {
        self.model_picker.automatic
            || (self.model_picker.pending.is_none()
                && self.model_picker.effort.is_none()
                && self.active_generation_is_automatic())
    }

    pub(in crate::components::prompt_input) fn picker_catalog_choice(
        &self,
    ) -> Option<(&ModelDescriptor, &EffortLevel)> {
        let proposed = self.model_picker.pending.as_ref().or(self.model.as_ref())?;
        let current = self
            .models
            .iter()
            .find(|m| m.provider == proposed.provider && m.id == proposed.id)?;
        let effort = self
            .model_picker
            .effort
            .as_ref()
            .or(self.effort.as_ref())
            .unwrap_or(&current.default_effort);
        current
            .available_efforts()
            .contains(effort)
            .then_some((current, effort))
    }

    pub(in crate::components::prompt_input) fn confirm_choice(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.model_picker.automatic {
            self.select_automatic(cx);
            return true;
        }
        let Some((current, effort)) = self.picker_catalog_choice() else {
            return false;
        };
        if self.model_picker.pending.is_some() || self.model_picker.effort.is_some() {
            let effort = effort.clone();
            self.select_model(current.clone(), cx);
            self.select_effort(effort, cx);
        }
        true
    }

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
        action: ModelPickerAction,
        cx: &mut Context<'_, Self>,
    ) {
        let query = self.model_picker.query(cx);
        let options = self.model_picker_options(&query);
        let active = self.model_picker.highlighted(&options, !query.is_empty());
        if action == ModelPickerAction::Select {
            match active.and_then(|index| options.get(index)) {
                Some(ModelOption::Automatic) => self.preview_choice(None, cx),
                Some(ModelOption::Catalog(model)) => {
                    self.preview_choice(Some((*model).clone()), cx);
                }
                _ => {}
            }
            return;
        }

        let mut selectable = options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| option.selectable().then_some(index));
        let next = if action == ModelPickerAction::Next {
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
