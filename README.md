# Nila

A terminal for Windows with its own look, running real PowerShell. Written in Rust.

The moon in the title bar is full while you're at the newest output and wanes as you scroll back. Click it to return.

## Run it

Double-click `nila.exe`. To open it in a folder, run `nila.exe C:\code`.

It uses PowerShell 7 if you have it, and Windows PowerShell if not. To use another shell, set the `NILA_SHELL` environment variable to its full path.

## Build it yourself

1. Install Rust: `winget install Rustlang.Rustup`
2. Install the linker, which joins compiled code into an `.exe`. In the Visual Studio Build Tools installer, choose "Desktop development with C++".
3. In this folder:

| Command | What it does |
| --- | --- |
| `cargo run` | Compiles and starts a debug build. Use this while changing things. |
| `cargo test` | Runs the tests. |
| `cargo build --release` | Makes the fast version at `target\release\nila.exe`. |

`Cargo.toml` lists the libraries. `Cargo.lock` pins their exact versions, so keep both in git.

## How it works

    key press -> input.rs -> pseudoconsole -> PowerShell
    screen    <- view.rs  <- grid of cells <- PowerShell's output

- A **pseudoconsole** (ConPTY) is a console with no window. Windows gives us two pipes: one to type into, one to read from.
- PowerShell's output mixes text with **escape sequences**: short codes such as `ESC[31m`, which means "red from here on". The `alacritty_terminal` library reads them and updates the grid.
- That happens on a **background thread**, so heavy output can't freeze the window. A lock makes sure only one thread uses the grid at a time.
- `egui` redraws the window when the grid changes or you do something.

| File | Job |
| --- | --- |
| `src/theme.rs` | Every colour. Start here to change the look. |
| `src/view.rs` | Draws the grid; handles shortcuts, selection and the mouse. |
| `src/chrome.rs` | Title bar, moon, window buttons and edges. |
| `src/session.rs` | Starts the shell and connects the two threads. |
| `src/input.rs` | Turns keys into the bytes a shell expects. |
| `src/boxdraw.rs` | Draws lines and blocks so that they join up. |
| `src/main.rs` | Creates the window and ties it all together. |

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+C | Copy if text is selected, otherwise stop the running command |
| Ctrl+V, or right-click with nothing selected | Paste |
| Double-click, triple-click | Select a word, a line |
| Shift+Page Up, Shift+Page Down | Scroll a page |
| Ctrl+Shift+Home, Ctrl+Shift+End | Oldest, newest output |
| Ctrl+Plus, Ctrl+Minus, Ctrl+0, Ctrl+wheel | Text size |
| Shift while dragging | Select text in programs that use the mouse |
