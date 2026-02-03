# KMD - Terminal Markdown Viewer

KMD is a high-performance, terminal-native Markdown viewer written in Rust. It is designed to be fast, robust, and visually pleasing, bringing a modern reading experience to the command line.

## ✨ Features

*   **Rich Rendering**: Supports headers, lists, code blocks, blockquotes, bold, italic, and strikethrough.
*   **Syntax Highlighting**: Beautiful code syntax highlighting using `syntect` (similar to `bat`).
*   **Terminal Graphics**: Renders high-resolution images directly in the terminal (supports Sixel, Kitty, iTerm2, and block-fallback) via `ratatui-image`.
*   **Asynchronous Loading**: Images load in the background without freezing the UI.
*   **Interactive Links**: Supports clickable hyperlinks (Ctrl+Click or Mouse Click depending on terminal).
*   **Vim-like Navigation**: Familiar keybindings for efficiency.
*   **Mouse Support**: Smooth scrolling and interaction.
*   **Cross-Platform**: Works on Linux, macOS, and Windows (requires a modern terminal like Windows Terminal, WezTerm, Alacritty, or Kitty).

## 🚀 Installation

### From Source

Ensure you have Rust and Cargo installed.

```bash
git clone https://github.com/yourusername/kmd.git
cd kmd
cargo install --path kmd-cli
```

Or run directly for development:

```bash
cargo run -p kmd-cli -- path/to/file.md
```

## 📖 Usage

Simply pass the path to a Markdown file:

```bash
kmd README.md
```

### Key Bindings

| Key | Action |
| :--- | :--- |
| `j` / `Down` | Scroll down one line |
| `k` / `Up` | Scroll up one line |
| `d` | Scroll down half a page |
| `u` | Scroll up half a page |
| `g` | Go to top |
| `G` | Go to bottom |
| `q` / `Esc` | Quit application |

### Mouse Controls

*   **Scroll Wheel**: Scroll up/down.
*   **Left Click**: Open hyperlinks in the default system browser.

## 🖥️ Platform Support

KMD relies on `crossterm` and `ratatui`, making it widely compatible.

*   **Linux**: Fully supported (X11/Wayland).
*   **macOS**: Fully supported (iTerm2 recommended for best image support).
*   **Windows**: Supported via Windows Terminal or WezTerm.

**Note on Images**: To view high-resolution images, your terminal emulator must support one of the following graphics protocols: Kitty, Sixel, or iTerm2. KMD will automatically detect supported protocols or fall back to ASCII/Block rendering.

## 🤝 Contributing

Contributions are welcome! Please check `ARCHITECTURE.md` to understand the codebase structure before submitting pull requests.
