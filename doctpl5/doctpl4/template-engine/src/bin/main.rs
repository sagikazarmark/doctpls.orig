//! CLI for the DOCX template engine.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use template_engine::{Config, TemplateEngine};

#[derive(Parser)]
#[command(name = "docx-template")]
#[command(author, version, about = "Render DOCX templates with JSON data", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Render a DOCX template with JSON data
    Render {
        /// Path to the DOCX template file
        #[arg(short, long)]
        template: PathBuf,

        /// Path to the JSON data file
        #[arg(short, long)]
        data: PathBuf,

        /// Path for the output DOCX file
        #[arg(short, long)]
        output: PathBuf,

        /// Enable strict mode (fail on missing variables)
        #[arg(long, default_value = "false")]
        strict: bool,

        /// Disable cleanup of empty structures
        #[arg(long, default_value = "false")]
        no_cleanup: bool,
    },

    /// Validate a DOCX template without rendering
    Validate {
        /// Path to the DOCX template file
        #[arg(short, long)]
        template: PathBuf,

        /// Output validation details in JSON format
        #[arg(long, default_value = "false")]
        json: bool,
    },

    /// Extract and display template expressions
    Inspect {
        /// Path to the DOCX template file
        #[arg(short, long)]
        template: PathBuf,

        /// Show detailed information
        #[arg(long, default_value = "false")]
        verbose: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Render {
            template,
            data,
            output,
            strict,
            no_cleanup,
        } => cmd_render(template, data, output, strict, no_cleanup),
        Commands::Validate { template, json } => cmd_validate(template, json),
        Commands::Inspect { template, verbose } => cmd_inspect(template, verbose),
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn cmd_render(
    template: PathBuf,
    data: PathBuf,
    output: PathBuf,
    strict: bool,
    no_cleanup: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    // Read the data file
    let data_str = std::fs::read_to_string(&data)?;
    let data: serde_json::Value = serde_json::from_str(&data_str)?;

    // Configure the engine
    let config = Config::default()
        .with_strict_mode(strict)
        .with_cleanup_empty(!no_cleanup);

    let engine = TemplateEngine::new(config);

    // Render
    engine.render_file(&template, &data, &output)?;

    println!("Successfully rendered template to: {}", output.display());
    Ok(())
}

fn cmd_validate(template: PathBuf, json_output: bool) -> Result<(), Box<dyn std::error::Error>> {
    let template_bytes = std::fs::read(&template)?;
    let result = template_engine::validate(&template_bytes)?;

    if json_output {
        let output = serde_json::json!({
            "valid": result.valid,
            "expression_count": result.expression_count,
            "files_processed": result.files_processed,
            "errors": result.errors,
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        if result.valid {
            println!("Template is valid");
            println!("  Expressions found: {}", result.expression_count);
            println!("  Files processed: {}", result.files_processed.len());
            for file in &result.files_processed {
                println!("    - {}", file);
            }
        } else {
            println!("Template has errors:");
            for error in &result.errors {
                println!("  - {}", error);
            }
        }
    }

    if result.valid {
        Ok(())
    } else {
        std::process::exit(1);
    }
}

fn cmd_inspect(template: PathBuf, verbose: bool) -> Result<(), Box<dyn std::error::Error>> {
    let template_bytes = std::fs::read(&template)?;
    let archive = template_engine::docx::DocxArchive::from_bytes(&template_bytes)?;

    println!("Template: {}", template.display());
    println!();

    for path in template_engine::docx::archive::TEMPLATE_FILES {
        if let Some(content) = archive.get_file_str(path)? {
            let expressions = template_engine::docx::find_expressions(content)?;

            if !expressions.is_empty() {
                println!("{}:", path);

                for expr in &expressions {
                    let kind = match expr.kind {
                        template_engine::docx::ExpressionKind::Output => "output",
                        template_engine::docx::ExpressionKind::Control => "control",
                        template_engine::docx::ExpressionKind::Comment => "comment",
                    };

                    if verbose {
                        println!(
                            "  [{:7}] {} (pos: {}-{})",
                            kind, expr.text, expr.start, expr.end
                        );
                    } else {
                        println!("  [{:7}] {}", kind, expr.text);
                    }
                }

                println!();
            }
        }
    }

    Ok(())
}
