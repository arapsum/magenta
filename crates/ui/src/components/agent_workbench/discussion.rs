use super::*;
use std::path::Component;

const MAX_PASSAGE_BYTES: usize = 8 * 1024;

impl WorkbenchDiff {
    /// Include only the displayed hunk, excluding adjacent changes and the
    /// repository header. A side chat previews this exact snapshot before send.
    fn discussion(&self, path: &str) -> Result<String, &'static str> {
        let source = Path::new(path);
        if source
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
            || magenta_application::protected_text_path(source)
            || path.is_empty()
            || path.chars().any(char::is_control)
        {
            return Err("This file cannot be quoted in a side chat.");
        }
        let Some(start) = self.hunk_lines.get(self.selected_hunk) else {
            return Err("No change hunk to discuss.");
        };
        let mut passage = format!(
            "{path} · Change {} of {}\n",
            self.selected_hunk + 1,
            self.hunk_lines.len()
        );
        for (index, line) in self.raw.lines().enumerate().skip(*start) {
            if index != *start && (line.starts_with("@@") || line.starts_with("diff --git ")) {
                break;
            }
            if line.contains('\0') {
                return Err("Only text changes can be quoted.");
            }
            if passage.len() + line.len() + 1 > MAX_PASSAGE_BYTES {
                return Err("This change exceeds the 8 KiB limit for side chat.");
            }
            passage.push('\n');
            passage.push_str(line);
        }
        Ok(passage)
    }
}

impl AgentWorkbench {
    pub(super) fn discuss_change_button(
        &self,
        view: &Entity<Self>,
        tab: &WorkbenchTab,
        diff: &WorkbenchDiff,
    ) -> Button {
        let passage = diff.discussion(&tab.path);
        let root = self.project.as_ref().map(|project| project.root.clone());
        let tooltip = passage
            .as_ref()
            .map_or_else(|error| *error, |_| "Preview this hunk in a side chat");
        let view = view.clone();
        Button::new("discuss-workbench-change")
            .debug_selector(|| "discuss-workbench-change".into())
            .ghost()
            .xsmall()
            .compact()
            .icon(Icon::new(
                gpui_kit::assets::IconName::MessageCircleQuestionMark,
            ))
            .accessibility_label("Ask about this change")
            .tooltip(tooltip)
            .disabled(root.is_none() || passage.is_err())
            .on_click(move |_, _, cx| {
                let (Some(root), Ok(passage)) = (&root, &passage) else {
                    return;
                };
                view.update(cx, |workbench, cx| {
                    if workbench
                        .project
                        .as_ref()
                        .is_some_and(|project| project.root == *root)
                    {
                        cx.emit(AgentWorkbenchEvent::DiscussChange {
                            root: root.clone(),
                            passage: passage.clone(),
                        });
                    }
                });
            })
    }
}
