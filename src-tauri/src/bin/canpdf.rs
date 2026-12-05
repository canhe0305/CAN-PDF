use can_app_lib::{mcp, pdf_ops};
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "canpdf",
    version,
    about = "CAN PDF offline CLI & MCP tool for local PDF automation and AI agents"
)]
struct Cli {
    /// Emit machine-readable JSON output for all commands
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect PDF metadata, page count, dimensions, and text availability
    Info {
        /// Path to the PDF file
        file: PathBuf,
    },
    /// Extract embedded text from PDF pages
    Text {
        /// Path to the PDF file
        file: PathBuf,
        /// Optional 1-based page ranges, e.g. "1-3,5"
        #[arg(long)]
        pages: Option<String>,
    },
    /// Run local offline OCR on PDF pages
    Ocr {
        /// Path to the PDF file
        file: PathBuf,
        /// Optional 1-based page ranges, e.g. "1-3"
        #[arg(long)]
        pages: Option<String>,
        /// Recognition language ("chi_sim+eng" or "eng")
        #[arg(long, default_value = "chi_sim+eng")]
        lang: String,
    },
    /// Merge two or more PDF files into a new PDF
    Merge {
        /// Ordered input PDF files (minimum 2)
        #[arg(required = true, num_args = 2..)]
        inputs: Vec<PathBuf>,
        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
        /// Overwrite output file if it already exists
        #[arg(long)]
        overwrite: bool,
    },
    /// Extract selected pages into a new PDF file
    Split {
        /// Input PDF file
        file: PathBuf,
        /// 1-based page selection, e.g. "1-3,5"
        #[arg(long)]
        pages: String,
        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
        /// Overwrite output file if it already exists
        #[arg(long)]
        overwrite: bool,
    },
    /// Rotate pages by a multiple of 90 degrees
    Rotate {
        /// Input PDF file
        file: PathBuf,
        /// Optional 1-based page ranges; defaults to all pages
        #[arg(long)]
        pages: Option<String>,
        /// Clockwise angle in degrees (multiple of 90)
        #[arg(long, allow_hyphen_values = true)]
        angle: i32,
        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
        /// Overwrite output file if it already exists
        #[arg(long)]
        overwrite: bool,
    },
    /// Delete specific pages and write a new PDF
    DeletePages {
        /// Input PDF file
        file: PathBuf,
        /// 1-based pages to delete, e.g. "2,4-5"
        #[arg(long)]
        pages: String,
        /// Output PDF path
        #[arg(short, long)]
        output: PathBuf,
        /// Overwrite output file if it already exists
        #[arg(long)]
        overwrite: bool,
    },
    /// Start an MCP (Model Context Protocol) JSON-RPC 2.0 server over stdio
    Mcp,
}

#[derive(Serialize)]
struct JsonEnvelope<T: Serialize> {
    ok: bool,
    command: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn emit_result<T: Serialize, F: FnOnce(&T)>(
    json_mode: bool,
    command: &'static str,
    result: Result<T, String>,
    print_human: F,
) -> ExitCode {
    match result {
        Ok(data) => {
            if json_mode {
                let envelope = JsonEnvelope {
                    ok: true,
                    command,
                    data: Some(data),
                    error: None,
                };
                println!("{}", serde_json::to_string_pretty(&envelope).unwrap());
            } else {
                print_human(&data);
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if json_mode {
                let envelope: JsonEnvelope<()> = JsonEnvelope {
                    ok: false,
                    command,
                    data: None,
                    error: Some(err),
                };
                println!("{}", serde_json::to_string_pretty(&envelope).unwrap());
            } else {
                eprintln!("错误：{err}");
            }
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;

    match cli.command {
        Commands::Info { file } => {
            emit_result(json, "info", pdf_ops::pdf_info(&file), |info| {
                println!("文件: {}", info.path);
                println!(
                    "页数: {} | 版本: PDF {} | 大小: {} bytes | 加密: {} | 含可选文字: {}",
                    info.page_count,
                    info.version,
                    info.file_size_bytes,
                    info.encrypted,
                    info.has_extractable_text
                );
                if let Some(title) = &info.metadata.title {
                    println!("标题: {title}");
                }
                for p in &info.pages {
                    println!(
                        "  第 {} 页: {:?} x {:?} pt (旋转 {}°)",
                        p.page, p.width_pt, p.height_pt, p.rotation
                    );
                }
            })
        }
        Commands::Text { file, pages } => emit_result(
            json,
            "text",
            pdf_ops::pdf_extract_text(&file, pages.as_deref()),
            |res| {
                for p in &res.pages {
                    println!("=== 第 {} 页 ===", p.page);
                    println!("{}", p.text);
                }
            },
        ),
        Commands::Ocr { file, pages, lang } => emit_result(
            json,
            "ocr",
            pdf_ops::pdf_ocr(&file, pages.as_deref(), &lang),
            |res| {
                println!("OCR 引擎: {} | 共识别 {} 页", res.engine, res.pages.len());
                for p in &res.pages {
                    println!("=== 第 {} 页 ({}x{}) ===", p.page, p.width, p.height);
                    println!("{}", p.text);
                }
            },
        ),
        Commands::Merge {
            inputs,
            output,
            overwrite,
        } => emit_result(
            json,
            "merge",
            pdf_ops::pdf_merge(&inputs, &output, overwrite),
            |res| {
                println!(
                    "已合并输出: {} ({} 页, {} bytes)",
                    res.output_path, res.page_count, res.file_size_bytes
                );
            },
        ),
        Commands::Split {
            file,
            pages,
            output,
            overwrite,
        } => emit_result(
            json,
            "split",
            pdf_ops::pdf_split(&file, &pages, &output, overwrite),
            |res| {
                println!(
                    "已拆分输出: {} ({} 页, {} bytes)",
                    res.output_path, res.page_count, res.file_size_bytes
                );
            },
        ),
        Commands::Rotate {
            file,
            pages,
            angle,
            output,
            overwrite,
        } => emit_result(
            json,
            "rotate",
            pdf_ops::pdf_rotate(&file, pages.as_deref(), angle, &output, overwrite),
            |res| {
                println!(
                    "已旋转输出: {} ({} 页, {} bytes)",
                    res.output_path, res.page_count, res.file_size_bytes
                );
            },
        ),
        Commands::DeletePages {
            file,
            pages,
            output,
            overwrite,
        } => emit_result(
            json,
            "delete-pages",
            pdf_ops::pdf_delete_pages(&file, &pages, &output, overwrite),
            |res| {
                println!(
                    "已删除指定页并输出: {} ({} 页, {} bytes)",
                    res.output_path, res.page_count, res.file_size_bytes
                );
            },
        ),
        Commands::Mcp => match mcp::run_stdio_server() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("MCP 服务错误：{err}");
                ExitCode::from(1)
            }
        },
    }
}
