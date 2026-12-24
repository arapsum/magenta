use super::{FormulaKey, MathMode, formulas, normalize_delimiters, render_formula};

#[test]
fn normalizes_backslash_delimiters_outside_code() {
    assert_eq!(
        normalize_delimiters(r"Use \(x^2\) and \[A = \pi r^2\]."),
        "Use $x^2$ and \n```magenta-math\nA = \\pi r^2\n```\n."
    );
}

#[test]
fn leaves_backslash_delimiters_in_code_untouched() {
    let source = "`\\(x\\)`\n```text\n\\[x\\]\n```";
    assert_eq!(normalize_delimiters(source), source);
}

#[test]
fn finds_inline_and_display_formulas() {
    assert_eq!(
        formulas("$x^2$\n\\[A = \\pi r^2\\]"),
        vec![
            FormulaKey::new("x^2", MathMode::Inline),
            FormulaKey::new("A = \\pi r^2", MathMode::Display),
        ]
    );
}

#[test]
fn ignores_unclosed_formulas_and_code() {
    assert_eq!(formulas("`$x$` and $unfinished"), Vec::<FormulaKey>::new());
}

#[test]
fn renders_a_display_formula_to_svg() {
    let rendered = render_formula(&FormulaKey::new("A = \\pi r^2", MathMode::Display))
        .expect("circle area formula should render");

    assert!(rendered.svg.starts_with("<svg"));
    assert!(rendered.width > gpui_kit::px(0.));
    assert!(rendered.height > gpui_kit::px(0.));
}

#[test]
fn display_delimiters_in_code_stay_literal_during_streaming() {
    let example = "Use `$$x$$` then ``a ` $$b$$``";
    let source = format!("{example} then $$y$$\n~~~rust\n$$z$$\n~~~");
    assert_eq!(normalize_delimiters(example), example);
    assert_eq!(
        normalize_delimiters(&source),
        format!("{example} then \n```magenta-math\ny\n```\n\n~~~rust\n$$z$$\n~~~")
    );
    assert_eq!(formulas(&source), [FormulaKey::new("y", MathMode::Display)]);
}

#[test]
fn long_unicode_lines_keep_inline_code_separate_from_display_math() {
    for length in [32_768, 65_536] {
        let prefix = "λ".repeat(length / 2);
        let source = format!("{prefix} ```$$code$$``` then $$a\n+ b$$");
        let expected = FormulaKey::new("a\n+ b", MathMode::Display);
        assert_eq!(formulas(&source), [expected]);
        assert!(normalize_delimiters(&source).starts_with(&prefix));
    }
}

#[test]
fn short_fences_cannot_end_literal_math_examples() {
    for marker in ["~", "`"] {
        let outer = marker.repeat(4);
        let inner = marker.repeat(3);
        let code = format!("{outer}md\n{inner}\n$$x$$\n\\[x\\]\n{outer}");
        assert_eq!(normalize_delimiters(&code), code);
        assert_eq!(formulas(&code), Vec::new());
        assert_eq!(
            formulas(&format!("{code}\n$$y$$")),
            [FormulaKey::new("y", MathMode::Display)]
        );
    }
}

#[test]
fn live_formula_replacement_preserves_full_history_and_ignores_late_results() {
    let cache = super::MathCache::default();
    let history = (1..super::MAX_CACHE_ENTRIES)
        .map(|i| FormulaKey::new(i.to_string(), MathMode::Inline))
        .collect::<Vec<_>>();
    let rendered = render_formula(&history[0]).unwrap();
    for key in &history {
        assert!(cache.begin(key.clone(), || panic!("room before overflow")));
        cache.complete(key, Ok(rendered.clone()));
    }
    let first = FormulaKey::new("a", MathMode::Inline);
    let next = FormulaKey::new("b", MathMode::Inline);
    assert!(cache.begin(first.clone(), || panic!("last free slot")));
    assert!(cache.begin(next.clone(), || history.iter().collect()));
    assert!(!cache.complete(&first, Ok(rendered.clone())));
    assert!(cache.complete(&next, Ok(rendered)));
    assert!(cache.rendered(&first).is_none());
    assert!(cache.rendered(&next).is_some());
    assert!(history.iter().all(|key| cache.rendered(key).is_some()));
    assert_eq!(cache.formulas.lock().len(), super::MAX_CACHE_ENTRIES);
}

#[test]
fn list_indentation_does_not_turn_code_into_display_math() {
    let source = "10. Example\n\n    ~~~tex\n    $$x$$\n    \\[z\\]\n    ~~~\n\n$$y$$";
    assert_eq!(formulas(source), [FormulaKey::new("y", MathMode::Display)]);
    assert!(normalize_delimiters(source).starts_with(source.strip_suffix("$$y$$").unwrap()));
}

#[test]
fn long_escaped_prefixes_do_not_open_math() {
    for length in [32_768, 65_536] {
        let source = format!("{}(x\\)", "\\".repeat(length));
        assert_eq!(normalize_delimiters(&source), source);
        assert_eq!(formulas(&source), Vec::new());
    }
}

#[test]
fn indented_code_is_literal_without_fences() {
    for prefix in ["    ", "\t", "  \t"] {
        let code = format!("{prefix}$$x$$\n{prefix}\\[z\\]");
        let source = format!("{code}\n\n$$y$$");
        assert_eq!(formulas(&source), [FormulaKey::new("y", MathMode::Display)]);
        assert!(normalize_delimiters(&source).starts_with(&code));
    }
}

#[test]
fn list_continuations_count_indentation_from_the_text_column() {
    for marker in ["10.", "10)", "1.", "-", "*", "+"] {
        let padding = " ".repeat(marker.len() + 1);
        let code = format!("{marker} Example\n\n    ~~~tex\n{padding}$$x$$\n{padding}~~~");
        let source = format!("{code}\n\n    Now $z$.\n\n$$y$$");
        assert!(normalize_delimiters(&source).starts_with(&code));
        assert_eq!(
            formulas(&source),
            [
                FormulaKey::new("z", MathMode::Inline),
                FormulaKey::new("y", MathMode::Display)
            ]
        );
    }
    let nested = "1. Outer\n   - Inner\n\n         $$code$$\n\n   Value $x$.";
    assert_eq!(formulas(nested), [FormulaKey::new("x", MathMode::Inline)]);
    assert_eq!(normalize_delimiters(nested), nested);
}

#[test]
fn thematic_breaks_do_not_indent_subsequent_examples() {
    for divider in ["* * *", "- - -", "  -  -  -  -", "_ _ _", "---"] {
        let code = format!("{divider}\n\n    $$x$$");
        let source = format!("{code}\n\n$$y$$");
        assert_eq!(formulas(&source), [FormulaKey::new("y", MathMode::Display)]);
        assert!(normalize_delimiters(&source).starts_with(&code));
    }
}

#[test]
fn a_rule_can_follow_a_list_prefix_on_the_same_line() {
    for marker in ["1. ", "- ", "* ", "10. ", "1. - "] {
        for rule in ["* * *", "- - -"] {
            let padding = " ".repeat(marker.len() + 4);
            let code = format!("{marker}{rule}\n\n{padding}$$x$$");
            let source = format!("{code}\n\n$$y$$");
            assert_eq!(formulas(&source), [FormulaKey::new("y", MathMode::Display)]);
            assert!(normalize_delimiters(&source).starts_with(&code));
        }
    }
}
