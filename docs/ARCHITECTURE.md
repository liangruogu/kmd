# KMD Architecture

KMD is built with a modular architecture to separate concerns, improve testability, and potentially support multiple frontends (e.g., TUI, GUI, or Web) in the future.

## 🏗️ High-Level Structure

The project is organized as a Cargo workspace with three primary crates:

1.  **`kmd-core`**: The brain. Handles parsing and data modeling.
2.  **`kmd-tui`**: The face. Handles rendering, input, and state management.
3.  **`kmd-cli`**: The entry point. Handles argument parsing and initialization.

```
kmd/
├── kmd-core/       # Domain logic & IR
├── kmd-tui/        # UI logic (Ratatui)
└── kmd-cli/        # Main executable
```

---

## 🧩 Components

### 1. `kmd-core`: Intermediate Representation (IR)

KMD does not render directly from the Markdown parser. Instead, it converts Markdown into a strictly typed **Intermediate Representation (IR)**.

*   **Goal**: Decoupling. We can swap the markdown parser (`pulldown-cmark`) or add new rendering backends without changing the other side.
*   **Structs**:
    *   `KmdDocument`: Root node.
    *   `BlockElement`: Paragraphs, Headings, Lists, CodeBlocks.
    *   `InlineElement`: Text, Bold, Links, Images.

### 2. `kmd-tui`: The Rendering Engine

This crate is the heavy lifter. It uses `ratatui` for TUI layout and rendering.

#### 🔄 The Rendering Pipeline

1.  **Input**: `KmdDocument` (from core).
2.  **Flattening**: The `flatten_document` function converts the hierarchical AST (Abstract Syntax Tree) into a linear list of `RenderOp`s.
    *   *Why?* Terminals are fundamentally linear grid buffers. Flattening simplifies scrolling and virtual rendering logic.
3.  **Wrapping**: Text is manually wrapped using `renderer::wrap_text`.
    *   *Why manual?* Standard `Paragraph` widgets wrap automatically, but we need to know *exactly* where a link ends up on the screen (X, Y coordinates) to make it clickable.
4.  **Drawing**: The `render` loop iterates over visible `RenderOp`s and draws them to the current frame buffer.

#### 🖼️ Asynchronous Image Loading

Loading and resizing images is CPU-intensive and slow (I/O). Doing this on the main thread would freeze the UI.

*   **Solution**: A background thread (`app.rs`) scans the document for images.
*   **State Machine**:
    *   `ImageState::Loaded(Protocol, w, h)`: Image ready to render.
    *   `ImageState::Failed`: Load failed.
    *   `None`: Still loading (renders a spinner).
*   **Synchronization**: Shared state via `Arc<Mutex<HashMap<Url, ImageState>>>`. The UI thread polls this map every tick.

#### 🖱️ Interaction & Input

*   **Event Loop**: Uses `crossterm::event::read` to block for events.
*   **Link Detection**:
    *   During the render pass, we calculate the screen coordinates (`Rect`) of every link.
    *   These regions are stored in `app.link_regions`.
    *   On `MouseEventKind::Down`, we hit-test the click coordinates against this list.

### 3. `kmd-cli`

A thin wrapper that:
1.  Reads command-line arguments (using `clap` or standard `env`).
2.  Reads the input file.
3.  Initializes `kmd-core` to parse the file.
4.  Starts the `kmd-tui` application loop.

## 🛠️ Key Dependencies

*   **`ratatui`**: The TUI framework.
*   **`crossterm`**: Terminal I/O abstraction.
*   **`pulldown-cmark`**: Markdown parsing.
*   **`syntect`**: Syntax highlighting (compatible with Sublime Text themes).
*   **`ratatui-image`**: Protocol-aware image rendering (Sixel/Kitty/etc).
*   **`image`**: Image decoding and resizing.
*   **`open`**: Cross-platform file/URL opening.

## 🔮 Future Goals

*   Search functionality (`/` to search).
*   Table of Contents sidebar.
*   Theme configuration (light/dark mode).
*   Code block copying to clipboard.
