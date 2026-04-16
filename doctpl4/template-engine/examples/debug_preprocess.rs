use template_engine::docx::preprocess;
use std::fs::File;
use std::io::Read;
use zip::ZipArchive;

fn main() {
    let file = File::open("/workspace/template-engine/test.docx").unwrap();
    let mut archive = ZipArchive::new(file).unwrap();

    let mut doc_file = archive.by_name("word/document.xml").unwrap();
    let mut xml = String::new();
    doc_file.read_to_string(&mut xml).unwrap();

    // Extract just the paragraph containing client.name
    if let Some(start) = xml.find("client.name") {
        let para_start = xml[..start].rfind("<w:p ").unwrap_or(0);
        let para_end = xml[start..].find("</w:p>").map(|i| start + i + 6).unwrap_or(xml.len());
        let para_xml = &xml[para_start..para_end];

        println!("=== Original text elements ===");
        for part in para_xml.split("<w:t") {
            if let Some(gt_pos) = part.find('>') {
                if let Some(end_pos) = part[gt_pos..].find("</w:t>") {
                    let text = &part[gt_pos + 1..gt_pos + end_pos];
                    println!("TEXT: {:?}", text);
                }
            }
        }

        // Preprocess
        match preprocess(para_xml) {
            Ok(result) => {
                println!("\n=== Preprocessed text elements ===");
                for part in result.split("<w:t") {
                    if let Some(gt_pos) = part.find('>') {
                        if let Some(end_pos) = part[gt_pos..].find("</w:t>") {
                            let text = &part[gt_pos + 1..gt_pos + end_pos];
                            println!("TEXT: {:?}", text);
                        }
                    }
                }
            }
            Err(e) => println!("Preprocess error: {}", e),
        }
    }
}
