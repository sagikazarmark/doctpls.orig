//! doctpl CLI - Document Template Engine Command Line Interface

use clap::{Parser, Subcommand};
use doctpl::{DocTemplateEngine, Format};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "doctpl")]
#[command(
    author,
    version,
    about = "Document template engine for DOCX, XML, and HTML"
)]
#[command(
    long_about = "A document template engine that renders templates with JSON data.\n\n\
    Supports DOCX, XML, and HTML formats with Jinja-style template syntax.\n\n\
    Templates can include:\n\
    - Variables: {{ name }}, {{ user.email }}\n\
    - Loops: {% for item in items %}...{% endfor %}\n\
    - Conditionals: {% if condition %}...{% endif %}\n\
    - Filters: {{ value | upper }}, {{ price | round(2) }}"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Render a template with JSON data
    Render {
        /// Path to the template file (DOCX, XML, or HTML)
        template: PathBuf,

        /// JSON data source: file path or inline JSON string
        /// Use '-' to read from stdin
        data: String,

        /// Output file path
        /// If not specified, writes to stdout (for XML/HTML) or requires explicit path (for DOCX)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Force a specific format (overrides extension detection)
        #[arg(short, long, value_parser = parse_format)]
        format: Option<Format>,
    },

    /// Validate a DOCX file structure
    Validate {
        /// Path to the DOCX file to validate
        file: PathBuf,
    },
}

fn parse_format(s: &str) -> Result<Format, String> {
    Format::from_extension(s).ok_or_else(|| format!("Unknown format: {s}"))
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Render {
            template,
            data,
            output,
            format,
        } => {
            render_template(&template, &data, output.as_deref(), format)?;
        }
        Commands::Validate { file } => {
            validate_file(&file)?;
        }
    }

    Ok(())
}

fn render_template(
    template_path: &Path,
    data_source: &str,
    output_path: Option<&Path>,
    format_override: Option<Format>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Determine format
    let format = format_override
        .or_else(|| Format::from_path(template_path))
        .ok_or_else(|| {
            "Cannot determine format from extension. Use --format to specify. \
             Supported: docx, xml, html"
                .to_string()
        })?;

    // Load JSON data
    let data: serde_json::Value = load_json_data(data_source)?;

    // Render template
    let engine = DocTemplateEngine::new();
    let result = engine.render_file_with_format(template_path, &data, format)?;

    // Write output
    match (format, output_path) {
        (Format::Docx, None) => {
            return Err(
                "DOCX output requires --output flag (cannot write binary to stdout)".into(),
            );
        }
        (Format::Docx, Some(path)) => {
            fs::write(path, &result)?;
            eprintln!("Written to {}", path.display());
        }
        (_, Some(path)) => {
            fs::write(path, &result)?;
            eprintln!("Written to {}", path.display());
        }
        (_, None) => {
            io::stdout().write_all(&result)?;
        }
    }

    Ok(())
}

fn load_json_data(source: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    if source == "-" {
        // Read from stdin
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer)?;
        Ok(serde_json::from_str(&buffer)?)
    } else if source.starts_with('{') || source.starts_with('[') {
        // Inline JSON
        Ok(serde_json::from_str(source)?)
    } else {
        // File path
        let content = fs::read_to_string(source)?;
        Ok(serde_json::from_str(&content)?)
    }
}

fn validate_file(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let data = fs::read(path)?;
    doctpl::validate_docx(&data)?;
    println!("Valid DOCX file: {}", path.display());
    Ok(())
}
