use std::{error::Error, io, time::Duration};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use image::{Rgb, RgbImage};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
    Terminal,
};
use ratatui_image::{picker::Picker, Resize};

fn main() -> Result<(), Box<dyn Error>> {
    // 1. Create a test image (Gradient)
    let width = 200;
    let height = 100;
    let mut img = RgbImage::new(width, height);
    for x in 0..width {
        for y in 0..height {
            let r = (x as f32 / width as f32 * 255.0) as u8;
            let g = (y as f32 / height as f32 * 255.0) as u8;
            let b = ((x + y) as f32 / (width + height) as f32 * 255.0) as u8;
            img.put_pixel(x, y, Rgb([r, g, b]));
        }
    }
    let dyn_img = image::DynamicImage::ImageRgb8(img);

    // 2. Setup Terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // 3. Initialize Picker
    // This tries to detect if the terminal supports Kitty, Sixel, or halfblocks
    let mut picker = match Picker::from_query_stdio() {
        Ok(p) => p,
        Err(_) => {
            // Fallback to halfblocks if query fails
            Picker::halfblocks()
        }
    };

    let res = run_app(&mut terminal, &mut picker, dyn_img);

    // 4. Restore Terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("Error: {:?}", err);
    } else {
        println!("Demo finished successfully.");
    }

    Ok(())
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    picker: &mut Picker,
    img: image::DynamicImage,
) -> io::Result<()> {
    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(1), Constraint::Length(3)])
                .split(f.area());

            let area = chunks[0];
            let bottom = chunks[1];

            // Render Image
            // We create a protocol for the image fitting the area
            match picker.new_protocol(img.clone(), area, Resize::Fit(None)) {
                Ok(protocol) => {
                    let image_widget = ratatui_image::Image::new(&protocol);
                    f.render_widget(image_widget, area);
                }
                Err(_) => {
                    f.render_widget(Paragraph::new("Failed to create image protocol"), area);
                }
            }

            // Render Instructions
            let text = format!("Protocol: {:?} | Press 'q' to quit", picker.protocol_type());
            f.render_widget(
                Paragraph::new(text).block(Block::default().borders(Borders::ALL)),
                bottom,
            );
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    if let KeyCode::Char('q') = key.code {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}
