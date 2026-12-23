use gpui_kit::assets::IconName as Glyph;

use super::*;

#[derive(Debug, Eq, PartialEq)]
enum FileGlyph {
    Artwork(&'static str),
    Symbol(Glyph),
}

fn file_glyph(path: &str, cx: &App) -> (FileGlyph, Hsla) {
    use FileGlyph::{Artwork, Symbol};

    let path = Path::new(path);
    let name = path
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or("");
    let extension = path
        .extension()
        .and_then(|part| part.to_str())
        .unwrap_or("");
    let theme = cx.theme();

    match (
        name.to_ascii_lowercase().as_str(),
        extension.to_ascii_lowercase().as_str(),
    ) {
        (".bashrc" | ".zshrc" | ".profile", _) | (_, "sh" | "bash" | "zsh") => {
            (Artwork("icons/language-bash.svg"), theme.green)
        }
        (_, "rs") => (Artwork("icons/language-rust.svg"), theme.yellow),
        ("package.json" | "package-lock.json", _) => {
            (Artwork("icons/language-nodejs.svg"), theme.green)
        }
        (name, "js" | "ts" | "jsx" | "tsx" | "cjs" | "mjs" | "mts" | "cts")
            if matches!(name.rsplit('.').nth(1), Some("test" | "spec")) =>
        {
            (Symbol(Glyph::FlaskConical), theme.green)
        }
        (_, "tsx" | "jsx") => (Artwork("icons/language-react.svg"), theme.cyan),
        (_, "ts" | "mts" | "cts") => (Artwork("icons/language-typescript.svg"), theme.blue),
        (_, "js" | "mjs" | "cjs") => (Artwork("icons/language-javascript.svg"), theme.yellow),
        (_, "py" | "pyi") => (Artwork("icons/language-python.svg"), theme.blue),
        (_, "c" | "h") => (Artwork("icons/language-c.svg"), theme.blue),
        (_, "cc" | "cpp" | "cxx" | "hpp") => (Artwork("icons/language-cpp.svg"), theme.blue),
        (_, "cs") => (Artwork("icons/language-csharp.svg"), theme.magenta),
        (_, "java") => (Artwork("icons/language-java.svg"), theme.yellow),
        (_, "kt" | "kts") => (Artwork("icons/language-kotlin.svg"), theme.magenta),
        (_, "zig") => (Artwork("icons/language-zig.svg"), theme.yellow),
        ("cmakelists.txt" | "dockerfile" | "makefile", _)
        | (_, "cmake" | "css" | "go" | "html" | "rb" | "sql" | "swift") => {
            (Artwork("icons/code.svg"), theme.blue)
        }
        (_, "json" | "jsonc" | "json5" | "xml" | "yaml" | "yml") => {
            (Symbol(Glyph::Braces), theme.magenta)
        }
        (".editorconfig" | ".env" | ".gitattributes" | ".gitignore", _)
        | (_, "cfg" | "conf" | "ini" | "lock" | "toml") => {
            (Symbol(Glyph::Settings), theme.muted_foreground)
        }
        (_, "md" | "markdown" | "rst" | "adoc") => (Symbol(Glyph::BookOpen), theme.cyan),
        ("changelog" | "license" | "readme", _) | (_, "txt") => {
            (Symbol(Glyph::FileText), theme.muted_foreground)
        }
        (_, "avif" | "gif" | "ico" | "jpeg" | "jpg" | "png" | "svg" | "webp") => {
            (Symbol(Glyph::Image), theme.cyan)
        }
        _ => (Symbol(Glyph::File), theme.muted_foreground),
    }
}

pub(super) fn file_icon(path: &str, cx: &App) -> AnyElement {
    let (glyph, color) = file_glyph(path, cx);
    match glyph {
        FileGlyph::Artwork(path) => {
            if let Some(art) = super::super::language_art::language_art(path, cx) {
                return art;
            }
            Icon::empty().path(path)
        }
        FileGlyph::Symbol(glyph) => Icon::new(glyph),
    }
    .size(px(14.))
    .flex_none()
    .text_color(color)
    .into_any_element()
}

#[cfg(test)]
#[path = "../../../test/components/agent_workbench/file_icons.rs"]
mod tests;
