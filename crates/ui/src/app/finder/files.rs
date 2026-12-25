//! Quick Open keeps an in-memory file list for the current picker only.
use super::*;
use gpui_kit::{App, component::input::Position};
use std::path::{Path, PathBuf};

const VISIBLE_LIMIT: usize = 60;

pub(in crate::app) struct FileSearch {
    origin: (u64, PathBuf),
    paths: Vec<(String, String)>,
    matches: Vec<String>,
    position: Option<Position>,
    incomplete: bool,
    failed: bool,
    task: Option<Task<()>>,
}

fn rank(path: &str, word: &str) -> Option<u8> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if name == word || path == word {
        return Some(0);
    }
    if name.starts_with(word) {
        return Some(1);
    }
    if name.contains(word) {
        return Some(2);
    }
    if path.contains(word) {
        return Some(3);
    }
    // Match abbreviated paths such as "srclib" for "src/lib.rs".
    let mut chars = path.chars();
    word.chars()
        .all(|target| chars.any(|ch| ch == target))
        .then_some(4)
}

// One-based locations from compiler messages and the workbench clipboard.
fn location(query: &str) -> Option<(&str, Position)> {
    let suffix = |value: &str| {
        value
            .chars()
            .all(|ch| ch.is_ascii_digit())
            .then(|| value.parse::<u32>().ok()?.checked_sub(1))
            .flatten()
    };
    let (prefix, last) = query.rsplit_once(':')?;
    let number = suffix(last)?;
    let (name, line, character) = match prefix.rsplit_once(':') {
        Some((name, line)) if line.chars().all(|ch| ch.is_ascii_digit()) => {
            (name, suffix(line)?, number)
        }
        _ => (prefix, number, 0),
    };
    (!name.trim().is_empty()).then_some((name, Position { line, character }))
}

impl FileSearch {
    fn filter(&mut self, query: &str) {
        let query = query.trim();
        let target = location(query).filter(|_| {
            !self
                .paths
                .iter()
                .any(|(path, _)| path == query || path.rsplit('/').next() == Some(query))
        });
        self.position = target.map(|(_, pos)| pos);
        let query = target.map_or(query, |(name, _)| name);
        let exact = query;
        let query = query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let mut matches: Vec<_> = self
            .paths
            .iter()
            .filter_map(|(path, lower)| {
                let score = words.iter().try_fold(0_usize, |score, word| {
                    rank(lower, word).map(|points| score + usize::from(points))
                })?;
                Some((path != exact, score, path.len(), path))
            })
            .collect();
        matches.sort_unstable();
        self.matches = matches
            .into_iter()
            .take(VISIBLE_LIMIT)
            .map(|(_, _, _, path)| path.clone())
            .collect();
    }

    const fn status(&self) -> Option<&'static str> {
        if self.task.is_some() {
            Some("Looking for project files…")
        } else if self.failed {
            Some("Couldn’t list files. Check your project folder and reopen Files.")
        } else if self.incomplete {
            Some("Only part of the project could be listed. Browse Files for other paths.")
        } else if self.matches.is_empty() {
            Some("No matching project files. Try a shorter name.")
        } else if self.matches.len() == VISIBLE_LIMIT {
            Some("Showing the first 60 matches. Type more to narrow the list.")
        } else {
            None
        }
    }
}

impl MainView {
    pub(in crate::app) fn finder_project(&self, cx: &App) -> Option<(u64, PathBuf)> {
        self.tab.workbench.as_ref()?;
        self.projects.as_ref()?;
        if !crate::settings::active_backend(cx).supports_projects() {
            return None;
        }
        Some((self.tab.key(), self.tab.composer.read(cx).workspace_root()?))
    }

    pub(super) fn filter_file_paths(&mut self, query: &str, cx: &mut Context<'_, Self>) {
        self.finder_search_status = FinderSearchStatus::Idle;
        cx.notify();
        let Some(origin) = self.finder_project(cx) else {
            self.finder_files = None;
            return;
        };
        if let Some(search) = &mut self.finder_files
            && search.origin == origin
        {
            search.filter(query);
            return;
        }
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        let target = origin.clone();
        let task = cx.spawn(async move |view, cx| {
            let files = catalog.file_paths(target.1.clone()).await;
            _ = view.update(cx, |main, cx| {
                if main.finder_scope != FinderScope::Files
                    || main.finder_project(cx).as_ref() != Some(&target)
                {
                    return;
                }
                let Some(search) = &mut main.finder_files else {
                    return;
                };
                if search.origin != target {
                    return;
                }
                search.task = None;
                match files {
                    Ok(files) => {
                        search.incomplete = files.incomplete;
                        search.paths = files
                            .paths
                            .into_iter()
                            .map(|path| {
                                let lower = path.to_lowercase();
                                (path, lower)
                            })
                            .collect();
                        search.filter(&main.finder_input.read(cx).value());
                    }
                    Err(_) => search.failed = true,
                }
                cx.notify();
            });
        });
        self.finder_files = Some(FileSearch {
            origin,
            paths: Vec::new(),
            matches: Vec::new(),
            position: None,
            failed: false,
            incomplete: false,
            task: Some(task),
        });
    }

    fn active_file_search(&self, cx: &App) -> Option<&FileSearch> {
        let origin = self.finder_project(cx)?;
        self.finder_files
            .as_ref()
            .filter(|search| search.origin == origin)
    }

    pub(super) fn file_matches(&self, cx: &App) -> &[String] {
        self.active_file_search(cx)
            .map_or(&[], |search| search.matches.as_slice())
    }

    pub(super) fn open_finder_file(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Files
            || !self.file_matches(cx).contains(&path)
        {
            return;
        }
        let Some((_, root)) = self.finder_project(cx) else {
            return;
        };
        let Some(workbench) = self.tab.workbench.clone() else {
            return;
        };
        let target = self
            .active_file_search(cx)
            .and_then(|search| search.position);
        self.close_finder(window, cx);
        self.close_thread_find(false, window, cx);
        if workbench.update(cx, |workbench, cx| {
            workbench.quick_open(&root, path, target, window, cx)
        }) {
            self.park_tools(cx);
            self.tab.workbench_open = true;
            cx.notify();
        }
    }

    pub(super) fn file_rows(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> AnyElement {
        let status = self.active_file_search(cx).map_or(
            Some("Attach a project to search its files."),
            FileSearch::status,
        );
        let target = self
            .active_file_search(cx)
            .and_then(|search| search.position);
        v_flex()
            .flex_1()
            .min_h_0()
            .when(self.finder_project(cx).is_some(), |column| {
                column.child(Self::code_search_entry(width, cx))
            })
            .when_some(status, |column, text| {
                column.child(
                    div()
                        .flex_none()
                        .px(px(12.))
                        .py(px(8.))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(text),
                )
            })
            .child(
                self.finder_list()
                    .children(
                        self.file_matches(cx)
                            .iter()
                            .enumerate()
                            .map(|(index, path)| {
                                let selected = self.finder_selected == index;
                                let name = Path::new(path)
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or(path)
                                    .to_owned();
                                let name = if let Some(position) = target {
                                    format!(
                                        "{name} · Line {}, column {}",
                                        position.line + 1,
                                        position.character + 1
                                    )
                                } else {
                                    name
                                };
                                let path = path.clone();
                                Button::new(("finder-file", index))
                                    .debug_selector(move || format!("finder-file-{index}"))
                                    .ghost()
                                    .small()
                                    .role(Role::ListBoxOption)
                                    .accessibility_label(format!("Open {path}"))
                                    .tooltip(path.clone())
                                    .selected(selected)
                                    .w_full()
                                    .flex_none()
                                    .h(px(45.))
                                    .px(px(10.))
                                    .rounded(px(8.))
                                    .when(selected, |row| {
                                        row.bg(cx.theme().accent)
                                            .text_color(cx.theme().accent_foreground)
                                    })
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .min_w_0()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(13.))
                                                    .font_medium()
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.))
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(path.clone()),
                                            ),
                                    )
                                    .on_click(cx.listener(move |main, _, window, cx| {
                                        main.open_finder_file(path.clone(), window, cx);
                                    }))
                            }),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{location, rank};

    #[test]
    fn parse_locations_as_positive_line_and_optional_character() {
        for input in [
            "name:0",
            "name:0:4",
            "name:4:0",
            "name:4294967296",
            ":3",
            "a:b",
        ] {
            assert!(location(input).is_none());
        }
        let (path, pos) = location("dir/α beta.rs:4:7").unwrap();
        assert_eq!((path, pos.line, pos.character), ("dir/α beta.rs", 3, 6));
        let (path, pos) = location("src/name:part:5").unwrap();
        assert_eq!((path, pos.line, pos.character), ("src/name:part", 4, 0));
    }

    #[test]
    fn path_and_basename_matches_outrank_subsequences() {
        assert_eq!(rank("src/lib.rs", "lib.rs"), Some(0));
        assert_eq!(rank("src/lib.rs", "lib"), Some(1));
        assert_eq!(rank("src/lib.rs", "src/lib"), Some(3));
        assert_eq!(rank("src/lib.rs", "srclib"), Some(4));
        assert_eq!(rank("src/lib.rs", "nope"), None);
    }
}
