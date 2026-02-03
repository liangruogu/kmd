use crate::ir::{Alignment, BlockElement, InlineElement, KmdDocument};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

pub fn compile(markdown: &str) -> KmdDocument {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_TABLES);

    let parser = Parser::new_ext(markdown, options);
    let mut document = KmdDocument::default();

    // We need a stack to handle nested structures.
    // However, since we have strict separation between Block and Inline contexts in our IR,
    // we might need to track what we are currently building.

    // For simplicity in this first pass, let's collect top-level blocks.
    // A proper implementation would use a stack of builders.

    let mut stack: Vec<Container> = vec![Container::Root(vec![])];

    for event in parser {
        match event {
            Event::Start(tag) => {
                // If we are starting a block element, we must close any implicit paragraph first.
                // However, we don't track "implicit" vs "explicit" easily.
                // But a block inside a ListItem usually means the ListItem contains blocks.
                // If there was an open paragraph (implicit or not), and we see a new Block,
                // we should close the paragraph if the new block is NOT an inline-containing one?
                // Actually, pulldown-cmark handles hierarchy.
                // If we receive Start(Block), and top is Paragraph, it means paragraph ended?
                // No, pulldown-cmark would send End(Paragraph) first usually.
                // EXCEPT if we created the Paragraph implicitly.

                // Let's check if the stack top is Paragraph and we are starting a Block.
                // But `Tag` doesn't easily tell us if it's block or inline.
                // Let's match specific block tags.
                match &tag {
                    Tag::Paragraph
                    | Tag::Heading { .. }
                    | Tag::BlockQuote(_)
                    | Tag::CodeBlock(_)
                    | Tag::List(_)
                    | Tag::Item
                    | Tag::Table(_)
                    | Tag::TableHead
                    | Tag::TableRow
                    | Tag::TableCell => {
                        if let Some(Container::Inline(_, Context::Paragraph)) = stack.last() {
                            // If the parent is ListItem or BlockQuote, close the paragraph.
                            if stack.len() >= 2 {
                                if let Some(Container::Block(_, ctx)) = stack.get(stack.len() - 2) {
                                    if matches!(ctx, Context::ListItem | Context::BlockQuote) {
                                        close_node(&mut stack);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }

                match tag {
                    Tag::Paragraph => {
                        stack.push(Container::Inline(vec![], Context::Paragraph));
                    }
                    Tag::Heading { level, .. } => {
                        stack.push(Container::Inline(vec![], Context::Heading(level)));
                    }
                    Tag::BlockQuote(_) => {
                        stack.push(Container::Block(vec![], Context::BlockQuote));
                    }
                    Tag::CodeBlock(kind) => {
                        let lang = match kind {
                            pulldown_cmark::CodeBlockKind::Fenced(l) => Some(l.to_string()),
                            pulldown_cmark::CodeBlockKind::Indented => None,
                        };
                        stack.push(Container::TextBuffer(
                            String::new(),
                            Context::CodeBlock(lang),
                        ));
                    }
                    Tag::List(ordered) => {
                        stack.push(Container::ListItems(vec![], ordered.is_some()));
                    }
                    Tag::Item => {
                        stack.push(Container::Block(vec![], Context::ListItem));
                    }
                    Tag::Table(alignments) => {
                        let aligns = alignments
                            .into_iter()
                            .map(|a| match a {
                                pulldown_cmark::Alignment::None => Alignment::None,
                                pulldown_cmark::Alignment::Left => Alignment::Left,
                                pulldown_cmark::Alignment::Center => Alignment::Center,
                                pulldown_cmark::Alignment::Right => Alignment::Right,
                            })
                            .collect();
                        stack.push(Container::TableBuilder {
                            headers: vec![],
                            rows: vec![],
                            alignments: aligns,
                            in_head: false,
                        });
                    }
                    Tag::TableHead => {
                        if let Some(Container::TableBuilder { in_head, .. }) = stack.last_mut() {
                            *in_head = true;
                        }
                    }
                    Tag::TableRow => {
                        stack.push(Container::TableRow(vec![]));
                    }
                    Tag::TableCell => {
                        stack.push(Container::Inline(vec![], Context::TableCell));
                    }
                    Tag::Strong => {
                        check_implicit_paragraph(&mut stack);
                        stack.push(Container::Inline(vec![], Context::Bold));
                    }
                    Tag::Emphasis => {
                        check_implicit_paragraph(&mut stack);
                        stack.push(Container::Inline(vec![], Context::Italic));
                    }
                    Tag::Link { dest_url, .. } => {
                        check_implicit_paragraph(&mut stack);
                        stack.push(Container::Inline(
                            vec![],
                            Context::Link(dest_url.to_string()),
                        ));
                    }
                    Tag::Image { dest_url, .. } => {
                        check_implicit_paragraph(&mut stack);
                        stack.push(Container::Inline(
                            vec![],
                            Context::Image(dest_url.to_string()),
                        ));
                    }
                    _ => {} // Ignore others for now
                }
            }
            Event::Text(text) => {
                append_text(&mut stack, text.to_string());
            }
            Event::Code(text) => {
                append_inline(&mut stack, InlineElement::Code(text.to_string()));
            }
            Event::End(tag) => match tag {
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::BlockQuote(_)
                | TagEnd::CodeBlock
                | TagEnd::List(_)
                | TagEnd::Item
                | TagEnd::Table
                | TagEnd::TableRow
                | TagEnd::TableCell
                | TagEnd::Strong
                | TagEnd::Emphasis
                | TagEnd::Link
                | TagEnd::Image => {
                    // Check if we need to close an implicit paragraph first
                    // e.g. End(Item) called, but we have Paragraph on top
                    if matches!(
                        tag,
                        TagEnd::Item | TagEnd::BlockQuote(_) | TagEnd::TableCell
                    ) {
                        if let Some(Container::Inline(_, Context::Paragraph)) = stack.last() {
                            close_node(&mut stack);
                        }
                    }
                    close_node(&mut stack);
                }
                TagEnd::TableHead => {
                    if let Some(Container::TableBuilder { in_head, .. }) = stack.last_mut() {
                        *in_head = false;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    if let Some(Container::Root(elements)) = stack.pop() {
        document.elements = elements;
    }

    document
}

enum Context {
    Paragraph,
    Heading(HeadingLevel),
    BlockQuote,
    CodeBlock(Option<String>),
    ListItem,
    Bold,
    Italic,
    Link(String),
    Image(String), // URL
    TableCell,
}

enum Container {
    Root(Vec<BlockElement>),
    Block(Vec<BlockElement>, Context),
    ListItems(Vec<Vec<BlockElement>>, bool), // items, ordered
    Inline(Vec<InlineElement>, Context),
    TextBuffer(String, Context), // For code blocks
    TableBuilder {
        headers: Vec<Vec<InlineElement>>,
        rows: Vec<Vec<Vec<InlineElement>>>,
        alignments: Vec<Alignment>,
        in_head: bool,
    },
    TableRow(Vec<Vec<InlineElement>>),
}

fn check_implicit_paragraph(stack: &mut Vec<Container>) {
    if let Some(Container::Block(_, ctx)) = stack.last() {
        if matches!(ctx, Context::ListItem | Context::BlockQuote) {
            stack.push(Container::Inline(vec![], Context::Paragraph));
        }
    }
}

fn append_text(stack: &mut Vec<Container>, text: String) {
    check_implicit_paragraph(stack);
    match stack.last_mut() {
        Some(Container::Inline(elements, _)) => {
            elements.push(InlineElement::Text(text));
        }
        Some(Container::TextBuffer(buffer, _)) => {
            buffer.push_str(&text);
        }
        _ => {}
    }
}

fn append_inline(stack: &mut Vec<Container>, element: InlineElement) {
    check_implicit_paragraph(stack);
    match stack.last_mut() {
        Some(Container::Inline(elements, _)) => {
            elements.push(element);
        }
        _ => {}
    }
}

fn close_node(stack: &mut Vec<Container>) {
    if stack.len() <= 1 {
        return;
    } // Don't pop root

    let finished = stack.pop().unwrap();
    let target = stack.last_mut().unwrap();

    match (target, finished) {
        (Container::Root(blocks), Container::Inline(inlines, Context::Paragraph)) => {
            blocks.push(BlockElement::Paragraph(inlines));
        }
        (Container::Root(blocks), Container::Inline(inlines, Context::Heading(level))) => {
            // Convert pulldown HeadingLevel to u8
            let lvl = match level {
                HeadingLevel::H1 => 1,
                HeadingLevel::H2 => 2,
                HeadingLevel::H3 => 3,
                HeadingLevel::H4 => 4,
                HeadingLevel::H5 => 5,
                HeadingLevel::H6 => 6,
            };
            blocks.push(BlockElement::Heading {
                level: lvl,
                content: inlines,
            });
        }
        (Container::Root(blocks), Container::TextBuffer(text, Context::CodeBlock(lang))) => {
            blocks.push(BlockElement::CodeBlock { lang, code: text });
        }
        (Container::Root(blocks), Container::ListItems(items, ordered)) => {
            blocks.push(BlockElement::List { ordered, items });
        }
        (
            Container::Root(blocks),
            Container::TableBuilder {
                headers,
                rows,
                alignments,
                ..
            },
        ) => {
            blocks.push(BlockElement::Table {
                headers,
                rows,
                alignments,
            });
        }

        (Container::Root(blocks), Container::Block(inner, Context::BlockQuote)) => {
            blocks.push(BlockElement::BlockQuote(inner));
        }
        (Container::Block(blocks, _), Container::Block(inner, Context::BlockQuote)) => {
            blocks.push(BlockElement::BlockQuote(inner));
        }

        // Handling nested Blocks (e.g., inside BlockQuote or ListItem)
        (Container::Block(blocks, _), Container::Inline(inlines, Context::Paragraph)) => {
            blocks.push(BlockElement::Paragraph(inlines));
        }
        (Container::Block(blocks, _), Container::ListItems(items, ordered)) => {
            blocks.push(BlockElement::List { ordered, items });
        }
        (
            Container::Block(blocks, _),
            Container::TableBuilder {
                headers,
                rows,
                alignments,
                ..
            },
        ) => {
            blocks.push(BlockElement::Table {
                headers,
                rows,
                alignments,
            });
        }

        // Handling List Items adding to List
        (Container::ListItems(items, _), Container::Block(blocks, Context::ListItem)) => {
            items.push(blocks);
        }

        // Table logic
        (
            Container::TableBuilder {
                headers,
                rows,
                in_head,
                ..
            },
            Container::TableRow(cells),
        ) => {
            if *in_head {
                *headers = cells;
            } else {
                rows.push(cells);
            }
        }
        (Container::TableRow(cells), Container::Inline(inlines, Context::TableCell)) => {
            cells.push(inlines);
        }

        // Handling Inlines inside Inlines
        (Container::Inline(parent_inlines, _), Container::Inline(child_inlines, Context::Bold)) => {
            parent_inlines.push(InlineElement::Bold(child_inlines));
        }
        (
            Container::Inline(parent_inlines, _),
            Container::Inline(child_inlines, Context::Italic),
        ) => {
            parent_inlines.push(InlineElement::Italic(child_inlines));
        }
        (
            Container::Inline(parent_inlines, _),
            Container::Inline(child_inlines, Context::Link(url)),
        ) => {
            parent_inlines.push(InlineElement::Link {
                text: child_inlines,
                url,
            });
        }
        (
            Container::Inline(parent_inlines, _),
            Container::Inline(child_inlines, Context::Image(url)),
        ) => {
            // Flatten child inlines to plain text for alt
            let alt = flatten_inlines_to_text(&child_inlines);
            parent_inlines.push(InlineElement::Image { alt, url });
        }

        _ => {
            // Mismatch or unhandled nesting
        }
    }
}

fn flatten_inlines_to_text(inlines: &[InlineElement]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            InlineElement::Text(t) | InlineElement::Code(t) => text.push_str(t),
            InlineElement::Bold(inner)
            | InlineElement::Italic(inner)
            | InlineElement::Link { text: inner, .. } => {
                text.push_str(&flatten_inlines_to_text(inner));
            }
            InlineElement::Image { alt, .. } => text.push_str(alt),
        }
    }
    text
}
