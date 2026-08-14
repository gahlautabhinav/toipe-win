# toipe-win

A Windows-compatible terminal typing test with **Catppuccin Mocha** theming — ported from the original [toipe](https://github.com/Samyak2/toipe) by replacing the Linux-only `termion` backend with `crossterm` for full cross-platform support.

```
 ███████████████████████████████████████
 ░                                     ░
 ░  the quick brown fox jumps over...  ░
 ░                                     ░
 ███████████████████████████████████████
       ctrl-r to restart  ctrl-c to quit
```

## What's different from the original

| | [toipe (original)](https://github.com/Samyak2/toipe) | toipe-win |
|---|---|---|
| Platform | Linux / macOS | **Windows + Linux + macOS** |
| Terminal backend | `termion` | `crossterm` |
| Theme | Default terminal colors | **Catppuccin Mocha** |

### Changes made

- Replaced `termion` with `crossterm = "0.27"` in `Cargo.toml`
- Rewrote `src/tui.rs` — all terminal I/O ported to crossterm (`queue!`/`execute!` macros, `MoveTo`, `SetForegroundColor`, raw mode enable/disable)
- Rewrote `src/lib.rs` — input reading now uses `crossterm::event` with `KeyEventKind::Press` filter (Windows sends both Press and Release events)
- Fixed CRLF line endings in word list files (`src/textgen.rs`) — git-cloned files had `\r\n`, only `\n` was stripped, causing an infinite loop on Windows
- Mathematical cursor positioning in `draw_line()` — avoids `cursor::position()` query-before-flush issue on Windows
- Added Catppuccin Mocha palette as `pub mod catppuccin` in `tui.rs`

## Install

### Prerequisites

- [Rust](https://rustup.rs/) (stable)

### Build from source

```powershell
git clone https://github.com/gahlautabhinav/toipe-win.git
cd toipe-win
cargo build --release
# Binary: target/release/toipe.exe
```

### Install globally

```powershell
cargo install --path .
# Now available as: toipe
```

## Usage

```powershell
toipe                    # 25 words, top250 wordlist
toipe -n 50              # 50 words
toipe -w top1000         # use top 1000 wordlist
toipe -p                 # enable punctuation mode
```

### Word lists

| Flag | List |
|------|------|
| `top250` (default) | Top 250 English words |
| `top500` | Top 500 |
| `top1000` | Top 1000 |
| `top2500` | Top 2500 |
| `top5000` | Top 5000 |
| `top10000` | Top 10k (Monkeytype) |
| `top25000` | Top 25k (Monkeytype) |
| `misspelled` | Commonly misspelled words |

### Keybindings

| Key | Action |
|-----|--------|
| Type normally | Advance through the test |
| `Backspace` | Delete last character |
| `Ctrl + W` | Delete last word |
| `Ctrl + R` | Restart test |
| `Ctrl + C` | Quit |

## Catppuccin Mocha colors

| Role | Color | Hex |
|------|-------|-----|
| Untyped text | Text | `#cdd6f4` |
| Correct | Green | `#a6e3a1` |
| Error | Red | `#f38ba8` |
| Hints / keybinds | Blue | `#89b4fa` |
| Stats / WPM | Mauve | `#cba6f7` |
| Upcoming chars | Overlay0 | `#585b70` |

## Credits

This is a Windows port of **[toipe](https://github.com/Samyak2/toipe)** by [Samyak Sarnayak](https://github.com/Samyak2) and contributors, originally licensed under MIT.

All core logic, word lists, config system, results calculation, and architecture are from the original project. This fork replaces the terminal backend and adds Windows compatibility + theming.

Original repo: https://github.com/Samyak2/toipe  
Original license: MIT

## License

MIT — same as the original toipe.
