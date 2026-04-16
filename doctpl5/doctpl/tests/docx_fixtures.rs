use doctpl::{validate_docx, DocTemplateEngine};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

#[allow(dead_code)]
mod docx_fixture_data {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testing/docx_fixtures.rs"
    ));
}

use docx_fixture_data::correctness_fixtures;

#[test]
fn renders_generated_docx_fixtures() {
    let engine = DocTemplateEngine::new();

    for fixture in correctness_fixtures().expect("failed to build correctness fixtures") {
        let fixture_name = fixture.name;
        let assertions = fixture
            .assertions
            .expect("correctness fixture is missing assertions");

        let rendered = engine
            .render_docx(&fixture.template, &fixture.data)
            .unwrap_or_else(|err| panic!("{fixture_name}: render failed: {err}"));

        validate_docx(&rendered)
            .unwrap_or_else(|err| panic!("{fixture_name}: rendered DOCX is invalid: {err}"));

        let archive = extract_archive_parts(&rendered);

        for required_part in &assertions.required_parts {
            assert!(
                archive.contains_key(required_part),
                "{fixture_name}: missing required part {required_part}"
            );
        }

        for (part_name, part_assertions) in &assertions.parts {
            let content = archive
                .get(part_name)
                .unwrap_or_else(|| panic!("{fixture_name}: missing expected part {part_name}"));

            for needle in &part_assertions.contains {
                assert!(
                    content.contains(needle),
                    "{fixture_name}: {part_name} does not contain expected text {needle:?}"
                );
            }

            for needle in &part_assertions.not_contains {
                assert!(
                    !content.contains(needle),
                    "{fixture_name}: {part_name} unexpectedly contains text {needle:?}"
                );
            }
        }
    }
}

fn extract_archive_parts(docx: &[u8]) -> BTreeMap<String, String> {
    let mut parts = BTreeMap::new();
    let cursor = Cursor::new(docx);
    let mut archive = ZipArchive::new(cursor).unwrap();

    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_string();

        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut content = String::new();
            file.read_to_string(&mut content).unwrap();
            parts.insert(name, content);
        }
    }

    parts
}
