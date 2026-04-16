//! Template Engine CLI

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use serde_json::Value as JsonValue;

use template_engine::{Engine, EngineConfig, MissingVariableBehavior, TemplateFormat};

/// Template engine CLI - render document templates with JSON data
#[derive(Parser)]
#[command(name = "template-engine")]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Template file path (use - for stdin)
    template: String,

    /// Data source: file path or inline JSON (use -d for inline)
    #[arg(short = 'D', long = "data-file")]
    data_file: Option<PathBuf>,

    /// Inline JSON data
    #[arg(short = 'd', long = "data")]
    data: Option<String>,

    /// Output file (default: stdout)
    #[arg(short = 'o', long = "output")]
    output: Option<PathBuf>,

    /// Template format (auto-detected if not specified)
    #[arg(short = 'f', long = "format", value_enum)]
    format: Option<FormatArg>,

    /// Behavior for missing variables
    #[arg(long = "missing-variable", value_enum, default_value = "strict")]
    missing_variable: MissingVariableArg,

    /// Disable auto-escaping
    #[arg(long = "no-escape")]
    no_escape: bool,

    /// Error output format
    #[arg(long = "error-format", value_enum, default_value = "text")]
    error_format: ErrorFormatArg,

    /// Verbose output
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,

    /// Quiet mode (suppress warnings)
    #[arg(short = 'q', long = "quiet")]
    quiet: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Html,
    Xml,
    Docx,
}

impl From<FormatArg> for TemplateFormat {
    fn from(arg: FormatArg) -> Self {
        match arg {
            FormatArg::Html => TemplateFormat::Html,
            FormatArg::Xml => TemplateFormat::Xml,
            FormatArg::Docx => TemplateFormat::Docx,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum MissingVariableArg {
    Strict,
    Preserve,
    Empty,
}

impl From<MissingVariableArg> for MissingVariableBehavior {
    fn from(arg: MissingVariableArg) -> Self {
        match arg {
            MissingVariableArg::Strict => MissingVariableBehavior::Strict,
            MissingVariableArg::Preserve => MissingVariableBehavior::Preserve,
            MissingVariableArg::Empty => MissingVariableBehavior::Empty,
        }
    }
}

#[derive(Clone, ValueEnum)]
enum ErrorFormatArg {
    Text,
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {}", e);
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    // Load data
    let data: JsonValue = if let Some(inline_data) = &cli.data {
        serde_json::from_str(inline_data)?
    } else if let Some(data_file) = &cli.data_file {
        let content = std::fs::read_to_string(data_file)?;
        serde_json::from_str(&content)?
    } else {
        // Empty object if no data provided
        serde_json::json!({})
    };

    if cli.verbose {
        eprintln!("Data loaded: {} keys", data.as_object().map(|o| o.len()).unwrap_or(0));
    }

    // Configure engine
    let config = EngineConfig::new()
        .missing_variable_behavior(cli.missing_variable.into())
        .auto_escape(!cli.no_escape);

    let engine = Engine::with_config(config);

    // Load and compile template
    let template_path = &cli.template;

    if template_path == "-" {
        // Read from stdin
        let mut template_content = String::new();
        io::stdin().read_to_string(&mut template_content)?;

        let format = cli.format.map(|f| f.into());
        let compiled = engine.compile(&template_content, format)?;

        let result = engine.render(&compiled, &data)?;
        output_result(&cli, result.as_bytes())?;
    } else {
        let path = PathBuf::from(template_path);

        if cli.verbose {
            eprintln!("Loading template: {}", path.display());
        }

        let compiled = engine.compile_file(&path)?;

        // Check if DOCX - needs bytes output
        let is_docx = path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("docx"))
            .unwrap_or(false)
            || cli.format.as_ref().map(|f| matches!(f, FormatArg::Docx)).unwrap_or(false);

        if is_docx {
            let result = engine.render_to_bytes(&compiled, &data)?;
            output_result(&cli, &result)?;
        } else {
            let result = engine.render(&compiled, &data)?;
            output_result(&cli, result.as_bytes())?;
        }
    }

    if cli.verbose {
        eprintln!("Rendering complete");
    }

    Ok(())
}

fn output_result(cli: &Cli, data: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(output_path) = &cli.output {
        std::fs::write(output_path, data)?;
        if cli.verbose {
            eprintln!("Output written to: {}", output_path.display());
        }
    } else {
        io::stdout().write_all(data)?;
    }
    Ok(())
}
