use crate::app::{App, AppMode, ImageState};
use kmd_core::ir::{BlockElement, InlineElement};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Row, Table},
    Frame,
};

use std::sync::OnceLock;
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static THEME_SET: OnceLock<ThemeSet> = OnceLock::new();

fn get_syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn get_theme_set() -> &'static ThemeSet {
    THEME_SET.get_or_init(ThemeSet::load_defaults)
}

pub fn render(f: &mut Frame, app: &mut App) {
    match app.mode {
        AppMode::Viewer => render_viewer(f, app),
        AppMode::FilePicker => render_file_picker(f, app),
    }
}

fn render_file_picker(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Banner
            Constraint::Min(0),    // List
            Constraint::Length(3), // Search bar
        ])
        .split(f.area());

    let banner_area = chunks[0];
    let list_area = chunks[1];
    let search_area = chunks[2];

    // Banner
    let banner = Paragraph::new(Line::from(vec![
        Span::styled(
            " KMD ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " Markdown Viewer ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .style(Style::default().fg(Color::DarkGray)),
    )
    .alignment(ratatui::layout::Alignment::Center);
    f.render_widget(banner, banner_area);

    // File List
    let items: Vec<ListItem> = app
        .filtered_list
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let path_str = path.to_string_lossy();
            let is_selected = i == app.selected_file_idx;

            // Icon
            let icon = if path.is_dir() { "📁 " } else { "📄 " };

            let style = if is_selected {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            let prefix = if is_selected { "> " } else { "  " };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, Style::default().fg(Color::Cyan)),
                Span::raw(icon),
                Span::styled(path_str, style),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(Span::styled(
                    " File Picker (Press '/' to search) ",
                    Style::default().fg(Color::Cyan),
                )),
        )
        .highlight_symbol(""); // We use custom prefix

    f.render_widget(list, list_area);

    // Search Bar
    let search_text = format!("Search: {}", app.search_query);
    let search_style = if !app.search_query.is_empty() {
        Style::default().fg(Color::White)
    } else {
        Style::default().fg(Color::Gray)
    };

    let search = Paragraph::new(search_text).style(search_style).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );

    f.render_widget(search, search_area);
}

fn render_viewer(f: &mut Frame, app: &mut App) {
    // Clear link regions for the current frame
    {
        let mut links = app.link_regions.lock().unwrap();
        links.clear();
    }

    let main_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(20), // Left margin
            Constraint::Percentage(60), // Content
            Constraint::Percentage(20), // Right margin
        ])
        .split(f.area());

    let content_area = main_layout[1];

    // Clear the content area to avoid artifacts when scrolling
    f.render_widget(Clear, content_area);

    let ops = flatten_document(app, content_area.width);

    // Calculate total content height
    let mut total_content_height = 0u16;
    for op in &ops {
        total_content_height += calculate_op_height(op, app, content_area.width);
    }

    // Update app's content height for scrolling limits
    app.content_height = total_content_height;
    app.viewport_height = content_area.height;

    let mut current_y = 0u16;
    let scroll = app.scroll;
    let viewport_height = content_area.height;

    for op in ops {
        let op_height = calculate_op_height(&op, app, content_area.width);

        if current_y + op_height > scroll && current_y < scroll + viewport_height {
            let (screen_y_offset, internal_offset, height_to_render) = if current_y < scroll {
                (
                    0,
                    scroll - current_y,
                    op_height.saturating_sub(scroll - current_y),
                )
            } else {
                (current_y - scroll, 0, op_height)
            };

            let visible_height =
                height_to_render.min(viewport_height.saturating_sub(screen_y_offset));

            if visible_height > 0 {
                let rect = Rect {
                    x: content_area.x,
                    y: content_area.y + screen_y_offset,
                    width: content_area.width,
                    height: visible_height,
                };

                match op {
                    RenderOp::Text(wrapped_lines) => {
                        let lines: Vec<Line> =
                            wrapped_lines.iter().map(|w| w.line.clone()).collect();

                        // Manual slicing to avoid scrolling artifacts
                        let visible_lines: Vec<Line> = lines
                            .into_iter()
                            .skip(internal_offset as usize)
                            .take(visible_height as usize)
                            .collect();

                        let p = Paragraph::new(visible_lines);
                        f.render_widget(p, rect);

                        // Calculate Link Hits
                        let mut links_guard = app.link_regions.lock().unwrap();
                        for (i, w_line) in wrapped_lines.iter().enumerate() {
                            let idx = i as u16;
                            if idx >= internal_offset && idx < internal_offset + visible_height {
                                let screen_y = rect.y + (idx - internal_offset);
                                for (x, w, url) in &w_line.links {
                                    let link_rect = Rect {
                                        x: rect.x + x,
                                        y: screen_y,
                                        width: *w,
                                        height: 1,
                                    };
                                    links_guard.push((link_rect, url.clone()));
                                }
                            }
                        }
                    }
                    RenderOp::Image(id, alt) => {
                        let state = {
                            let guard = app.images.lock().unwrap();
                            guard.get(&id).cloned()
                        };

                        match state {
                            Some(ImageState::Loaded(protocol, _, _)) => {
                                let widget = ratatui_image::Image::new(&protocol);
                                f.render_widget(widget, rect);
                            }
                            Some(ImageState::Failed) => {
                                let p = Paragraph::new(Line::from(vec![
                                    Span::raw("["),
                                    Span::styled(&alt, Style::default().fg(Color::Red)),
                                    Span::raw("] -> "),
                                    Span::styled(&id, Style::default().fg(Color::DarkGray)),
                                    Span::raw(" (not found)"),
                                ]));
                                f.render_widget(p, rect);
                            }
                            None => {
                                const SPINNER: &[&str] =
                                    &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
                                let frame_idx = (app.tick as usize) % SPINNER.len();
                                let text = format!("{} Loading image...", SPINNER[frame_idx]);

                                let p = Paragraph::new(Line::from(vec![Span::styled(
                                    text,
                                    Style::default().fg(Color::Yellow),
                                )]))
                                .block(
                                    Block::default()
                                        .borders(Borders::ALL)
                                        .style(Style::default().fg(Color::DarkGray)),
                                );
                                f.render_widget(p, rect);
                            }
                        }
                    }
                    RenderOp::Table(layout) => {
                        // 1. Filter rows based on internal_offset
                        // We need to calculate which rows are actually visible.
                        // internal_offset is the number of lines hidden at the top of this Table op.

                        let mut rows_to_render = Vec::new();
                        let mut current_row_y_rel = 0; // Relative Y inside the table
                        let mut header_visible = true;

                        // Handle header visibility and offset
                        if let Some(h_layout) = &layout.header {
                            // If we scrolled past the header
                            if internal_offset >= h_layout.height {
                                header_visible = false;
                                current_row_y_rel += h_layout.height;
                            } else {
                                // Header is partially visible or fully visible.
                                // If partial, we can't easily clip it properly without the same logic as body rows,
                                // but headers are usually single line.
                                // If we wanted to clip header:
                                // skip_lines = internal_offset
                                // But let's assume header is always shown fully if any part is visible
                                // or effectively it's pinned?
                                // Actually, standard scrolling behavior: header scrolls off.
                                // If internal_offset > 0, we are scrolling the table content up.
                                // So the header SHOULD be clipped.
                                // But Ratatui Table header is special, it's always at the top of the table widget.
                                // If we render the table widget starting at Y=0 relative to the screen rect...
                                // And we provide a Header...
                                // The Header will be at the top.
                                // If internal_offset > 0, that means we scrolled down.
                                // The header should have disappeared if internal_offset > header_height.
                                // If internal_offset < header_height, we should show partial header?
                                // Most TUI apps just hide the header once it's scrolled out.
                                // We'll keep the current logic: show fully if not fully hidden.
                                current_row_y_rel += h_layout.height;
                            }
                        }

                        // Collect visible body rows
                        for r_layout in &layout.rows {
                            if current_row_y_rel + r_layout.height <= internal_offset {
                                // Row is fully hidden above
                                current_row_y_rel += r_layout.height;
                                continue;
                            }

                            // Calculate if we need to clip the top of this row (partial scroll)
                            let skip_lines = if current_row_y_rel < internal_offset {
                                internal_offset - current_row_y_rel
                            } else {
                                0
                            };

                            let visible_row_height = r_layout.height.saturating_sub(skip_lines);

                            if visible_row_height == 0 {
                                // Should imply it was fully hidden, but safety check
                                current_row_y_rel += r_layout.height;
                                continue;
                            }

                            // Prepare cells with clipped content
                            let cells: Vec<ratatui::text::Text> = r_layout
                                .cells
                                .iter()
                                .map(|w_lines| {
                                    let lines: Vec<Line> = w_lines
                                        .iter()
                                        .skip(skip_lines as usize)
                                        .map(|wl| wl.line.clone())
                                        .collect();
                                    ratatui::text::Text::from(lines)
                                })
                                .collect();

                            rows_to_render.push(Row::new(cells).height(visible_row_height));
                            current_row_y_rel += r_layout.height;
                        }

                        let mut table = Table::new(rows_to_render, &layout.widths)
                            // Clean column spacing
                            .column_spacing(1);

                        // 2. Add Header if visible
                        // And fix the styling to match the user's request:
                        // "Key | Action" style with a line under header.
                        // We use a bottom border for the header row + column spacing acts as divider visually.
                        if header_visible {
                            if let Some(h_layout) = &layout.header {
                                // If we have a partial header scroll (internal_offset < header_height),
                                // we should ideally clip the header too.
                                // But since headers are usually 1 line, this is rare.
                                // If it is multi-line, we might show full header for now or it snaps.
                                // We'll stick to showing it if visible.

                                let header_cells: Vec<ratatui::text::Text> = h_layout
                                    .cells
                                    .iter()
                                    .map(|w_lines| {
                                        let lines: Vec<Line> =
                                            w_lines.iter().map(|wl| wl.line.clone()).collect();
                                        ratatui::text::Text::from(lines)
                                    })
                                    .collect();

                                let header_row = Row::new(header_cells)
                                    .height(h_layout.height)
                                    // Style: White, Bold, NO background
                                    .style(
                                        Style::default()
                                            .fg(Color::White)
                                            .add_modifier(Modifier::BOLD),
                                    );

                                table = table.header(header_row);
                            }
                        }

                        f.render_widget(table, rect);
                    }
                }
            }
        }

        current_y += op_height;
    }
}

enum RenderOp {
    Text(Vec<WrappedLine>),
    Image(String, String), // Url, Alt
    Table(TableLayout),
}

struct TableLayout {
    header: Option<RowLayout>,
    rows: Vec<RowLayout>,
    widths: Vec<Constraint>,
    total_height: u16,
}

struct RowLayout {
    cells: Vec<Vec<WrappedLine>>,
    height: u16,
}

struct TableData {
    headers: Vec<Vec<(Span<'static>, Option<String>)>>,
    rows: Vec<Vec<Vec<(Span<'static>, Option<String>)>>>,
    alignments: Vec<kmd_core::ir::Alignment>,
}

#[derive(Clone)]
struct WrappedLine {
    line: Line<'static>,
    links: Vec<(u16, u16, String)>, // x, width, url
}

fn calculate_op_height(op: &RenderOp, app: &App, width: u16) -> u16 {
    match op {
        RenderOp::Text(wrapped_lines) => wrapped_lines.len() as u16,
        RenderOp::Table(layout) => layout.total_height,
        RenderOp::Image(id, _) => {
            let state = {
                let guard = app.images.lock().unwrap();
                guard.get(id).cloned()
            };
            match state {
                Some(ImageState::Failed) => 1,
                None => 3, // Loading spinner height
                Some(ImageState::Loaded(_, w, h)) => {
                    let content_width = width as f64;
                    if content_width > 0.0 && w > 0 {
                        // Determine font size for accurate aspect ratio calculation
                        let (mut font_width, mut font_height) = if let Some(picker) = &app.picker {
                            picker.font_size()
                        } else {
                            (0, 0)
                        };

                        // Fallback if detection failed or returned zeros
                        if font_width == 0 || font_height == 0 {
                            font_width = 10;
                            font_height = 20; // Standard terminal font size
                        }

                        // 1. Simulate the resize logic from app.rs (max 800x600)
                        // We shouldn't reserve space for the full resolution if we are going to downscale it.
                        let max_w = 800.0;
                        let max_h = 600.0;
                        let scale = (max_w / w as f64).min(max_h / h as f64).min(1.0);

                        let display_w = w as f64 * scale;
                        let display_h = h as f64 * scale;

                        // 2. Calculate columns needed for the displayed image width
                        let image_cols = (display_w / font_width as f64).ceil();

                        // 3. Constrain by available content area width
                        let render_cols = image_cols.min(content_width);

                        // 4. Calculate height
                        // Aspect ratio should be based on the display dimensions (same as original aspect ratio)
                        let aspect_ratio = display_w / display_h;
                        let font_ratio = font_width as f64 / font_height as f64;

                        let target_height = render_cols * font_ratio / aspect_ratio;

                        // Clamp height: at least 1 line, max 25 lines.
                        // Use floor() to be conservative and avoid empty space below image.
                        target_height.floor().max(1.0).min(25.0) as u16
                    } else {
                        15
                    }
                }
            }
        }
    }
}

fn flatten_document(app: &App, width: u16) -> Vec<RenderOp> {
    fn flatten_items(
        items: Vec<RenderItem>,
        ops: &mut Vec<RenderOp>,
        current_rich_lines: &mut Vec<Vec<(Span<'static>, Option<String>)>>,
        width: u16,
    ) {
        // Helper to flush existing text lines
        fn flush(
            ops: &mut Vec<RenderOp>,
            lines: &mut Vec<Vec<(Span<'static>, Option<String>)>>,
            width: u16,
        ) {
            if !lines.is_empty() {
                let wrapped = wrap_text(std::mem::take(lines), width);
                ops.push(RenderOp::Text(wrapped));
            }
        }

        for item in items {
            match item {
                RenderItem::RichLine(l) => current_rich_lines.push(l),
                RenderItem::Image(url, alt) => {
                    flush(ops, current_rich_lines, width);
                    ops.push(RenderOp::Image(url, alt));
                }
                RenderItem::Table(data) => {
                    flush(ops, current_rich_lines, width);

                    let num_cols = data.headers.len().max(if data.rows.is_empty() {
                        0
                    } else {
                        data.rows[0].len()
                    });
                    if num_cols == 0 {
                        continue;
                    }

                    // Simple equal width
                    let widths = vec![Constraint::Ratio(1, num_cols as u32); num_cols];

                    // Column spacing is 1 char by default in Ratatui Table
                    let total_border_width = num_cols.saturating_sub(1) as u16;
                    let available_width = width.saturating_sub(total_border_width);
                    let col_width = if num_cols > 0 {
                        available_width / (num_cols as u16)
                    } else {
                        0
                    };

                    let mut total_height = 0;

                    let header_layout = if !data.headers.is_empty() {
                        let mut cells = Vec::new();
                        let mut max_h = 1;
                        for cell_inlines in &data.headers {
                            let wrapped = wrap_text(vec![cell_inlines.clone()], col_width);
                            let h = wrapped.len() as u16;
                            if h > max_h {
                                max_h = h;
                            }
                            cells.push(wrapped);
                        }
                        total_height += max_h + 1; // Content + separator
                        Some(RowLayout {
                            cells,
                            height: max_h,
                        })
                    } else {
                        None
                    };

                    let mut row_layouts = Vec::new();

                    // Add a spacer row if there is a header
                    if data.headers.len() > 0 {
                        // Create a spacer row layout
                        // We need empty cells matching column count
                        let spacer_cells = vec![
                            vec![WrappedLine {
                                line: Line::from(Span::styled(
                                    "─".repeat(col_width as usize),
                                    Style::default().fg(Color::DarkGray) // Generic border color
                                )),
                                links: vec![]
                            }];
                            num_cols
                        ];
                        row_layouts.push(RowLayout {
                            cells: spacer_cells,
                            height: 1,
                        });
                        total_height += 1;
                    }

                    for row in data.rows {
                        let mut cells = Vec::new();
                        let mut max_h = 1;
                        for cell_inlines in row {
                            let wrapped = wrap_text(vec![cell_inlines], col_width);
                            let h = wrapped.len() as u16;
                            if h > max_h {
                                max_h = h;
                            }
                            cells.push(wrapped);
                        }
                        total_height += max_h;
                        row_layouts.push(RowLayout {
                            cells,
                            height: max_h,
                        });
                    }

                    ops.push(RenderOp::Table(TableLayout {
                        header: header_layout,
                        rows: row_layouts,
                        widths,
                        total_height,
                    }));
                }
                RenderItem::BlockQuote(inner_items) => {
                    flush(ops, current_rich_lines, width);
                    // Quote logic:
                    // 1. We process inner items with a slightly reduced width (to account for the border)
                    // 2. We take the resulting ops and wrap them or modify them to add the border
                    let quote_prefix_width = 2; // "▎ "
                    let inner_width = width.saturating_sub(quote_prefix_width);

                    let mut inner_ops = Vec::new();
                    let mut inner_rich_lines = Vec::new();

                    flatten_items(
                        inner_items,
                        &mut inner_ops,
                        &mut inner_rich_lines,
                        inner_width,
                    );

                    // Flush any remaining lines from inner recursion
                    flush(&mut inner_ops, &mut inner_rich_lines, inner_width);

                    // Post-process inner ops to add the quote marker
                    for op in inner_ops {
                        match op {
                            RenderOp::Text(wrapped_lines) => {
                                let mut new_wrapped = Vec::new();
                                for w_line in wrapped_lines {
                                    let mut spans = vec![Span::styled(
                                        "▎ ",
                                        Style::default().fg(Color::DarkGray),
                                    )];
                                    spans.extend(w_line.line.spans);

                                    // Shift links
                                    let new_links: Vec<_> = w_line
                                        .links
                                        .into_iter()
                                        .map(|(x, w, url)| (x + quote_prefix_width, w, url))
                                        .collect();

                                    new_wrapped.push(WrappedLine {
                                        line: Line::from(spans),
                                        links: new_links,
                                    });
                                }
                                ops.push(RenderOp::Text(new_wrapped));
                            }
                            // For other ops (Image, Table), we can't easily add the side border
                            // because they are separate widgets.
                            // We might just indent them or accept they break the quote line visually
                            // (or wrap them in a Layout if we could, but RenderOp is flat).
                            // A simple hack is to just push them as is for now, or maybe add a Text op with just "▎ " alongside?
                            // But RenderOp logic doesn't support side-by-side.
                            // For now, we just pass them through. This limits quotes to text primarily.
                            other => ops.push(other),
                        }
                    }
                }
            }
        }
    }

    let mut ops = Vec::new();
    let mut current_rich_lines = Vec::new();

    for element in &app.document.elements {
        let block_items = render_block_to_structure(element, 0);
        flatten_items(block_items, &mut ops, &mut current_rich_lines, width);
        // Spacing
        current_rich_lines.push(vec![(Span::raw(""), None)]);
    }

    // Final flush
    if !current_rich_lines.is_empty() {
        let wrapped = wrap_text(std::mem::take(&mut current_rich_lines), width);
        ops.push(RenderOp::Text(wrapped));
    }

    ops
}

enum RenderItem {
    RichLine(Vec<(Span<'static>, Option<String>)>),
    Image(String, String),
    Table(TableData),
    BlockQuote(Vec<RenderItem>),
}

fn wrap_text(lines: Vec<Vec<(Span<'static>, Option<String>)>>, max_width: u16) -> Vec<WrappedLine> {
    let mut wrapped_lines = Vec::new();

    for rich_line in lines {
        // Simple wrapping algorithm that also respects newlines in text
        let mut current_line_spans = Vec::new();
        let mut current_links = Vec::new();
        let mut current_width = 0;

        // If the line is purely empty (spacing), preserve it
        if rich_line.len() == 1 && rich_line[0].0.content.is_empty() {
            wrapped_lines.push(WrappedLine {
                line: Line::default(),
                links: Vec::new(),
            });
            continue;
        }

        for (span, url_opt) in rich_line {
            let content = span.content.clone();
            let style = span.style;

            // Handle explicit newlines in the source text
            // "foo\nbar" -> ["foo", "\n", "bar"] effectively
            // We split by newline first
            let lines_in_span: Vec<&str> = content.split('\n').collect();

            for (i, line_segment) in lines_in_span.iter().enumerate() {
                if i > 0 {
                    // Force a new line for every newline split
                    wrapped_lines.push(WrappedLine {
                        line: Line::from(std::mem::take(&mut current_line_spans)),
                        links: std::mem::take(&mut current_links),
                    });
                    current_width = 0;
                }

                if line_segment.is_empty() {
                    continue;
                }

                // Now wrap the segment by spaces
                let words: Vec<&str> = line_segment.split_inclusive(' ').collect();

                for word in words {
                    let word_span = Span::styled(word.to_string(), style);
                    let word_width = word_span.width() as u16;

                    if current_width + word_width > max_width && current_width > 0 {
                        // Flush current line
                        wrapped_lines.push(WrappedLine {
                            line: Line::from(std::mem::take(&mut current_line_spans)),
                            links: std::mem::take(&mut current_links),
                        });
                        current_width = 0;
                    }

                    if let Some(url) = &url_opt {
                        current_links.push((current_width, word_width, url.clone()));
                    }
                    current_line_spans.push(word_span);
                    current_width += word_width;
                }
            }
        }

        // Flush remaining
        if !current_line_spans.is_empty() {
            wrapped_lines.push(WrappedLine {
                line: Line::from(current_line_spans),
                links: current_links,
            });
        }
    }

    wrapped_lines
}

fn render_block_to_structure(block: &BlockElement, depth: usize) -> Vec<RenderItem> {
    match block {
        BlockElement::Paragraph(inlines) => {
            let mut items = Vec::new();
            let mut current_rich_spans = Vec::new();

            for inline in inlines {
                match inline {
                    InlineElement::Image { url, alt } => {
                        if !current_rich_spans.is_empty() {
                            items.push(RenderItem::RichLine(std::mem::take(
                                &mut current_rich_spans,
                            )));
                        }
                        items.push(RenderItem::Image(url.clone(), alt.clone()));
                    }
                    _ => {
                        current_rich_spans.extend(render_inline(inline));
                    }
                }
            }
            if !current_rich_spans.is_empty() {
                items.push(RenderItem::RichLine(current_rich_spans));
            }
            items
        }
        BlockElement::Table {
            headers,
            rows,
            alignments,
        } => {
            let rendered_headers: Vec<_> = headers
                .iter()
                .map(|cell| render_inlines_rich(cell))
                .collect();
            let rendered_rows: Vec<_> = rows
                .iter()
                .map(|row| row.iter().map(|cell| render_inlines_rich(cell)).collect())
                .collect();

            vec![RenderItem::Table(TableData {
                headers: rendered_headers,
                rows: rendered_rows,
                alignments: alignments.clone(),
            })]
        }
        BlockElement::BlockQuote(inner_blocks) => {
            let mut items = Vec::new();
            for block in inner_blocks {
                let inner_items = render_block_to_structure(block, depth + 1);
                items.extend(inner_items);
            }
            vec![RenderItem::BlockQuote(items)]
        }
        _ => {
            let lines = render_block_legacy(block, depth);
            lines.into_iter().map(RenderItem::RichLine).collect()
        }
    }
}

fn render_block_legacy(
    block: &BlockElement,
    depth: usize,
) -> Vec<Vec<(Span<'static>, Option<String>)>> {
    match block {
        BlockElement::Paragraph(inlines) => {
            let spans = render_inlines_rich(inlines);
            vec![spans]
        }
        BlockElement::Heading { level, content } => {
            let mut spans = render_inlines_rich(content);
            let prefix = "#".repeat(*level as usize);
            spans.insert(
                0,
                (
                    Span::styled(format!("{} ", prefix), Style::default().fg(Color::Blue)),
                    None,
                ),
            );

            let style = match level {
                1 => Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
                2 => Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
                _ => Style::default().add_modifier(Modifier::BOLD),
            };

            for (span, _) in &mut spans {
                *span = span.clone().patch_style(style);
            }
            vec![spans]
        }
        BlockElement::CodeBlock { lang, code } => {
            let mut lines = Vec::new();
            let header = if let Some(l) = lang {
                format!("```{}", l)
            } else {
                "```".to_string()
            };
            lines.push(vec![(
                Span::styled(header, Style::default().fg(Color::DarkGray)),
                None,
            )]);

            let ps = get_syntax_set();
            let ts = get_theme_set();
            let syntax = lang
                .as_ref()
                .and_then(|l| ps.find_syntax_by_token(l))
                .unwrap_or_else(|| ps.find_syntax_plain_text());
            let theme = &ts
                .themes
                .get("base16-ocean.dark")
                .unwrap_or_else(|| ts.themes.values().next().unwrap());
            let mut h = HighlightLines::new(syntax, theme);

            for line in LinesWithEndings::from(code) {
                let ranges: Vec<(syntect::highlighting::Style, &str)> =
                    h.highlight_line(line, ps).unwrap_or_default();
                let mut spans = Vec::new();
                for (style, text) in ranges {
                    let fg = style.foreground;
                    let rat_color = Color::Rgb(fg.r, fg.g, fg.b);
                    spans.push((
                        Span::styled(
                            text.to_string(),
                            Style::default().fg(rat_color).bg(Color::Rgb(30, 30, 30)),
                        ),
                        None,
                    ));
                }
                lines.push(spans);
            }

            lines.push(vec![(
                Span::styled("```", Style::default().fg(Color::DarkGray)),
                None,
            )]);
            lines
        }
        BlockElement::List { ordered, items } => {
            let mut lines = Vec::new();
            for (i, item_blocks) in items.iter().enumerate() {
                let marker = if *ordered {
                    format!("{}. ", i + 1)
                } else {
                    "• ".to_string()
                };

                let marker_span = Span::styled(marker.clone(), Style::default().fg(Color::Yellow));
                let marker_width = Line::from(vec![marker_span.clone()]).width();
                let indent_str = " ".repeat(marker_width);

                for (block_idx, block) in item_blocks.iter().enumerate() {
                    let mut block_lines = render_block_legacy(block, depth + 1);
                    if block_lines.is_empty() {
                        continue;
                    }

                    if block_idx == 0 {
                        // First line of the first block gets the marker
                        let first_line = block_lines.remove(0);
                        let mut spans = vec![(marker_span.clone(), None)];
                        spans.extend(first_line);
                        lines.push(spans);
                    }

                    for line in block_lines {
                        let mut spans = vec![(Span::raw(indent_str.clone()), None)];
                        spans.extend(line);
                        lines.push(spans);
                    }
                }
            }
            lines
        }
        BlockElement::BlockQuote(inner_blocks) => {
            let mut lines = Vec::new();
            for block in inner_blocks {
                let block_lines = render_block_legacy(block, depth + 1);
                for line in block_lines {
                    let mut spans = vec![(
                        Span::styled("▎ ", Style::default().fg(Color::DarkGray)),
                        None,
                    )];
                    spans.extend(line);
                    lines.push(spans);
                }
            }
            lines
        }
        _ => vec![vec![(
            Span::raw("Block not fully ported to legacy fallback"),
            None,
        )]],
    }
}

fn render_inlines_rich(inlines: &[InlineElement]) -> Vec<(Span<'static>, Option<String>)> {
    let mut spans = Vec::new();
    for inline in inlines {
        spans.extend(render_inline(inline));
    }
    spans
}

fn render_inline(inline: &InlineElement) -> Vec<(Span<'static>, Option<String>)> {
    match inline {
        InlineElement::Text(t) => vec![(Span::raw(t.clone()), None)],
        InlineElement::Bold(inner) => {
            let mut spans = render_inlines_rich(inner);
            for (s, _) in &mut spans {
                *s = s.clone().patch_style(
                    Style::default()
                        .add_modifier(Modifier::BOLD)
                        .fg(Color::White),
                );
            }
            spans
        }
        InlineElement::Italic(inner) => {
            let mut spans = render_inlines_rich(inner);
            for (s, _) in &mut spans {
                *s = s
                    .clone()
                    .patch_style(Style::default().add_modifier(Modifier::ITALIC));
            }
            spans
        }
        InlineElement::Code(c) => vec![(
            Span::styled(
                format!(" {} ", c),
                Style::default()
                    .bg(Color::Rgb(60, 60, 60))
                    .fg(Color::LightYellow),
            ),
            None,
        )],
        InlineElement::Link { text, url } => {
            let mut spans = render_inlines_rich(text);
            for (s, link) in &mut spans {
                *s = s.clone().patch_style(
                    Style::default()
                        .fg(Color::Blue)
                        .add_modifier(Modifier::UNDERLINED),
                );
                *link = Some(url.clone());
            }
            spans
        }
        InlineElement::Image { alt, url } => {
            vec![
                (Span::raw("["), None),
                (
                    Span::styled(alt.clone(), Style::default().fg(Color::DarkGray)),
                    None,
                ),
                (Span::raw("] -> "), None),
                (
                    Span::styled(url.clone(), Style::default().fg(Color::Blue)),
                    None,
                ),
            ]
        }
    }
}
