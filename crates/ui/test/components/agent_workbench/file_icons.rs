use super::*;
use gpui_kit::{AssetSource as _, TestAppContext};

#[gpui_kit::test]
fn file_glyphs_distinguish_languages_documents_configuration_and_fallbacks(cx: &TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| {
        let cases = [
            ("src/App.RS", FileGlyph::Artwork("icons/language-rust.svg")),
            (
                "scripts/review.PY",
                FileGlyph::Artwork("icons/language-python.svg"),
            ),
            (
                "ui/index.tsx",
                FileGlyph::Artwork("icons/language-react.svg"),
            ),
            (
                "src/app.ts",
                FileGlyph::Artwork("icons/language-typescript.svg"),
            ),
            ("src/app.test.js", FileGlyph::Symbol(Glyph::FlaskConical)),
            ("src/App.SPEC.TSX", FileGlyph::Symbol(Glyph::FlaskConical)),
            (
                "package.json",
                FileGlyph::Artwork("icons/language-nodejs.svg"),
            ),
            (
                "packages/ui/index.mjs",
                FileGlyph::Artwork("icons/language-javascript.svg"),
            ),
            ("settings.JSON", FileGlyph::Symbol(Glyph::Braces)),
            (".gitignore", FileGlyph::Symbol(Glyph::Settings)),
            ("Cargo.toml", FileGlyph::Symbol(Glyph::Settings)),
            ("docs/README.md", FileGlyph::Symbol(Glyph::BookOpen)),
            ("LICENSE", FileGlyph::Symbol(Glyph::FileText)),
            ("public/logo.svg", FileGlyph::Symbol(Glyph::Image)),
            ("binary", FileGlyph::Symbol(Glyph::File)),
            ("vendor/data.unknown", FileGlyph::Symbol(Glyph::File)),
        ];
        for (path, expected) in cases {
            assert_eq!(file_glyph(path, cx).0, expected, "{path}");
        }
    });
}

#[test]
fn extra_file_glyphs_are_in_the_application_icon_bundle() {
    for icon in [Glyph::Braces, Glyph::Image, Glyph::FlaskConical] {
        assert!(crate::UiIcons.load(&icon.path()).unwrap().is_some());
    }
}
