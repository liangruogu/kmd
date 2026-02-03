use serde::{Deserialize, Serialize};

/// The root of a KMD Document.
///
/// A KMD Document represents the parsed structure of a Markdown file
/// in an implementation-agnostic Intermediate Representation (IR).
/// This structure is designed to be:
/// 1.  **Serializable**: Can be easily sent over wires or saved to disk (JSON/Bincode).
/// 2.  **Renderer-Agnostic**: Does not depend on TUI, HTML, or GUI concepts.
/// 3.  **Flat-ish**: Nested structures are allowed where logical (lists), but the top level is a sequence of blocks.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KmdDocument {
    /// The sequence of block-level elements that make up the document.
    pub elements: Vec<BlockElement>,
}

/// Block-level elements represent structural units of text.
/// These usually correspond to visual blocks that span the full width of a container
/// and are separated by vertical spacing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "content")] // Improves JSON readability
pub enum BlockElement {
    /// A section heading (e.g., `# Title` to `###### Subtitle`).
    Heading {
        /// The heading level (1-6).
        level: u8,
        /// The inline content of the heading.
        content: Vec<InlineElement>,
    },
    /// A standard paragraph of text.
    Paragraph(Vec<InlineElement>),
    /// A code block, optionally fenced with a language.
    CodeBlock {
        /// The programming language (e.g., "rust", "python"), if specified.
        lang: Option<String>,
        /// The raw code content.
        code: String,
    },
    /// A list of items (bulleted or numbered).
    List {
        /// True for ordered lists (1., 2.), False for unordered bullets (*, -).
        ordered: bool,
        /// A list of list-items. Each item is a sequence of blocks (usually just a Paragraph, but can be complex).
        items: Vec<Vec<BlockElement>>,
    },
    /// A quote block, often used for citations or important notes.
    /// Can contain nested blocks (paragraphs, lists, etc.).
    BlockQuote(Vec<BlockElement>),
    /// A horizontal rule / thematic break.
    ThematicBreak,
    /// A table with headers and rows.
    Table {
        headers: Vec<Vec<InlineElement>>,
        rows: Vec<Vec<Vec<InlineElement>>>,
        alignments: Vec<Alignment>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Alignment {
    None,
    Left,
    Center,
    Right,
}

/// Inline elements represent span-level content that flows within a block.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "content")]
pub enum InlineElement {
    /// Plain text content.
    Text(String),
    /// Bold/Strong text (e.g., `**foo**`).
    Bold(Vec<InlineElement>),
    /// Italic/Emphasis text (e.g., `*foo*`).
    Italic(Vec<InlineElement>),
    /// Inline code snippet (e.g., `` `code` ``).
    Code(String),
    /// A hyperlink.
    Link {
        /// The visible link text.
        text: Vec<InlineElement>,
        /// The destination URL.
        url: String,
    },
    /// An embedded image.
    Image {
        /// Alternate text description.
        alt: String,
        /// Source URL or path.
        url: String,
    },
}
