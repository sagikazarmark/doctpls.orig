//! Creates a simple DOCX template that looks natural when opened in Word
//!
//! Run with: cargo run --example create_word_template
//!
//! After running, open examples/word_template.docx in Word:
//! - You'll see the template syntax as regular text
//! - You can edit it, add formatting, etc.
//! - Save and render with the template engine

use std::io::Write;
use zip::write::FileOptions;
use zip::ZipWriter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_path = "examples/word_template.docx";

    let file = std::fs::File::create(output_path)?;
    let mut zip = ZipWriter::new(file);
    let options = FileOptions::<()>::default();

    // [Content_Types].xml
    zip.start_file("[Content_Types].xml", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#)?;

    // _rels/.rels
    zip.add_directory("_rels/", options.clone())?;
    zip.start_file("_rels/.rels", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#)?;

    // word/_rels/document.xml.rels
    zip.add_directory("word/", options.clone())?;
    zip.add_directory("word/_rels/", options.clone())?;
    zip.start_file("word/_rels/document.xml.rels", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#)?;

    // word/styles.xml - Basic styles so Word doesn't complain
    zip.start_file("word/styles.xml", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:styleId="Normal" w:default="1">
    <w:name w:val="Normal"/>
    <w:rPr><w:sz w:val="24"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="Heading 1"/>
    <w:rPr><w:b/><w:sz w:val="32"/></w:rPr>
  </w:style>
</w:styles>"#)?;

    // word/document.xml - Simple template with clear instructions
    zip.start_file("word/document.xml", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Welcome Letter</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>Dear {{ recipient_name }},</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>Welcome to {{ company_name }}! We are thrilled to have you join us.</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>Your start date is {{ start_date }} and you will be reporting to {{ manager_name }}.</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>

    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Your Team Members:</w:t></w:r>
    </w:p>

    {% for member in team_members %}
    <w:p>
      <w:r><w:t>{{ loop.index }}. {{ member.name }} - {{ member.role }}</w:t></w:r>
    </w:p>
    {% endfor %}

    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>

    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>First Week Tasks:</w:t></w:r>
    </w:p>

    {% for task in tasks %}
    <w:p>
      <w:r>
        <w:t>{% if loop.first %}(Start here) {% endif %}{{ task }}{% if loop.last %} (Final task){% endif %}</w:t>
      </w:r>
    </w:p>
    {% endfor %}

    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>Best regards,</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>{{ sender_name }}</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>{{ sender_title }}</w:t></w:r>
    </w:p>

    <w:sectPr/>
  </w:body>
</w:document>"#)?;

    zip.finish()?;

    println!("Created Word-editable template: {}", output_path);
    println!();
    println!("Instructions:");
    println!("1. Open {} in Microsoft Word", output_path);
    println!("2. You'll see template syntax like {{{{ recipient_name }}}}");
    println!("3. Edit the document - add formatting, change text, etc.");
    println!("4. Save the file");
    println!("5. Render with: cargo run -- {} examples/word_data.json -o output.docx", output_path);

    Ok(())
}
