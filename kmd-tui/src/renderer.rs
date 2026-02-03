use crate::app::{App, ImageState};
use kmd_core::ir::{BlockElement, InlineElement};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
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

pub fn render(f: &mut Frame, app: &App) {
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
    let ops = flatten_document(app, content_area.width);

    let mut current_y = 0u16;
    let scroll = app.scroll;
    let viewport_height = content_area.height;

    for op in ops {
        let op_height = match &op {
            RenderOp::Text(wrapped_lines) => wrapped_lines.len() as u16,
            RenderOp::Image(id, _) => {
                let state = {
                    let guard = app.images.lock().unwrap();
                    guard.get(id).cloned()
                };
                match state {
                    Some(ImageState::Failed) => 1,
                    None => 3, // Loading spinner height
                    Some(ImageState::Loaded(_, w, h)) => {
                        let width = content_area.width as f64;
                        if width > 0.0 && w > 0 {
                            // Determine font size for accurate aspect ratio calculation
                            let (mut font_width, mut font_height) =
                                if let Some(picker) = &app.picker {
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
                            let render_cols = image_cols.min(width);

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
        };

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
                        let p = Paragraph::new(lines).scroll((internal_offset, 0));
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
                }
            }
        }

        current_y += op_height;
    }
}

enum RenderOp {
    Text(Vec<WrappedLine>),
    Image(String, String), // Url, Alt
}

struct WrappedLine {
    line: Line<'static>,
    links: Vec<(u16, u16, String)>, // x, width, url
}

fn flatten_document(app: &App, width: u16) -> Vec<RenderOp> {
    let mut ops = Vec::new();
    let mut current_rich_lines = Vec::new();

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

    for element in &app.document.elements {
        let block_items = render_block_to_structure(element, 0);

        for item in block_items {
            match item {
                RenderItem::RichLine(l) => current_rich_lines.push(l),
                RenderItem::Image(url, alt) => {
                    flush(&mut ops, &mut current_rich_lines, width);
                    ops.push(RenderOp::Image(url, alt));
                }
            }
        }
        // Spacing
        current_rich_lines.push(vec![(Span::raw(""), None)]);
    }

    flush(&mut ops, &mut current_rich_lines, width);

    ops
}

enum RenderItem {
    RichLine(Vec<(Span<'static>, Option<String>)>),
    Image(String, String),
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
