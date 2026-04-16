use minijinja::{AutoEscape, Environment};
use pretty_assertions::assert_eq;
use std::fs;
use std::path::Path;
use xml_template::{Options, TagMergingConfig, XmlTemplateEngine};

fn run_fixture(name: &str) {
    let fixture_dir = Path::new("tests/fixtures").join(name);

    let template =
        fs::read_to_string(fixture_dir.join("template.xml")).expect("template.xml not found");
    let data: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(fixture_dir.join("data.json")).expect("data.json not found"),
    )
    .expect("invalid JSON");
    let expected =
        fs::read_to_string(fixture_dir.join("expected.xml")).expect("expected.xml not found");

    // Enable HTML auto-escaping to properly escape XML special characters
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    let engine = XmlTemplateEngine::new(&env);
    let result = engine.render(&template, &data).expect("render failed");

    assert_eq!(normalize_xml(&result), normalize_xml(&expected));
}

fn normalize_xml(xml: &str) -> String {
    // Normalize whitespace for comparison
    xml.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

// =============================================================================
// Basic templating tests
// =============================================================================

#[test]
fn test_simple_variable() {
    run_fixture("basic/simple_variable");
}
#[test]
fn test_nested_property() {
    run_fixture("basic/nested_property");
}
#[test]
fn test_array_access() {
    run_fixture("basic/array_access");
}
#[test]
fn test_expressions() {
    run_fixture("basic/expressions");
}

// =============================================================================
// Loop tests
// =============================================================================

#[test]
fn test_loop_basic() {
    run_fixture("loops/loop_basic");
}
#[test]
fn test_loop_empty() {
    run_fixture("loops/loop_empty");
}
#[test]
fn test_loop_nested() {
    run_fixture("loops/loop_nested");
}
#[test]
fn test_loop_variables() {
    run_fixture("loops/loop_variables");
}
#[test]
fn test_loop_index0() {
    run_fixture("loops/loop_index0");
}
#[test]
fn test_single_item_loop() {
    run_fixture("loops/single_item_loop");
}
#[test]
fn test_sequential_loops() {
    run_fixture("loops/sequential_loops");
}
#[test]
fn test_range_loop() {
    run_fixture("loops/range_loop");
}

// =============================================================================
// Conditional tests
// =============================================================================

#[test]
fn test_conditional_if() {
    run_fixture("conditionals/conditional_if");
}
#[test]
fn test_conditional_if_else() {
    run_fixture("conditionals/conditional_if_else");
}
#[test]
fn test_conditional_elif() {
    run_fixture("conditionals/conditional_elif");
}
#[test]
fn test_nested_conditionals() {
    run_fixture("conditionals/nested_conditionals");
}
#[test]
fn test_mixed_loop_conditional() {
    run_fixture("conditionals/mixed_loop_conditional");
}

// =============================================================================
// Element removal tests
// =============================================================================

#[test]
fn test_removal_single_level() {
    run_fixture("removal/removal_single_level");
}
#[test]
fn test_removal_multi_level() {
    run_fixture("removal/removal_multi_level");
}
#[test]
fn test_removal_preserves_siblings() {
    run_fixture("removal/removal_preserves_siblings");
}
#[test]
fn test_no_removal_mixed_content() {
    run_fixture("removal/no_removal_mixed_content");
}
#[test]
fn test_root_not_removed() {
    run_fixture("removal/root_not_removed");
}
#[test]
fn test_deeply_nested_removal() {
    run_fixture("removal/deeply_nested_removal");
}
#[test]
fn test_sibling_control_elements() {
    run_fixture("removal/sibling_control_elements");
}

// =============================================================================
// XML feature tests
// =============================================================================

#[test]
fn test_xml_declaration() {
    run_fixture("xml_features/xml_declaration");
}
#[test]
fn test_cdata_section() {
    run_fixture("xml_features/cdata_section");
}
#[test]
fn test_xml_comments() {
    run_fixture("xml_features/xml_comments");
}
#[test]
fn test_namespaced_elements() {
    run_fixture("xml_features/namespaced_elements");
}
#[test]
fn test_self_closing_template() {
    run_fixture("xml_features/self_closing_template");
}

// =============================================================================
// Entity handling tests
// =============================================================================

#[test]
fn test_special_characters() {
    run_fixture("entities/special_characters");
}
#[test]
fn test_decimal_entities() {
    run_fixture("entities/decimal_entities");
}
#[test]
fn test_unknown_entity() {
    run_fixture("entities/unknown_entity");
}

// =============================================================================
// Whitespace handling tests
// =============================================================================

#[test]
fn test_whitespace_in_control() {
    run_fixture("whitespace/whitespace_in_control");
}
#[test]
fn test_whitespace_variations() {
    run_fixture("whitespace/whitespace_variations");
}
#[test]
fn test_whitespace_control_tags() {
    run_fixture("whitespace/whitespace_control_tags");
}

// =============================================================================
// Filter tests
// =============================================================================

#[test]
fn test_filters_basic() {
    run_fixture("filters/filters_basic");
}
#[test]
fn test_filter_with_quotes() {
    run_fixture("filters/filter_with_quotes");
}
#[test]
fn test_pipe_chaining() {
    run_fixture("filters/pipe_chaining");
}

// =============================================================================
// Data type tests
// =============================================================================

#[test]
fn test_unicode_content() {
    run_fixture("data_types/unicode_content");
}
#[test]
fn test_empty_string_value() {
    run_fixture("data_types/empty_string_value");
}
#[test]
fn test_boolean_number_render() {
    run_fixture("data_types/boolean_number_render");
}
#[test]
fn test_deep_nested_access() {
    run_fixture("data_types/deep_nested_access");
}
#[test]
fn test_empty_result() {
    run_fixture("data_types/empty_result");
}

// =============================================================================
// Jinja feature tests
// =============================================================================

#[test]
fn test_jinja_comments() {
    run_fixture("jinja/jinja_comments");
}
#[test]
fn test_jinja_tests() {
    run_fixture("jinja/jinja_tests");
}
#[test]
fn test_string_concat() {
    run_fixture("jinja/string_concat");
}
#[test]
fn test_adjacent_expressions() {
    run_fixture("jinja/adjacent_expressions");
}

// =============================================================================
// Tag merging tests
// =============================================================================

fn run_tag_merging_fixture(name: &str) {
    let fixture_dir = Path::new("tests/fixtures/tag_merging").join(name);

    let template =
        fs::read_to_string(fixture_dir.join("template.xml")).expect("template.xml not found");
    let data: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(fixture_dir.join("data.json")).expect("data.json not found"),
    )
    .expect("invalid JSON");
    let expected =
        fs::read_to_string(fixture_dir.join("expected.xml")).expect("expected.xml not found");

    // Enable HTML auto-escaping and tag merging
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);

    let options = Options {
        tag_merging: Some(TagMergingConfig::new("t", "r")),
        ..Default::default()
    };
    let engine = XmlTemplateEngine::with_options(&env, options);
    let result = engine.render(&template, &data).expect("render failed");

    assert_eq!(normalize_xml(&result), normalize_xml(&expected));
}

fn run_word_tag_merging_fixture(name: &str) {
    let fixture_dir = Path::new("tests/fixtures/tag_merging").join(name);

    let template =
        fs::read_to_string(fixture_dir.join("template.xml")).expect("template.xml not found");
    let data: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(fixture_dir.join("data.json")).expect("data.json not found"),
    )
    .expect("invalid JSON");
    let expected =
        fs::read_to_string(fixture_dir.join("expected.xml")).expect("expected.xml not found");

    // Enable HTML auto-escaping and Word-specific tag merging
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);

    let options = Options {
        tag_merging: Some(TagMergingConfig::word()),
        ..Default::default()
    };
    let engine = XmlTemplateEngine::with_options(&env, options);
    let result = engine.render(&template, &data).expect("render failed");

    assert_eq!(normalize_xml(&result), normalize_xml(&expected));
}

#[test]
fn test_tag_merging_basic() {
    run_tag_merging_fixture("basic_merge");
}

#[test]
fn test_tag_merging_word_namespace() {
    run_word_tag_merging_fixture("word_namespace");
}

#[test]
fn test_tag_merging_nested_braces() {
    run_tag_merging_fixture("nested_braces");
}

#[test]
fn test_tag_merging_control_tags() {
    run_tag_merging_fixture("control_tags");
}

#[test]
fn test_tag_merging_no_merge_needed() {
    run_tag_merging_fixture("no_merge_needed");
}

#[test]
fn test_tag_merging_multiple_expressions() {
    run_tag_merging_fixture("multiple_expressions");
}
