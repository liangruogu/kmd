# KMD Intermediate Representation (IR) Specification

## Overview

KMD uses a custom **Intermediate Representation (IR)** to decouple Markdown parsing from rendering. This design allows the application to support different parsers or rendering backends (CLI, TUI, GUI, Web) without changing the core data structure.

The IR is defined in `kmd-core` and is designed to be:

1.  **JSON-Serializable**: Uses `serde` for easy export/import.
2.  **Tree-Structured**: Represents the logical hierarchy of the document.
3.  **Strictly Typed**: Rust enums ensure valid states.

## Data Structure

### 1. `KmdDocument` (Root)

The entry point of any KMD document.

```rust
struct KmdDocument {
    elements: Vec<BlockElement>
}
```

### 2. `BlockElement`

Block elements are strictly vertical components. They cannot appear inside a paragraph.

| Variant | Description | Fields |
| :--- | :--- | :--- |
| **Heading** | Section titles | `level: u8` (1-6), `content: Vec<InlineElement>` |
| **Paragraph** | Standard text block | `content: Vec<InlineElement>` |
| **CodeBlock** | Preformatted code | `lang: Option<String>`, `code: String` |
| **List** | Bullet or Numbered lists | `ordered: bool`, `items: Vec<Vec<BlockElement>>` |
| **BlockQuote** | Indented quotes | `content: Vec<BlockElement>` (Supports nesting) |
| **ThematicBreak** | Horizontal rule | None |

### 3. `InlineElement`

Inline elements flow horizontally within a Block.

| Variant | Description | Fields |
| :--- | :--- | :--- |
| **Text** | Plain string | `String` |
| **Bold** | Strong emphasis | `content: Vec<InlineElement>` |
| **Italic** | Emphasis | `content: Vec<InlineElement>` |
| **Code** | Inline code snippet | `String` |
| **Link** | Hyperlink | `text: Vec<InlineElement>`, `url: String` |
| **Image** | Embedded media | `alt: String`, `url: String` |

## JSON Representation Example

The IR serializes to a readable JSON format. This allows other tools to generate KMD-compatible documents.

```json
{
  "elements": [
    {
      "type": "Heading",
      "content": {
        "level": 1,
        "content": [
          { "type": "Text", "content": "Hello KMD" }
        ]
      }
    },
    {
      "type": "Paragraph",
      "content": [
        { "type": "Text", "content": "This is " },
        { 
          "type": "Bold", 
          "content": [
            { "type": "Text", "content": "bold text" }
          ]
        },
        { "type": "Text", "content": "." }
      ]
    }
  ]
}
```

## Design Principles

1.  **Recursive Composition**: `Bold`, `Italic`, and `Link` can contain other inline elements. `BlockQuote` and `List` can contain other block elements.
2.  **Sanitized**: The IR is intended to be safe. Raw HTML from Markdown is typically stripped or escaped before reaching the IR (depending on parser settings).
3.  **Visual Abstraction**: The IR describes *what* the element is, not *how* to draw it. The renderer decides colors, fonts, and spacing.
