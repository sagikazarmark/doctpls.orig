//! Example: Create a DOCX template file
//!
//! Run with: cargo run --example create_docx_template

use std::io::{Cursor, Write};
use zip::write::FileOptions;
use zip::ZipWriter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_path = "examples/invoice_template.docx";

    // Create DOCX (which is a ZIP archive)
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
</Relationships>"#)?;

    // word/document.xml - The actual template content
    zip.start_file("word/document.xml", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Title"/></w:pPr>
      <w:r><w:t>INVOICE</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Invoice #: {{ invoice.number }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Date: {{ invoice.date }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Due: {{ invoice.due_date }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>From:</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ company.name }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ company.address }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ company.city }}, {{ company.country }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Bill To:</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.name }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.email }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.address }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Items:</w:t></w:r>
    </w:p>
    {% for item in items %}
    <w:p>
      <w:r><w:t>{{ loop.index }}. {{ item.description }} - Qty: {{ item.quantity }} x ${{ item.unit_price }} = ${{ item.quantity * item.unit_price }}</w:t></w:r>
    </w:p>
    {% endfor %}
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Subtotal: ${{ subtotal }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Tax: ${{ tax }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:rPr><w:b/></w:rPr></w:pPr>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Total: ${{ total }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    {% if paid %}
    <w:p>
      <w:r><w:t>Status: PAID</w:t></w:r>
    </w:p>
    {% else %}
    <w:p>
      <w:r><w:t>Status: UNPAID - Payment due by {{ invoice.due_date }}</w:t></w:r>
    </w:p>
    {% endif %}
    {% if notes %}
    <w:p>
      <w:r><w:t xml:space="preserve"> </w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Notes: {{ notes }}</w:t></w:r>
    </w:p>
    {% endif %}
    <w:sectPr/>
  </w:body>
</w:document>"#)?;

    zip.finish()?;

    println!("Created DOCX template: {}", output_path);
    println!("\nTo render the template, run:");
    println!("  cargo run -- examples/invoice_template.docx examples/data.json -o output.docx");

    Ok(())
}
