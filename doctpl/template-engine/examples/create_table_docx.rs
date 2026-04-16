//! Example: Create a DOCX template with tables and for loops
//!
//! Run with: cargo run --example create_table_docx

use std::io::Write;
use zip::write::FileOptions;
use zip::ZipWriter;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_path = "examples/tables_template.docx";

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

    // word/document.xml - Document with tables
    zip.start_file("word/document.xml", options.clone())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>

    <!-- Title -->
    <w:p>
      <w:pPr><w:pStyle w:val="Title"/></w:pPr>
      <w:r><w:t>{{ report_title }}</w:t></w:r>
    </w:p>

    <w:p>
      <w:r><w:t>Department: {{ department }} | Generated: {{ generated_date }}</w:t></w:r>
    </w:p>

    <w:p><w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>

    <!-- Section: Sales Representatives -->
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Sales Representative Performance</w:t></w:r>
    </w:p>

    <!-- Table 1: Sales Reps -->
    <w:tbl>
      <w:tblPr>
        <w:tblW w:w="5000" w:type="pct"/>
        <w:tblBorders>
          <w:top w:val="single" w:sz="4" w:color="000000"/>
          <w:left w:val="single" w:sz="4" w:color="000000"/>
          <w:bottom w:val="single" w:sz="4" w:color="000000"/>
          <w:right w:val="single" w:sz="4" w:color="000000"/>
          <w:insideH w:val="single" w:sz="4" w:color="000000"/>
          <w:insideV w:val="single" w:sz="4" w:color="000000"/>
        </w:tblBorders>
      </w:tblPr>

      <!-- Header Row -->
      <w:tr>
        <w:trPr><w:tblHeader/></w:trPr>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>#</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Name</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Region</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Deals</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Revenue</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="3498DB"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Status</w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Data Rows (Loop) -->
      {% for rep in sales_reps %}
      <w:tr>
        <w:tc><w:p><w:r><w:t>{{ loop.index }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ rep.name }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ rep.region }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ rep.deals_closed }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ rep.revenue }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r>{% if rep.revenue >= rep.quota %}<w:rPr><w:color w:val="27AE60"/></w:rPr><w:t>Met Quota</w:t>{% else %}<w:rPr><w:color w:val="E74C3C"/></w:rPr><w:t>Below Quota</w:t>{% endif %}</w:r></w:p></w:tc>
      </w:tr>
      {% endfor %}

    </w:tbl>

    <w:p><w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>

    <!-- Section: Products -->
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Product Sales Summary</w:t></w:r>
    </w:p>

    <!-- Table 2: Products -->
    <w:tbl>
      <w:tblPr>
        <w:tblW w:w="5000" w:type="pct"/>
        <w:tblBorders>
          <w:top w:val="single" w:sz="4" w:color="000000"/>
          <w:left w:val="single" w:sz="4" w:color="000000"/>
          <w:bottom w:val="single" w:sz="4" w:color="000000"/>
          <w:right w:val="single" w:sz="4" w:color="000000"/>
          <w:insideH w:val="single" w:sz="4" w:color="000000"/>
          <w:insideV w:val="single" w:sz="4" w:color="000000"/>
        </w:tblBorders>
      </w:tblPr>

      <!-- Header Row -->
      <w:tr>
        <w:trPr><w:tblHeader/></w:trPr>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="2ECC71"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>SKU</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="2ECC71"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Product</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="2ECC71"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Units Sold</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="2ECC71"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Unit Price</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="2ECC71"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Total</w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Data Rows (Loop) -->
      {% for product in products %}
      <w:tr>
        <w:tc><w:p><w:r><w:t>{{ product.sku }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ product.name }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ product.units_sold }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ product.unit_price }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ product.units_sold * product.unit_price }}</w:t></w:r></w:p></w:tc>
      </w:tr>
      {% endfor %}

    </w:tbl>

    <w:p><w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>

    <!-- Section: Monthly Summary -->
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Monthly Performance</w:t></w:r>
    </w:p>

    <!-- Table 3: Monthly Summary -->
    <w:tbl>
      <w:tblPr>
        <w:tblW w:w="5000" w:type="pct"/>
        <w:tblBorders>
          <w:top w:val="single" w:sz="4" w:color="000000"/>
          <w:left w:val="single" w:sz="4" w:color="000000"/>
          <w:bottom w:val="single" w:sz="4" w:color="000000"/>
          <w:right w:val="single" w:sz="4" w:color="000000"/>
          <w:insideH w:val="single" w:sz="4" w:color="000000"/>
          <w:insideV w:val="single" w:sz="4" w:color="000000"/>
        </w:tblBorders>
      </w:tblPr>

      <!-- Header Row -->
      <w:tr>
        <w:trPr><w:tblHeader/></w:trPr>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="9B59B6"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Month</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="9B59B6"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Revenue</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="9B59B6"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Expenses</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="9B59B6"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>Profit</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="9B59B6"/></w:tcPr><w:p><w:r><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:t>New Customers</w:t></w:r></w:p></w:tc>
      </w:tr>

      <!-- Data Rows (Loop with first/last checks) -->
      {% for month in monthly_summary %}
      <w:tr>
        <w:tc><w:p><w:r><w:t>{{ month.month }}{% if loop.first %} (Q1 Start){% endif %}{% if loop.last %} (Q1 End){% endif %}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ month.revenue }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ month.expenses }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>${{ month.revenue - month.expenses }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>{{ month.new_customers }}</w:t></w:r></w:p></w:tc>
      </w:tr>
      {% endfor %}

      <!-- Summary Row -->
      <w:tr>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="ECF0F1"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>TOTAL</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="ECF0F1"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>${{ total_revenue }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="ECF0F1"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>${{ total_expenses }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="ECF0F1"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>${{ total_profit }}</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:shd w:val="clear" w:fill="ECF0F1"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>99</w:t></w:r></w:p></w:tc>
      </w:tr>

    </w:tbl>

    <w:sectPr/>
  </w:body>
</w:document>"#)?;

    zip.finish()?;

    println!("Created DOCX table template: {}", output_path);
    println!("\nTo render the template, run:");
    println!("  cargo run -- examples/tables_template.docx examples/table_data.json -o examples/tables_output.docx");

    Ok(())
}
