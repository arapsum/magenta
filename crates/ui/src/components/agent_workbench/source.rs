//! File references are navigation, never a grant of project access.
use super::*;
use crate::components::visual::tabbable_button;

fn reference(text: &str) -> Option<(&str, Option<Position>)> {
    let (path, position) = match text.rsplit_once(':') {
        Some((path, n)) => (
            path,
            Some(Position {
                line: n.parse::<u32>().ok()?.checked_sub(1)?,
                character: 0,
            }),
        ),
        None => (text, None),
    };
    if path.is_empty()
        || path.len() > 1024
        || path.contains(['\\', '\n', '\r', ':'])
        || path.split('/').any(|p| matches!(p, "" | "." | ".."))
    {
        return None;
    }
    Some((path, position))
}

impl AgentWorkbench {
    pub(crate) fn known_source(&self, path: &str) -> bool {
        self.tab_index(path).is_some()
            || self
                .directories
                .get(path.rsplit_once('/').map_or("", |p| p.0))
                .is_some_and(|entries| {
                    entries
                        .iter()
                        .any(|entry| entry.kind == WorkspaceEntryKind::File && entry.path == path)
                })
    }
    pub(crate) fn answer_links(
        &self,
        view: &Entity<Self>,
        answer: &str,
        root: &Path,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.project.as_ref()?.root != root || self.section != WorkbenchSection::Files {
            return None;
        }
        let mut links = h_flex()
            .flex_none()
            .w_full()
            .px(px(12.))
            .py(px(6.))
            .gap(px(6.))
            .border_b_1()
            .border_color(cx.theme().border);
        let mut seen = Vec::new();
        for text in answer.split('\x60').take(96).skip(1).step_by(2) {
            let Some((path, pos)) = reference(text) else {
                continue;
            };
            if !self.known_source(path) || seen.contains(&text) {
                continue;
            }
            let target = view.downgrade();
            let path = path.to_owned();
            let root = root.to_owned();
            let index = seen.len();
            let name = format!("Open {text}");
            let button = Button::new(format!("source-link-{index}"))
                .debug_selector(move || format!("source-link-{index}"))
                .ghost()
                .flex_1()
                .min_w_0()
                .accessibility_label(name.clone())
                .tooltip(name)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().magenta)
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(text.to_owned()),
                )
                .on_click(move |_, w, cx| {
                    _ = target.update(cx, |bench, cx| {
                        if bench.known_source(&path) {
                            bench.quick_open(&root, path.clone(), pos, w, cx);
                        }
                    });
                });
            links = links.child(tabbable_button(button, true));
            seen.push(text);
            if seen.len() == 3 {
                break;
            }
        }
        (!seen.is_empty()).then(|| links.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_references_reject_ambiguous_or_outside_targets() {
        assert_eq!(reference("app/main.js:22").unwrap().1.unwrap().line, 21);
        for invalid in [
            "",
            "/root",
            "x/../y",
            "..",
            "./file",
            "file:0",
            "file:-1",
            "C:\\file",
            "file:31:3",
        ] {
            assert!(reference(invalid).is_none());
        }
    }
}
