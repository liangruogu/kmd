use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the markdown file
    #[arg(required = true)]
    file: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let content = fs::read_to_string(&args.file)?;
    let document = kmd_core::compiler::compile(&content);

    // Resolve the file path to an absolute path to ensure image loading works correctly
    let base_path = match fs::canonicalize(&args.file) {
        Ok(p) => p.parent().map(|p| p.to_path_buf()),
        Err(_) => args.file.parent().map(|p| p.to_path_buf()), // Fallback
    };

    kmd_tui::run(document, base_path)?;

    Ok(())
}
