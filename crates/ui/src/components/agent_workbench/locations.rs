//! A short, project-local history of editor jumps. Never retain file contents.
use super::*;
use crate::components::visual::tabbable_button;

const HISTORY_LIMIT: usize = 64;
type Location = (String, Position);

#[derive(Default)]
pub(super) struct FileLocations {
    back: Vec<Location>,
    forward: Vec<Location>,
    navigating: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum VisitFile {
    Back,
    Forward,
}

impl VisitFile {
    const fn label(self) -> &'static str {
        match self {
            Self::Back => "Go back",
            Self::Forward => "Go forward",
        }
    }
}

fn remember(stack: &mut Vec<Location>, location: Location) {
    if stack.last() != Some(&location) {
        stack.push(location);
        if stack.len() > HISTORY_LIMIT {
            stack.remove(0);
        }
    }
}

impl AgentWorkbench {
    pub(super) fn file_location(&self, cx: &App) -> Option<Location> {
        let tab = &self.tabs[self.tab_index(self.active_path.as_deref()?)?];
        if tab.diff.is_some() || self.branch_review.has_preview() {
            return None;
        }
        let position = match tab.state {
            TabLoadState::Ready => tab.editor.read(cx).cursor_position(),
            TabLoadState::Loading => tab.pending_position?,
            TabLoadState::Failed(_) => return None,
        };
        Some((tab.path.clone(), position))
    }

    pub(super) fn record_jump(&mut self, to: &str, position: Option<Position>, cx: &App) {
        if self.locations.navigating {
            return;
        }
        if let Some((path, cursor)) = self.file_location(cx) {
            if path == to && position.is_none_or(|next| next == cursor) {
                return;
            }
            remember(&mut self.locations.back, (path, cursor));
        }
        self.locations.forward.clear();
    }

    pub(super) fn visit_file(
        &mut self,
        direction: VisitFile,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(root) = self.project.as_ref().map(|project| project.root.clone()) else {
            return;
        };
        let current = self.file_location(cx);
        loop {
            let target = match direction {
                VisitFile::Back => self.locations.back.pop(),
                VisitFile::Forward => self.locations.forward.pop(),
            };
            let Some(target) = target else {
                cx.notify();
                return;
            };
            if Some(&target) == current.as_ref() || self.has_file_proposal(&target.0) {
                continue;
            }
            if let Some(location) = current {
                let destination = match direction {
                    VisitFile::Back => &mut self.locations.forward,
                    VisitFile::Forward => &mut self.locations.back,
                };
                remember(destination, location);
            }
            // Opening through the standard path checks the root, re-reads closed
            // files and applies pending positions only while the editor has focus.
            self.locations.navigating = true;
            let explorer_open = self.explorer_open;
            self.quick_open(&root, target.0, Some(target.1), window, cx);
            self.explorer_open &= explorer_open;
            self.locations.navigating = false;
            break;
        }
    }

    pub(super) const fn has_locations(&self) -> bool {
        !self.locations.back.is_empty() || !self.locations.forward.is_empty()
    }

    pub(super) fn navigation_buttons(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let button = |direction: VisitFile, id: &'static str, icon: IconName, disabled: bool| {
            Button::new(id)
                .debug_selector(move || id.into())
                .ghost()
                .with_size(self.header_button_size())
                .icon(icon)
                .accessibility_label(direction.label())
                .tooltip_with_action(direction.label(), &direction, None)
                .disabled(disabled)
                .on_click(cx.listener(move |workbench, _, window, cx| {
                    workbench.visit_file(direction, window, cx);
                }))
                .map(|button| tabbable_button(button, !disabled))
        };
        h_flex()
            .flex_none()
            .child(button(
                VisitFile::Back,
                "workbench-back",
                IconName::ArrowLeft,
                self.locations.back.is_empty(),
            ))
            .child(button(
                VisitFile::Forward,
                "workbench-forward",
                IconName::ArrowRight,
                self.locations.forward.is_empty(),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_bounded_and_deduplicates_adjacent_jumps() {
        let mut stack = Vec::new();
        for line in 0..100 {
            for _ in 0..2 {
                remember(
                    &mut stack,
                    ("lib.rs".into(), Position { line, character: 0 }),
                );
            }
        }
        assert_eq!(stack.len(), HISTORY_LIMIT);
        assert_eq!(stack[0].1.line, 36);
        assert_eq!(stack.last().unwrap().1.line, 99);
    }
}
