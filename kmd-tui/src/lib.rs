pub mod app;
pub mod debug;
pub mod input;
pub mod renderer;

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use kmd_core::ir::KmdDocument;
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use std::io;

use std::path::PathBuf;

pub fn run(document: KmdDocument, base_path: Option<PathBuf>) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = app::App::new(document, base_path);
    
    // If no document was loaded (empty elements), default to File Picker
    if app.document.elements.is_empty() {
        app.mode = app::AppMode::FilePicker;
        app.scan_current_directory();
    }

    debug::debug_dump_document(&app);
    let res = run_app(&mut terminal, app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err);
    }

    Ok(())
}

use std::time::Duration;

fn run_app<B: Backend>(terminal: &mut Terminal<B>, mut app: app::App) -> io::Result<()> {
    loop {
        terminal
            .draw(|f| renderer::render(f, &mut app))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        // Use poll with a timeout to allow the loop to continue and redraw
        // even if there are no events (e.g., when images finish loading)
        if event::poll(Duration::from_millis(100))? {
            let event = event::read()?;
            if input::handle_event(event, &mut app) {
                return Ok(());
            }
        }
        app.tick = app.tick.wrapping_add(1);
    }
}
