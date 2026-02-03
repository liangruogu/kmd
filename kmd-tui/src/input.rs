use crate::app::App;
use crossterm::event::{Event, KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};

pub fn handle_event(event: Event, app: &mut App) -> bool {
    match event {
        Event::Key(key) => handle_key(key, app),
        Event::Mouse(mouse) => handle_mouse(mouse, app),
        _ => false,
    }
}

fn handle_key(key: KeyEvent, app: &mut App) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => return true,
        KeyCode::Char('j') => app.scroll = app.scroll.saturating_add(1),
        KeyCode::Char('k') => app.scroll = app.scroll.saturating_sub(1),
        KeyCode::Char('d') => app.scroll = app.scroll.saturating_add(15),
        KeyCode::Char('u') => app.scroll = app.scroll.saturating_sub(15),
        KeyCode::Char('g') => app.scroll = 0,
        KeyCode::Char('G') => app.scroll = 5000, // Temporary hack
        _ => {}
    }
    false
}

fn handle_mouse(mouse: MouseEvent, app: &mut App) -> bool {
    match mouse.kind {
        MouseEventKind::ScrollDown => {
            app.scroll = app.scroll.saturating_add(3); // Scroll 3 lines per wheel tick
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
