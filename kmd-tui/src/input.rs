use crate::app::{App, AppMode};
use crossterm::event::{Event, KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};

pub fn handle_event(event: Event, app: &mut App) -> bool {
    match event {
        Event::Key(key) => handle_key(key, app),
        Event::Mouse(mouse) => handle_mouse(mouse, app),
        _ => false,
    }
}

fn handle_key(key: KeyEvent, app: &mut App) -> bool {
    match app.mode {
        AppMode::Viewer => handle_viewer_key(key, app),
        AppMode::FilePicker => handle_picker_key(key, app),
    }
}

fn handle_viewer_key(key: KeyEvent, app: &mut App) -> bool {
    let max_scroll = app.content_height.saturating_sub(app.viewport_height);

    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => return true,
        KeyCode::Char('h') => {
            // Switch to File Picker
            app.mode = AppMode::FilePicker;
            app.scan_current_directory(); // Refresh list
        }
        KeyCode::Char('j') => app.scroll = (app.scroll + 1).min(max_scroll),
        KeyCode::Char('k') => app.scroll = app.scroll.saturating_sub(1),
        KeyCode::Char('d') => app.scroll = (app.scroll + 15).min(max_scroll),
        KeyCode::Char('u') => app.scroll = app.scroll.saturating_sub(15),
        KeyCode::Char('g') => app.scroll = 0,
        KeyCode::Char('G') => app.scroll = max_scroll,
        _ => {}
    }
    false
}

fn handle_picker_key(key: KeyEvent, app: &mut App) -> bool {
    if app.input_mode {
        match key.code {
            KeyCode::Enter => {
                // Open selected file
                if let Some(path) = app.filtered_list.get(app.selected_file_idx).cloned() {
                    if let Err(e) = app.load_file(path) {
                        // TODO: Handle error visually? For now just print to stderr
                        eprintln!("Error loading file: {}", e);
                    }
                }
                app.input_mode = false;
            }
            KeyCode::Esc => {
                app.input_mode = false;
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.update_filter();
            }
            KeyCode::Char(c) => {
                app.search_query.push(c);
                app.update_filter();
            }
            _ => {}
        }
    } else {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return true,
            KeyCode::Char('/') => {
                app.input_mode = true;
                // app.search_query.clear(); // Optional: clear on new search? Or keep? Keeping is nicer.
            }
            KeyCode::Char('j') => {
                if !app.filtered_list.is_empty() {
                    app.selected_file_idx =
                        (app.selected_file_idx + 1).min(app.filtered_list.len() - 1);
                }
            }
            KeyCode::Char('k') => {
                app.selected_file_idx = app.selected_file_idx.saturating_sub(1);
            }
            KeyCode::Enter | KeyCode::Char('l') => {
                if let Some(path) = app.filtered_list.get(app.selected_file_idx).cloned() {
                    if let Err(e) = app.load_file(path) {
                        eprintln!("Error loading file: {}", e);
                    }
                }
            }
            _ => {}
        }
    }
    false
}

fn handle_mouse(mouse: MouseEvent, app: &mut App) -> bool {
    let max_scroll = app.content_height.saturating_sub(app.viewport_height);

    match mouse.kind {
        MouseEventKind::ScrollDown => {
            app.scroll = (app.scroll + 3).min(max_scroll);
        }
        MouseEventKind::ScrollUp => {
            app.scroll = app.scroll.saturating_sub(3);
        }
        MouseEventKind::Down(MouseButton::Left) => {
            let col = mouse.column;
            let row = mouse.row;
            let links = app.link_regions.lock().unwrap();
            for (rect, url) in links.iter() {
                if col >= rect.x
                    && col < rect.x + rect.width
                    && row >= rect.y
                    && row < rect.y + rect.height
                {
                    let _ = open::that(url);
                    break;
                }
            }
        }
        _ => {}
    }
    false
}
