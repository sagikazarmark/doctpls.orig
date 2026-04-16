//! CLI interface for the template engine

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use serde_json::Value as JsonValue;

use template_engine::{Engine, EngineConfig, MissingVariableBehavior, TemplateError, TemplateFormat};

#[derive(Parser, Debug)]
#[command(name = "template-engine")]
#[command(about = "Render document templates with JSON data")]
#[command(version)]
struct Args {
    /// Path to template file (.html, .xml, .docx)
    #[arg(value_name = "TEMPLATE")]
    template: PathBuf,

    /// Path to JSON data file (reads from stdin if not provided)
    #[arg(value_name = "DATA")]
    data: Option<PathBuf>,

    /// Output file path (required for DOCX, stdout for HTML/XML by default)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Inline JSON data (alternative to DATA file)
    #[arg(short = 'd', long = "data")]
    inline_data: Option<String>,

    /// Template format: html, xml, docx (auto-detected from extension by default)
    #[arg(short, long)]
    format: Option<String>,

    /// Behavior for missing variables: strict, preserve, empty
    #[arg(long = "missing-variable", default_value = "strict")]
    missing_variable: String,

    /// Disable automatic HTML/XML escaping
    #[arg(long = "no-auto-escape")]
    no_auto_escape: bool,

    /// Error output format: human, json
    #[arg(long = "error-format", default_value = "human")]
    error_format: String,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Suppress non-error output
    #[arg(short, long)]
    quiet: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();

    match run(args) {
        Ok(_) => ExitCode::SUCCESS,
        Err((code, message)) => {
            eprintln!("{}", message);
            ExitCode::from(code)
        }
    }
}

fn run(args: Args) -> Result<(), (u8, String)> {
    // Parse missing variable behavior
    let missing_behavior = match args.missing_variable.as_str() {
        "strict" => MissingVariableBehavior::Strict,
        "preserve" => MissingVariableBehavior::Preserve,
        "empty" => MissingVariableBehavior::Empty,
        _ => {
            return Err((
                5,
                format!("Invalid missing-variable value: {}", args.missing_variable),
            ))
        }
    };

    // Detect format
    let format = if let Some(f) = &args.format {
        match f.as_str() {
            "html" => Some(TemplateFormat::Html),
            "xml" => Some(TemplateFormat::Xml),
            "docx" => Some(TemplateFormat::Docx),
            _ => return Err((5, format!("Invalid format: {}", f))),
        }
    } else {
        None
    };

    // Check DOCX output requirement
    let detected_format = format.unwrap_or_else(|| {
        match args.template.extension().and_then(|e| e.to_str()) {
            Some("docx") => TemplateFormat::Docx,
            Some("xml") => TemplateFormat::Xml,
            _ => TemplateFormat::Html,
        }
    });

    if detected_format == TemplateFormat::Docx && args.output.is_none() {
        return Err((5, "DOCX output requires -o/--output flag".to_string()));
    }

    // Load JSON data
    let data = load_data(&args)?;

    // Configure engine
    let config = EngineConfig::new()
        .missing_variable_behavior(missing_behavior)
        .auto_escape(!args.no_auto_escape);

    let engine = Engine::with_config(config);

    // Compile template
    let template = engine
        .compile_file(&args.template)
        .map_err(|e| error_to_exit(&e, &args.error_format))?;

    // Render
    if detected_format == TemplateFormat::Docx {
        let output_path = args.output.unwrap();
        let bytes = engine
            .render_to_bytes(&template, &data)
            .map_err(|e| error_to_exit(&e, &args.error_format))?;

        std::fs::write(&output_path, bytes).map_err(|e| {
            (
                4,
                format!("Failed to write output: {}", e),
            )
        })?;

        if !args.quiet {
            eprintln!("Rendered successfully: {}", output_path.display());
        }
    } else {
        let rendered = engine
            .render(&template, &data)
            .map_err(|e| error_to_exit(&e, &args.error_format))?;

        if let Some(output_path) = args.output {
            std::fs::write(&output_path, &rendered).map_err(|e| {
                (
                    4,
                    format!("Failed to write output: {}", e),
                )
            })?;

            if !args.quiet {
                eprintln!("Rendered successfully: {}", output_path.display());
            }
        } else {
            print!("{}", rendered);
        }
    }

    Ok(())
}

fn load_data(args: &Args) -> Result<JsonValue, (u8, String)> {
    let json_str = if let Some(inline) = &args.inline_data {
        inline.clone()
    } else if let Some(path) = &args.data {
        std::fs::read_to_string(path)
            .map_err(|e| (4, format!("Failed to read data file: {}", e)))?
    } else {
        // Read from stdin
        let mut buffer = String::new();
        io::stdin()
            .read_to_string(&mut buffer)
            .map_err(|e| (4, format!("Failed to read from stdin: {}", e)))?;
        buffer
    };

    serde_json::from_str(&json_str).map_err(|e| (2, format!("Invalid JSON: {}", e)))
}

fn error_to_exit(error: &TemplateError, format: &str) -> (u8, String) {
    let code = match error {
        TemplateError::SyntaxError { .. }
        | TemplateError::UnmatchedDelimiter { .. }
        | TemplateError::InvalidExpression { .. } => 1,
        TemplateError::MissingVariable { .. }
        | TemplateError::TypeError { .. }
        | TemplateError::FilterError { .. }
        | TemplateError::IndexOutOfBounds { .. } => 3,
        TemplateError::InvalidDocx { .. }
        | TemplateError::CorruptedZip { .. }
        | TemplateError::XmlParseError { .. }
        | TemplateError::IoError { .. } => 4,
    };

    let message = if format == "json" {
        serde_json::json!({
            "error": format!("{:?}", error).split('{').next().unwrap_or("Unknown"),
            "message": error.to_string(),
        })
        .to_string()
    } else {
        format!("Error: {}", error)
    };

    (code, message)
}
