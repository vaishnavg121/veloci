# Veloci

A calm glass terminal for Windows with every shell you have, and Milo the dinosaur, who lives at the bottom and reacts to what happens. Written in Rust.

![A new tab](docs/veloci.png)

![A failed command and a build, each on its own card](docs/cards.png)

## Run it

Double-click `veloci.exe`. `veloci.exe C:\code` opens in a folder, and `veloci.exe -p Ubuntu` opens a shell by name.

## The window

- A thin **frame** of glass goes around everything. Your tabs hang from the top, and the launcher, settings and questions all grow out of the frame.
- The **dock** at the bottom has the launcher, split, find, the night sky and settings. Milo walks on it. Right of it are your folder and git branch. Click one to copy it.
- Most commands are plain text. One that takes over 2 seconds or fails gets a **card**, with its time or exit code at the right. Settings > Look > Commands turns that off.
- While a long command runs, Milo comes up to the top edge and shows how far it is. Move the mouse up there to get your tabs back.
- The prompt is only a `❯`, as the folder is at the bottom right. A prompt that you set up yourself stays as it is. Settings > Terminal has a switch for it, and a field for what Veloci should call you.
- Click the clock for the **dashboard**.

## Shells

Veloci finds these by itself: Windows PowerShell, PowerShell 7, Command Prompt, every Linux in WSL (such as Ubuntu), Git Bash, the Visual Studio prompts, and the servers in `~/.ssh/config`. Add your own in the settings file:

```toml
[[profiles]]
name = "Python"
command = "python -i"
folder = 'C:\code'
```

## Keys

The launcher (Ctrl+Shift+P) lists everything. These are the main ones:

| Keys | Action |
| --- | --- |
| Ctrl+Shift+T, Ctrl+Shift+1 to 9 | New tab, new tab with that shell |
| Ctrl+Shift+Space | List of shells |
| Alt+Shift+D, Alt+Shift+Plus, Alt+Shift+Minus | Split the pane: automatically, right, down |
| Alt+arrows, Alt+Shift+arrows | Go to a pane, move its edge |
| Alt+Shift+Z | Show only this pane |
| Ctrl+Tab, Ctrl+Alt+1 to 9 | Next tab, go to a tab |
| Ctrl+Shift+W, Ctrl+Shift+Z | Close the pane, reopen the last tab |
| Ctrl+Shift+F | Find in the output |
| Ctrl+Comma, Ctrl+Shift+B | Settings, dashboard |
| Ctrl+Shift+G, or the moon button in the dock | Background on or off |
| Ctrl+C, Ctrl+V | Copy the selection (or stop the command), paste |
| Ctrl+click | Open a web address |
| F11, Windows key + ` | Full screen, show or hide Veloci from anywhere |

Change any of them under `[keys]` in the settings file: `"ctrl+shift+m" = "zoom-pane"`.

## Milo

| What happens | What Milo does |
| --- | --- |
| You type | Keeps up with your cursor and works along |
| You stop in the middle of a line | Thinks, or has a coffee |
| You press Enter, or type "!" | Jumps |
| Your mouse comes down to him | Runs after it |
| Nothing goes on | Strolls, runs and hops about |
| You delete a lot, or type "?" | Sweeps up, wonders |
| A build, a test, a download or an AI agent runs | Builds, examines, delivers, or thinks |
| A command took over 2 seconds and worked | Celebrates |
| A command fails | Cries |
| You press Ctrl+C | Salutes, or has a coffee |
| A longer command in another tab ends | Tells you |
| Nothing for 3 minutes | Falls asleep |
| The launcher opens | Rides up on it |
| You click him | Is happy. Click five times fast and see. |

## Build it yourself

1. Install Rust: `winget install Rustlang.Rustup`
2. Install the linker, which joins compiled code into an `.exe`: in the Visual Studio Build Tools installer, choose "Desktop development with C++".
3. In this folder, `cargo run` starts it, `cargo test` runs the tests, and `cargo build --release` makes the fast version in `target\release`.

## How it works

    key press -> app.rs -> input.rs -> pseudoconsole -> shell
    screen    <- view.rs <- grid of cells <- signals.rs <- shell's output
                                               |
                                               +-> Milo

- A **pseudoconsole** (ConPTY) is a console without a window. Windows gives us two pipes: one to type into, one to read from.
- Output mixes text with **escape sequences**, such as `ESC[31m` for "red from here on". The `alacritty_terminal` library turns them into a grid.
- **Shell integration** is how Milo knows things. Veloci wraps the shell's prompt so that it also prints invisible marks: a command started, or it ended with this exit code. `signals.rs` picks them out of the output.
- The **background** is a night sky, drawn in `src/ui/sky.rs`. It is see-through, so your desktop shows between the stars. The moon button switches it on and off, and Settings > Look > Strength sets how bright it is.
- The **name** at the top of a new tab is ordinary text, made in `src/greeting.rs`. Veloci puts it into an environment variable, a named piece of text that a program hands to the ones it starts, and the shell prints it. So it scrolls away as you work.
- The **window** is see-through, and Windows 11 frosts your desktop behind it (acrylic). Settings > Look > Glass sets how much.
- The **frame** and its panels are one shape. The graphics card works out for each pixel how far it is from the nearest edge, and where two parts meet it rounds the inner corner. That is why a panel seems to flow out of the edge. Parts are collected with `attach` in `src/ui/window.rs`.
- They are real glass: `src/ui/glass.rs` holds a shader, a small program for the graphics card. It copies what is on screen behind a panel, blurs it, bends it along the rounded edge and lets the edge shine towards your mouse. Clicks send ripples through it, a band of light sweeps over it when a longer command worked.
- The **cards** need to know which lines belong to which command, even after scrolling. Terminals can attach a web address to text, so `signals.rs` attaches one of ours, such as `veloci:12`, and `view.rs` looks for it.

| File | Job |
| --- | --- |
| `src/ui/sky.rs` | The stars and the shooting stars. |
| `src/ui/glass.rs` | Every kind of glass (`Sort`), and the shader. |
| `src/greeting.rs` | The name and the welcome at the top of a new tab. |
| `assets/tools/icons.py` | Picks the icons out of Material Symbols. Add a line there for a new one. |
| `src/theme.rs` | Every colour. Copy a scheme in `SCHEMES` to make your own. |
| `src/milo/sprite.rs` | Milo as letters, one for each pixel. |
| `src/milo/walk.rs` | How he strolls, runs and jumps. |
| `src/milo/mood.rs` | Which act follows what. `part_for` reads the command. |
| `src/ui/` | The frame, tabs, dock, launcher, dashboard, settings and night sky. |
| `src/app.rs` | Ties it together: tabs, keys, news from the shells. |
| `src/panes.rs` | Tabs as trees of split panes. |
| `src/profiles.rs` | Finds the shells. |
| `src/signals.rs` | Shell integration. |
| `src/session.rs`, `src/view.rs`, `src/input.rs`, `src/boxdraw.rs` | One terminal: running it, drawing it, typing into it. |
| `src/platform.rs` | What only Windows can do. |
| `src/actions.rs`, `src/config.rs` | Every action with its keys, and the settings. |

Settings are in `%APPDATA%\Veloci\settings.toml`.

The fonts Geist and Geist Mono (Vercel and basement.studio), JetBrains Mono (The JetBrains Mono Project Authors) and Departure Mono (Helena Zhang) are under the SIL Open Font License. The icons are from Material Symbols (Google), under the Apache License 2.0. Their licences are in `assets`.
