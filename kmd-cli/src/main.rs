use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the markdown file
    #[arg(required = false)]
    file: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let (document, base_path) = if let Some(path) = args.file {
        let content = fs::read_to_string(&path)?;
        let document = kmd_core::compiler::compile(&content);
        let base_path = match fs::canonicalize(&path) {
            Ok(p) => p.parent().map(|p| p.to_path_buf()),
            Err(_) => path.parent().map(|p| p.to_path_buf()),
        };
        (document, base_path)
    } else {
        // Empty document
        (kmd_core::ir::KmdDocument { elements: vec![] }, None)
    };

    kmd_tui::run(document, base_path)?;

    Ok(())
}
