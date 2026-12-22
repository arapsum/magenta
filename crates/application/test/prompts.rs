use super::{PromptExpansionError, PromptPattern, search_prompts, validate_prompt};
use magenta_core::PromptTemplate;

fn template(name: &str, body: &str) -> PromptTemplate {
    PromptTemplate {
        name: name.to_owned(),
        body: body.to_owned(),
    }
}

#[test]
fn parses_unique_variables_in_first_appearance_order() {
    let prompt =
        PromptPattern::parse("\t{{ task_1 }} {{ task_1}}\n{{Project 名-2}} {{ Task_1 }}  ");
    assert_eq!(prompt.variables(), ["task_1", "Project 名-2", "Task_1"]);

    let values = ["  {{Project 名-2}} ", "βeta", "case matters"].map(str::to_owned);
    assert_eq!(
        prompt.expand(&values).as_deref(),
        Some("\t  {{Project 名-2}}    {{Project 名-2}} \nβeta case matters  ")
    );
}

#[test]
fn leaves_unfilled_placeholders_visible_in_preview() {
    let prompt = PromptPattern::parse("{{first}} to {{ second }} and {{third}}.");
    let values = ["1", " \n\t"].map(str::to_owned);
    assert_eq!(prompt.preview(&values), "1 to {{ second }} and {{third}}.");
    assert_eq!(
        prompt.try_expand(&values),
        Err(PromptExpansionError::MissingValues)
    );
    assert_eq!(prompt.expand(&values), None);
}

#[test]
fn preserves_code_malformed_braces_and_escapes() {
    let body = r#"{"keep": "{name}"} {{unclosed {{real}} \{{literal}}
{{}} {{}}} {{{tt}}} {{a+b}} \{{b/c}} {{a.b}} {{ a
b }} {"value": {{value}} }"#;
    let prompt = PromptPattern::parse(body);
    assert_eq!(prompt.variables(), ["real", "value"]);
    let values = ["filled", "24"].map(str::to_owned);
    assert_eq!(
        prompt.expand(&values).as_deref(),
        Some(
            r#"{"keep": "{name}"} {{unclosed filled {{literal}}
{{}} {{}}} {{{tt}}} {{a+b}} \{{b/c}} {{a.b}} {{ a
b }} {"value": 24 }"#,
        )
    );
}

#[test]
fn plain_prompts_keep_their_whitespace_and_blank_prompts_fail() {
    let plain = "\nWrite a summary.\n  ";
    assert_eq!(
        PromptPattern::parse(plain).expand(&[]).as_deref(),
        Some(plain)
    );
    assert_eq!(
        PromptPattern::parse(" \t\n").try_expand(&[]),
        Err(PromptExpansionError::Empty)
    );
}

#[test]
fn limits_distinct_variables_with_repeats_counted_once() {
    use std::fmt::Write as _;

    let mut body = String::new();
    for index in 0..PromptPattern::MAX_VARIABLES {
        write!(body, "{{{{item{index}}}}} ").unwrap();
    }
    body.push_str("{{item0}}");
    let allowed = PromptPattern::parse(&body);
    assert_eq!(allowed.variables().len(), PromptPattern::MAX_VARIABLES);
    assert!(validate_prompt(&[], None, "Allowed", &body).is_ok());
    assert!(
        allowed
            .expand(&vec!["value".to_owned(); PromptPattern::MAX_VARIABLES])
            .is_some()
    );

    body.push_str(" {{overflow}}");
    let overflow = PromptPattern::parse(&body);
    assert_eq!(overflow.variables().len(), PromptPattern::MAX_VARIABLES);
    assert!(overflow.preview(&[]).ends_with("{{overflow}}"));
    assert_eq!(
        overflow.try_expand(&[]),
        Err(PromptExpansionError::TooManyVariables)
    );
    assert!(validate_prompt(&[], None, "Overflow", &body).is_err());
}

#[test]
fn caps_repeated_expansion_and_truncates_the_preview_at_a_character_boundary() {
    let single = PromptPattern::parse("{{value}}");
    let value = "🌐".repeat(PromptPattern::MAX_OUTPUT_BYTES / '🌐'.len_utf8());
    assert_eq!(
        single.expand(std::slice::from_ref(&value)).as_ref(),
        Some(&value)
    );

    let repeated = PromptPattern::parse("{{value}} {{value}}");
    let values = [value];
    assert_eq!(
        repeated.try_expand(&values),
        Err(PromptExpansionError::TooLarge)
    );
    let preview = repeated.preview(&values);
    assert!(preview.ends_with('…'));
    assert!(preview.len() <= PromptPattern::MAX_OUTPUT_BYTES);
    assert!(preview.trim_end_matches('…').chars().all(|ch| ch == '🌐'));

    let shorter = ["🌐".repeat(PromptPattern::MAX_OUTPUT_BYTES / 8)];
    let preview = repeated.preview(&shorter);
    assert!(preview.ends_with('…'));
    assert!(preview.len() <= PromptPattern::MAX_OUTPUT_BYTES);
}

#[test]
fn searches_mixed_fields_case_insensitively_and_ranks_name_matches() {
    let templates = [
        template("zulu", "RÉSUMÉ follow-up"),
        template("Follow-up RéSumé", "Remind contacts"),
        template("Alpha", "Résumé FOLLOW-UP"),
        template("RéSumé notes", "Follow-up"),
        template("Different", "resume without accents"),
    ];
    assert_eq!(
        search_prompts(&templates, "  RÉSUMÉ\tfollow-UP  "),
        [1, 3, 2, 0]
    );
    assert_eq!(search_prompts(&templates, "  "), [2, 4, 1, 3, 0]);
    assert_eq!(search_prompts(&templates, "résumé unknown"), [0usize; 0]);
}

#[test]
fn normalizes_only_the_name_and_validates_edits_and_duplicates() {
    let templates = [template("Équipe", "Prior content")];
    let body = "\nSummarize {{work}}.  ";
    assert_eq!(
        validate_prompt(&templates, Some(0), " éQUIPE ", body),
        Ok(template("éQUIPE", body))
    );
    assert!(validate_prompt(&templates, None, "ÉQUIPE", body).is_err());
    assert!(validate_prompt(&templates, Some(1), "ÉQUIPE", body).is_err());
    assert!(validate_prompt(&templates, None, "Line one\nLine two", body).is_err());
    assert!(validate_prompt(&templates, None, "   ", body).is_err());
    assert!(validate_prompt(&templates, None, "Body required", "\n  ").is_err());
    let long_name = "界".repeat(PromptTemplate::MAX_NAME_CHARS);
    assert!(validate_prompt(&[], None, &long_name, body).is_ok());
    assert!(validate_prompt(&[], None, &(long_name + "界"), body).is_err());
}
