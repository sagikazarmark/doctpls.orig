//! CLI for the template engine.
//!
//! Usage:
//! ```text
//! template-engine [OPTIONS] <TEMPLATE> [DATA]
//!
//! Arguments:
//!   <TEMPLATE>  Path to template file (.html, .xml, .docx)
//!   [DATA]      Path to JSON data file (or - for stdin)
//!
//! Options:
//!   -o, --output <FILE>     Output file path (default: stdout for text, required for DOCX)
//!   -d, --data <JSON>       Inline JSON data string
//!   -s, --strict            Error on missing variables (default)
//!   -e, --empty             Replace missing variables with empty string
//!   -p, --preserve          Preserve missing variable expressions
//!   -h, --help              Print help
//!   -V, --version           Print version
//! ```

use clap::Parser;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use template_engine::{
    format::{detect_format, Format},
    EngineConfig, MissingVariableBehavior, TemplateEngine,
};

#[derive(Parser)]
#[command(name = "template-engine")]
#[command(about = "Render document templates with JSON data")]
#[command(version)]
struct Cli {
    /// Path to template file
    template: PathBuf,

    /// Path to JSON data file (use - for stdin)
    data: Option<PathBuf>,

    /// Output file path
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Inline JSON data
    #[arg(short = 'd', long = "inline-data")]
    inline_data: Option<String>,

    /// Error on missing variables (default)
    #[arg(short, long, group = "missing")]
    strict: bool,

    /// Replace missing variables with empty string
    #[arg(short, long, group = "missing")]
    empty: bool,

    /// Preserve missing variable expressions
    #[arg(short, long, group = "missing")]
    preserve: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Load template
    let template = std::fs::read(&cli.template)?;

    // Load data
    let data: serde_json::Value = if let Some(inline) = &cli.inline_data {
        serde_json::from_str(inline)?
    } else if let Some(data_path) = &cli.data {
        if data_path.to_str() == Some("-") {
            let mut buffer = String::new();
            io::stdin().read_to_string(&mut buffer)?;
            serde_json::from_str(&buffer)?
        } else {
            let file = std::fs::File::open(data_path)?;
            serde_json::from_reader(file)?
        }
    } else {
        serde_json::json!({})
    };

    // Configure engine
    let missing_behavior = if cli.empty {
        MissingVariableBehavior::Empty
    } else if cli.preserve {
        MissingVariableBehavior::Preserve
    } else {
        MissingVariableBehavior::Strict
    };

    let config = EngineConfig {
        missing_variable_behavior: missing_behavior,
        auto_escape: true,
    };

    let engine = TemplateEngine::new(config);

    // Render
    let output = engine.render(&template, &data)?;

    // Write output
    if let Some(output_path) = &cli.output {
        std::fs::write(output_path, output)?;
        eprintln!("Output written to: {}", output_path.display());
    } else {
        // For DOCX, output path is required
        let format = detect_format(&template)?;
        if format == Format::Docx {
            eprintln!("Error: --output is required for DOCX files");
            std::process::exit(1);
        }
        io::stdout().write_all(&output)?;
    }

    Ok(())
}
