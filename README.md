# KMD - Terminal Markdown Viewer

KMD is a terminal-native Markdown viewer written in Rust, bringing a modern reading experience to the command line.

## ✨ Features

* Supports headers, lists, code blocks, blockquotes, bold, italic, and strikethrough.
* Terminal Graphics: Renders high-resolution images directly in the terminal (view [supports](https://github.com/liangruogu/kmd#Platform-Support)).
* Asynchronous Loading: Images load in the background without freezing the UI.
* Easy Operation: [Vim-like keybind](https://github.com/liangruogu/kmd#Key-Bindings) and [mouse control](https://github.com/liangruogu/kmd#Mouse-Control).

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

Simply pass the path to a Markdown file or directly run `kmd`:

```bash
kmd README.md # kmd
```

### Key Bindings

| Key | Action |
| :--- | :--- |
| `l` / `enter` | Open file |
| `j` / `Down` | Scroll down one line |
| `k` / `Up` | Scroll up one line |
| `d` | Scroll down half a page |
| `u` | Scroll up half a page |
| `g` | Go to top |
| `G` | Go to bottom |
| `h` | Go to home |
| `q` / `Esc` | Quit application |

### Mouse Controls

* Scroll Wheel: Scroll up/down.
* Left Click: Open hyperlinks in the default system browser.

## Platform Support

KMD relies on `crossterm` and `ratatui`, making it widely compatible.

* Linux: X11/Wayland.
* macOS: iTerm2 recommended for best image support.
* Windows: Supported via Windows Terminal or WezTerm.

> Note on Images: To view high-resolution images, your terminal emulator must support one of the following graphics protocols: Kitty, Sixel, or iTerm2. KMD will automatically detect supported protocols or fall back to ASCII/Block rendering.


## Plan
There are still lots of work (or bugs) to do and fix:
- Table headers are not shown as expected.
- kmd's homepage load slowly in root directory.
- homepage should be more nice and customizable.
- Features like bold, italic have not be implemented.
- only kitty termial (in fedora wayland) are tested.
