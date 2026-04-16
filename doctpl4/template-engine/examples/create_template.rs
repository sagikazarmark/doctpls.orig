//! Script to create a sample DOCX template for testing.
//!
//! Run with: cargo run --example create_template

use std::fs::File;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;
use zip::ZipWriter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_path = "examples/invoice_template.docx";
    let file = File::create(output_path)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    // [Content_Types].xml
    zip.start_file("[Content_Types].xml", options)?;
    zip.write_all(CONTENT_TYPES.as_bytes())?;

    // _rels/.rels
    zip.start_file("_rels/.rels", options)?;
    zip.write_all(RELS.as_bytes())?;

    // word/_rels/document.xml.rels
    zip.start_file("word/_rels/document.xml.rels", options)?;
    zip.write_all(DOCUMENT_RELS.as_bytes())?;

    // word/document.xml - the main template content
    zip.start_file("word/document.xml", options)?;
    zip.write_all(DOCUMENT_XML.as_bytes())?;

    zip.finish()?;
    println!("Created template: {}", output_path);
    Ok(())
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
</Relationships>"#;

const DOCUMENT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <!-- Invoice Header -->
    <w:p>
      <w:pPr><w:jc w:val="center"/></w:pPr>
      <w:r><w:rPr><w:b/><w:sz w:val="48"/></w:rPr><w:t>INVOICE</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Invoice #: </w:t></w:r>
      <w:r><w:t>{{ invoice.number }}</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Date: </w:t></w:r>
      <w:r><w:t>{{ invoice.date | format_date("%B %d, %Y") }}</w:t></w:r>
    </w:p>

    <w:p><w:r><w:t></w:t></w:r></w:p>

    <!-- Customer Info -->
    <w:p>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Bill To:</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.name }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.address }}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ customer.city }}, {{ customer.state }} {{ customer.zip }}</w:t></w:r>
    </w:p>

    <w:p><w:r><w:t></w:t></w:r></w:p>

    <!-- Items Table -->
    <w:tbl>
      <w:tblPr>
        <w:tblW w:w="5000" w:type="pct"/>
        <w:tblBorders>
          <w:top w:val="single" w:sz="4"/>
          <w:left w:val="single" w:sz="4"/>
          <w:bottom w:val="single" w:sz="4"/>
          <w:right w:val="single" w:sz="4"/>
          <w:insideH w:val="single" w:sz="4"/>
          <w:insideV w:val="single" w:sz="4"/>
        </w:tblBorders>
      </w:tblPr>

      <!-- Header Row -->
      <w:tr>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Description</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Qty</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Unit Price</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Total</w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Loop Start Row (will be removed) -->
      <w:tr>
        <w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Data Row (will be repeated) -->
      <w:tr>
        <w:tc><w:p><w:r><w:t>{{ item.description }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ item.quantity }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ item.unit_price | format_currency("$", 2) }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ item.total | format_currency("$", 2) }}</w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Loop End Row (will be removed) -->
      <w:tr>
        <w:tc><w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Totals -->
      <w:tr>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Subtotal:</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ subtotal | format_currency("$", 2) }}</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Tax:</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ tax | format_currency("$", 2) }}</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>TOTAL:</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{{ total | format_currency("$", 2) }}</w:t></w:r></w:p></w:tc>
      </w:tr>
    </w:tbl>

    <w:p><w:r><w:t></w:t></w:r></w:p>

    <!-- Premium Member Discount (conditional) -->
    <w:p>
      <w:r><w:t>{% if premium_member %}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:rPr><w:i/></w:rPr><w:t>Thank you for being a Premium Member! You receive priority support.</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{% endif %}</w:t></w:r>
    </w:p>

    <w:p><w:r><w:t></w:t></w:r></w:p>

    <!-- Notes -->
    <w:p>
      <w:r><w:rPr><w:b/></w:rPr><w:t>Notes:</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>{{ notes }}</w:t></w:r>
    </w:p>

    <w:sectPr/>
  </w:body>
</w:document>"#;
