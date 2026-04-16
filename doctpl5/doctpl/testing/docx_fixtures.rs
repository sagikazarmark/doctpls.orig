use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG_REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const MIB: usize = 1024 * 1024;

type DynError = Box<dyn std::error::Error>;

#[derive(Clone, Debug)]
pub struct GeneratedFixture {
    pub name: &'static str,
    pub template: Vec<u8>,
    pub data: Value,
    pub assertions: Option<FixtureAssertions>,
}

#[derive(Clone, Debug)]
pub struct FixtureAssertions {
    pub required_parts: Vec<String>,
    pub parts: BTreeMap<String, PartAssertions>,
}

#[derive(Clone, Debug)]
pub struct PartAssertions {
    pub contains: Vec<String>,
    pub not_contains: Vec<String>,
}

#[derive(Clone, Debug)]
struct FixtureSpec {
    name: &'static str,
    body_xml: String,
    data: Value,
    assertions: Option<FixtureAssertions>,
    header_xml: Option<String>,
    footer_xml: Option<String>,
    extra_parts: Vec<BinaryPart>,
}

#[derive(Clone, Debug)]
struct BinaryPart {
    path: String,
    bytes: Vec<u8>,
    compression: CompressionMethod,
}

pub fn correctness_fixtures() -> Result<Vec<GeneratedFixture>, DynError> {
    correctness_fixture_specs()
        .into_iter()
        .map(build_fixture)
        .collect()
}

pub fn benchmark_fixtures() -> Result<Vec<GeneratedFixture>, DynError> {
    benchmark_fixture_specs()
        .into_iter()
        .map(build_fixture)
        .collect()
}

pub fn write_fixtures_to(root: &Path) -> Result<(), DynError> {
    fs::create_dir_all(root)?;

    for spec in correctness_fixture_specs()
        .into_iter()
        .chain(benchmark_fixture_specs().into_iter())
    {
        let fixture_dir = root.join(spec.name);
        fs::create_dir_all(&fixture_dir)?;

        fs::write(
            fixture_dir.join("data.json"),
            serde_json::to_string_pretty(&spec.data)? + "\n",
        )?;

        if let Some(assertions) = &spec.assertions {
            fs::write(
                fixture_dir.join("assertions.json"),
                serde_json::to_string_pretty(&assertions_to_json(assertions))? + "\n",
            )?;
        }

        let template = build_docx(&spec)?;
        fs::write(fixture_dir.join("template.docx"), template)?;
    }

    Ok(())
}

fn build_fixture(spec: FixtureSpec) -> Result<GeneratedFixture, DynError> {
    let template = build_docx(&spec)?;
    Ok(GeneratedFixture {
        name: spec.name,
        template,
        data: spec.data,
        assertions: spec.assertions,
    })
}

fn assertions_to_json(assertions: &FixtureAssertions) -> Value {
    let mut parts = serde_json::Map::new();
    for (name, part) in &assertions.parts {
        parts.insert(
            name.clone(),
            json!({
                "contains": part.contains,
                "not_contains": part.not_contains,
            }),
        );
    }

    json!({
        "required_parts": assertions.required_parts,
        "parts": parts,
    })
}

fn correctness_fixture_specs() -> Vec<FixtureSpec> {
    vec![
        invoice_header_footer_fixture(),
        table_loop_fixture(),
        fragmented_runs_fixture(),
    ]
}

fn benchmark_fixture_specs() -> Vec<FixtureSpec> {
    vec![
        benchmark_fixture("benchmark_template_baseline", 24, 180, None),
        benchmark_fixture("benchmark_archive_10mb", 24, 180, Some(10 * MIB)),
        benchmark_fixture("benchmark_archive_100mb", 24, 180, Some(100 * MIB)),
    ]
}

fn build_docx(spec: &FixtureSpec) -> Result<Vec<u8>, DynError> {
    let mut output = Vec::new();
    {
        let cursor = Cursor::new(&mut output);
        let mut zip = ZipWriter::new(cursor);
        let default_options = SimpleFileOptions::default();

        let xml_entries = vec![
            (
                "[Content_Types].xml",
                content_types_xml(spec.header_xml.is_some(), spec.footer_xml.is_some()),
            ),
            ("_rels/.rels", package_rels_xml()),
            ("docProps/core.xml", core_properties_xml()),
            ("docProps/app.xml", app_properties_xml()),
            (
                "word/document.xml",
                document_xml(
                    &spec.body_xml,
                    spec.header_xml.is_some(),
                    spec.footer_xml.is_some(),
                ),
            ),
            (
                "word/_rels/document.xml.rels",
                document_rels_xml(spec.header_xml.is_some(), spec.footer_xml.is_some()),
            ),
            ("word/styles.xml", styles_xml()),
            ("word/settings.xml", settings_xml()),
        ];

        for (name, content) in xml_entries {
            zip.start_file(name, default_options)?;
            zip.write_all(content.as_bytes())?;
        }

        if let Some(header_xml) = &spec.header_xml {
            zip.start_file("word/header1.xml", default_options)?;
            zip.write_all((xml_declaration() + header_xml.trim() + "\n").as_bytes())?;
        }

        if let Some(footer_xml) = &spec.footer_xml {
            zip.start_file("word/footer1.xml", default_options)?;
            zip.write_all((xml_declaration() + footer_xml.trim() + "\n").as_bytes())?;
        }

        for part in &spec.extra_parts {
            let options = SimpleFileOptions::default().compression_method(part.compression);
            zip.start_file(&part.path, options)?;
            zip.write_all(&part.bytes)?;
        }

        zip.finish()?;
    }

    Ok(output)
}

fn invoice_header_footer_fixture() -> FixtureSpec {
    FixtureSpec {
        name: "invoice_header_footer",
        body_xml: [
            "<w:p><w:r><w:t>Invoice {{ invoice.number }}</w:t></w:r></w:p>",
            "<w:p><w:r><w:t>Bill to {{ customer.name }}</w:t></w:r></w:p>",
            "<w:p><w:r><w:t>Total due: {{ invoice.total }}</w:t></w:r></w:p>",
        ]
        .join("\n"),
        data: json!({
            "invoice": {"number": "INV-2026-001", "total": "$1,250.00"},
            "customer": {"name": "Ada Lovelace"},
            "company": {"name": "Analytical Engines Ltd"},
            "footer": {"note": "Internal use only"}
        }),
        assertions: Some(FixtureAssertions {
            required_parts: vec![
                "word/document.xml".to_string(),
                "word/header1.xml".to_string(),
                "word/footer1.xml".to_string(),
                "word/_rels/document.xml.rels".to_string(),
            ],
            parts: BTreeMap::from([
                (
                    "word/document.xml".to_string(),
                    PartAssertions {
                        contains: vec![
                            "Invoice INV-2026-001".to_string(),
                            "Bill to Ada Lovelace".to_string(),
                            "Total due: $1,250.00".to_string(),
                        ],
                        not_contains: vec!["{{".to_string(), "{%".to_string()],
                    },
                ),
                (
                    "word/header1.xml".to_string(),
                    PartAssertions {
                        contains: vec!["Statement for Ada Lovelace".to_string()],
                        not_contains: vec!["{{".to_string(), "{%".to_string()],
                    },
                ),
                (
                    "word/footer1.xml".to_string(),
                    PartAssertions {
                        contains: vec!["Analytical Engines Ltd - Internal use only".to_string()],
                        not_contains: vec!["{{".to_string(), "{%".to_string()],
                    },
                ),
            ]),
        }),
        header_xml: Some(format!(
            "<w:hdr xmlns:w=\"{WORD_NS}\">\n  <w:p><w:r><w:t>Statement for {{{{ customer.name }}}}</w:t></w:r></w:p>\n</w:hdr>"
        )),
        footer_xml: Some(format!(
            "<w:ftr xmlns:w=\"{WORD_NS}\">\n  <w:p><w:r><w:t>{{{{ company.name }}}} - {{{{ footer.note }}}}</w:t></w:r></w:p>\n</w:ftr>"
        )),
        extra_parts: Vec::new(),
    }
}

fn table_loop_fixture() -> FixtureSpec {
    FixtureSpec {
        name: "table_loop",
        body_xml: [
            "<w:tbl>",
            "  <w:tr>",
            "    <w:tc><w:p><w:r><w:t>Description</w:t></w:r></w:p></w:tc>",
            "    <w:tc><w:p><w:r><w:t>Amount</w:t></w:r></w:p></w:tc>",
            "  </w:tr>",
            "  <w:tr>",
            "    <w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc>",
            "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>",
            "  </w:tr>",
            "  <w:tr>",
            "    <w:tc><w:p><w:r><w:t>{{ item.description }}</w:t></w:r></w:p></w:tc>",
            "    <w:tc><w:p><w:r><w:t>{{ item.amount }}</w:t></w:r></w:p></w:tc>",
            "  </w:tr>",
            "  <w:tr>",
            "    <w:tc><w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p></w:tc>",
            "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>",
            "  </w:tr>",
            "</w:tbl>",
        ]
        .join("\n"),
        data: json!({
            "items": [
                {"description": "Consulting", "amount": "$400.00"},
                {"description": "Implementation", "amount": "$600.00"},
                {"description": "Support", "amount": "$250.00"}
            ]
        }),
        assertions: Some(FixtureAssertions {
            required_parts: vec!["word/document.xml".to_string()],
            parts: BTreeMap::from([(
                "word/document.xml".to_string(),
                PartAssertions {
                    contains: vec![
                        "Consulting".to_string(),
                        "$400.00".to_string(),
                        "Implementation".to_string(),
                        "$600.00".to_string(),
                        "Support".to_string(),
                        "$250.00".to_string(),
                    ],
                    not_contains: vec![
                        "{% for item in items %}".to_string(),
                        "{% endfor %}".to_string(),
                        "{{".to_string(),
                    ],
                },
            )]),
        }),
        header_xml: None,
        footer_xml: None,
        extra_parts: Vec::new(),
    }
}

fn fragmented_runs_fixture() -> FixtureSpec {
    FixtureSpec {
        name: "fragmented_runs",
        body_xml: [
            "<w:p>",
            "  <w:r><w:t xml:space=\"preserve\">Dear </w:t></w:r>",
            "  <w:r><w:t>{{</w:t></w:r>",
            "  <w:r><w:rPr><w:b/></w:rPr><w:t> custo</w:t></w:r>",
            "  <w:r><w:t>mer.name }}</w:t></w:r>",
            "  <w:r><w:t>, welcome back.</w:t></w:r>",
            "</w:p>",
        ]
        .join("\n"),
        data: json!({"customer": {"name": "Grace Hopper"}}),
        assertions: Some(FixtureAssertions {
            required_parts: vec!["word/document.xml".to_string()],
            parts: BTreeMap::from([(
                "word/document.xml".to_string(),
                PartAssertions {
                    contains: vec![
                        "Dear ".to_string(),
                        "Grace Hopper".to_string(),
                        ", welcome back.".to_string(),
                    ],
                    not_contains: vec!["{{".to_string(), "{%".to_string()],
                },
            )]),
        }),
        header_xml: None,
        footer_xml: None,
        extra_parts: Vec::new(),
    }
}

fn benchmark_fixture(
    name: &'static str,
    static_paragraphs: usize,
    item_count: usize,
    payload_size: Option<usize>,
) -> FixtureSpec {
    let mut body = Vec::with_capacity(static_paragraphs + 26);
    for index in 0..static_paragraphs {
        body.push(format!(
            "<w:p><w:r><w:t>Section {}: {{{{ company.name }}}} / {{{{ report.title }}}} / {{{{ report.generated_at }}}}</w:t></w:r></w:p>",
            index + 1
        ));
    }

    body.extend([
        "<w:tbl>".to_string(),
        "  <w:tr>".to_string(),
        "    <w:tc><w:p><w:r><w:t>Item</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>Quantity</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>Category</w:t></w:r></w:p></w:tc>".to_string(),
        "  </w:tr>".to_string(),
        "  <w:tr>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "  </w:tr>".to_string(),
        "  <w:tr>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{{ item.name }}</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{{ item.quantity }}</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{{ item.price }}</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{{ item.category }}</w:t></w:r></w:p></w:tc>".to_string(),
        "  </w:tr>".to_string(),
        "  <w:tr>".to_string(),
        "    <w:tc><w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "    <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>".to_string(),
        "  </w:tr>".to_string(),
        "</w:tbl>".to_string(),
    ]);

    let items = (0..item_count)
        .map(|index| {
            json!({
                "name": format!("Line item {} - {}", index + 1, "x".repeat(32)),
                "quantity": (index % 7) + 1,
                "price": format!("${}.{:02}", (index + 1) * 3, index % 100),
                "category": format!("Category-{}-{}", index % 25, "y".repeat(16))
            })
        })
        .collect::<Vec<_>>();

    let extra_parts = payload_size
        .map(|size| {
            vec![BinaryPart {
                path: "word/media/benchmark-payload.bin".to_string(),
                bytes: deterministic_bytes(size),
                compression: CompressionMethod::Stored,
            }]
        })
        .unwrap_or_default();

    FixtureSpec {
        name,
        body_xml: body.join("\n"),
        data: json!({
            "company": {"name": "Northwind Research"},
            "report": {
                "title": format!("Render benchmark - {name}"),
                "generated_at": "2026-03-09T12:00:00Z"
            },
            "items": items
        }),
        assertions: None,
        header_xml: Some(format!(
            "<w:hdr xmlns:w=\"{WORD_NS}\">\n  <w:p><w:r><w:t>{{{{ report.title }}}}</w:t></w:r></w:p>\n</w:hdr>"
        )),
        footer_xml: Some(format!(
            "<w:ftr xmlns:w=\"{WORD_NS}\">\n  <w:p><w:r><w:t>{{{{ company.name }}}} / {{{{ report.generated_at }}}}</w:t></w:r></w:p>\n</w:ftr>"
        )),
        extra_parts,
    }
}

fn deterministic_bytes(size: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(size);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..size {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        bytes.push((state >> 56) as u8);
    }
    bytes
}

fn content_types_xml(has_header: bool, has_footer: bool) -> String {
    let mut overrides = vec![
        "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>".to_string(),
        "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>".to_string(),
        "<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>".to_string(),
        "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>".to_string(),
        "<Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>".to_string(),
    ];

    if has_header {
        overrides.push(
            "<Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>".to_string(),
        );
    }
    if has_footer {
        overrides.push(
            "<Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>".to_string(),
        );
    }

    format!(
        "{}<Types xmlns=\"{CONTENT_TYPES_NS}\">\n  <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n  <Default Extension=\"xml\" ContentType=\"application/xml\"/>\n  {}\n</Types>\n",
        xml_declaration(),
        overrides.join("\n  ")
    )
}

fn package_rels_xml() -> String {
    format!(
        "{}<Relationships xmlns=\"{PKG_REL_NS}\">\n  <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\n  <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\n  <Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/>\n</Relationships>\n",
        xml_declaration()
    )
}

fn document_rels_xml(has_header: bool, has_footer: bool) -> String {
    let mut relationships = vec![
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>".to_string(),
        "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\"/>".to_string(),
    ];

    let mut next_id = 3;
    if has_header {
        relationships.push(format!(
            "<Relationship Id=\"rId{next_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\"/>"
        ));
        next_id += 1;
    }
    if has_footer {
        relationships.push(format!(
            "<Relationship Id=\"rId{next_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>"
        ));
    }

    format!(
        "{}<Relationships xmlns=\"{PKG_REL_NS}\">\n  {}\n</Relationships>\n",
        xml_declaration(),
        relationships.join("\n  ")
    )
}

fn document_xml(body_xml: &str, has_header: bool, has_footer: bool) -> String {
    let mut references = Vec::new();
    let mut rel_id = 3;

    if has_header {
        references.push(format!(
            "<w:headerReference w:type=\"default\" r:id=\"rId{rel_id}\"/>"
        ));
        rel_id += 1;
    }
    if has_footer {
        references.push(format!(
            "<w:footerReference w:type=\"default\" r:id=\"rId{rel_id}\"/>"
        ));
    }

    references.push("<w:pgSz w:w=\"12240\" w:h=\"15840\"/>".to_string());
    references.push("<w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>".to_string());

    format!(
        "{}<w:document xmlns:w=\"{WORD_NS}\" xmlns:r=\"{REL_NS}\">\n  <w:body>\n    {}\n    <w:sectPr>\n      {}\n    </w:sectPr>\n  </w:body>\n</w:document>\n",
        xml_declaration(),
        body_xml.replace('\n', "\n    "),
        references.join("\n      ")
    )
}

fn styles_xml() -> String {
    format!(
        "{}<w:styles xmlns:w=\"{WORD_NS}\">\n  <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\n    <w:name w:val=\"Normal\"/>\n    <w:qFormat/>\n  </w:style>\n</w:styles>\n",
        xml_declaration()
    )
}

fn settings_xml() -> String {
    format!(
        "{}<w:settings xmlns:w=\"{WORD_NS}\">\n  <w:zoom w:percent=\"100\"/>\n</w:settings>\n",
        xml_declaration()
    )
}

fn core_properties_xml() -> String {
    [
        xml_declaration(),
        "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"".to_string(),
        "  xmlns:dc=\"http://purl.org/dc/elements/1.1/\"".to_string(),
        "  xmlns:dcterms=\"http://purl.org/dc/terms/\"".to_string(),
        "  xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\"".to_string(),
        "  xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">".to_string(),
        "  <dc:title>doctpl fixture</dc:title>".to_string(),
        "  <dc:creator>OpenCode</dc:creator>".to_string(),
        "</cp:coreProperties>\n".to_string(),
    ]
    .join("\n")
}

fn app_properties_xml() -> String {
    [
        xml_declaration(),
        "<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"".to_string(),
        "  xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">".to_string(),
        "  <Application>OpenCode Fixture Generator</Application>".to_string(),
        "</Properties>\n".to_string(),
    ]
    .join("\n")
}

fn xml_declaration() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n".to_string()
}
