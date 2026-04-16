use std::env;
use std::path::PathBuf;

#[allow(dead_code)]
mod docx_fixtures {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testing/docx_fixtures.rs"
    ));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/docx-fixtures"));

    docx_fixtures::write_fixtures_to(&output_dir)
}
