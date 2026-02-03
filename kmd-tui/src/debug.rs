use crate::app::App;
use std::fs::File;
use std::io::Write;

pub fn debug_dump_document(app: &App) {
    if let Ok(mut file) = File::create("kmd_debug_dump.log") {
        let _ = writeln!(file, "{:#?}", app.document);
    }
}
