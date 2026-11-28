# Serial Monitor

A native Rust/egui serial terminal for Windows, Linux and macOS.

For Windows x86/x64 and Linux x64 GitHub release builds, see [RELEASING.md](RELEASING.md). The included Actions workflow builds optimized packages and prepares a draft release when a version tag is pushed.

## Standalone Windows executable

Double-click `dist/Serial Monitor.exe`. It opens directly as a desktop application without a command window. No Rust installation, build script or adjacent application assets are needed to run it. Settings are stored in your user configuration directory.

## Build and run

Install stable Rust (edition 2021 is used), then run:

```sh
cargo run --release --locked
```

Windows: install stable Rust and Visual Studio 2022 Build Tools with **Desktop development with C++**, including the Windows SDK. Use a Developer PowerShell if the linker is not detected. Build with `cargo build --release --locked`; the executable is `target/release/serial-monitor.exe`.

Close Serial Monitor before rebuilding: Windows prevents Cargo from replacing a running executable and reports “Access is denied.”

Debian/Ubuntu Linux:

```sh
sudo apt install build-essential pkg-config libudev-dev libx11-dev libxkbcommon-dev libwayland-dev libegl1-mesa-dev libgl1-mesa-dev
sudo usermod -aG dialout "$USER"
# Log out and log back in for group membership to take effect.
cargo run --release --locked
```

File dialogs use the desktop XDG portal (install `xdg-desktop-portal` and the backend for your desktop). Other distributions may use the `uucp` group for serial access.

macOS: install Apple's command line tools with `xcode-select --install`, install Rust, then run the command above. Select `/dev/cu.*` for outgoing serial connections.

## Features and operation

- Asynchronous port discovery and serial I/O; standard/custom baud, data bits, parity, stop bits and flow control.
- CR, LF, CRLF and split line handling, 200 ms stale fragment flush, graceful errors and optional reconnect.
- Virtualized log, configurable 50,000-line default ring, timestamps, auto-scroll, pause, clear, text/hex display, UTF-8 replacement decoding or Latin-1.
- Ordered include/exclude/highlight rules with case sensitivity, regex validation, colors, match counts and JSON presets. Default rules highlight ERROR, WARN and INFO.
- Continuous append logging and filtered export, optional timestamps and size rotation; disk I/O runs on a dedicated thread and errors appear in the interface.
- Text/hex sending, LF/CR/CRLF endings, 100-entry up/down send history, DTR and RTS.
- Search the displayed log with previous/next navigation. Drag over text and press Ctrl+C (Command+C on macOS) to copy that portion. For full lines, click to select, use Ctrl/Command-click to select multiple, and choose **Copy selected lines** from the **Log menu**.
- Choose **Copy selected lines as hex** in the **Log menu** to copy the original payload bytes as space-separated hex, one row per selected line. Line endings used to split the stream are removed before storage.
- RX/TX bytes, receive rate and uptime; persisted connection settings, filters, theme and font. Eframe persists window geometry.
- ANSI SGR basic foreground and RGB color rendering. Unsupported CSI controls are stripped; this is a line monitor rather than a terminal emulator.

Shortcuts: Ctrl+L clear, Ctrl+F open search, Ctrl+S export, Ctrl+K connect/disconnect. On macOS use Command.

Search is always visible above the log; Ctrl+F focuses it. Use the arrows for previous/next matches and × to clear it. The **Filters** toggle shows or hides the compact filter sidebar and displays the enabled-filter count. Its visibility is remembered, and hidden filters remain active. Filter controls use tooltips: Aa for case sensitivity, .* for regex, + for include, − for exclude, and ◉ for highlight; arrows reorder priority.

The main page has three stable areas: connection controls at the top, the live log and search in the center, and sending at the bottom. The log header exposes **Filters**, **Pause/Resume**, and one **Log menu**. That menu groups reading options, auto-scroll, export/copy, continuous recording with its settings, and clear. **Connection settings** contains serial framing, custom port/baud, reconnect, DTR and RTS; **Settings** contains theme, font size and buffer limit. Statistics use a compact footer. Filter and search arrows, removal buttons and filter-mode icons are drawn as vector shapes, avoiding missing-font squares. Icon controls expose accessible labels, keyboard focus and hover descriptions.

The interface uses charcoal surfaces and teal accents in dark mode, with a matching light theme. A connection header and status badge sit above rounded filter cards and a spacious console. Display and recording options live in menus; session metrics and the send composer sit along the bottom. An empty console shows connection guidance and keyboard shortcuts. Error messages appear above the log.

## Tradeoffs and bounds

The project pins a known egui/eframe release (0.31.1) rather than requiring the newest API. Serialport is pinned to 4.8.1. Cargo.lock pins transitive dependencies. Filter and parser logic are independent of the GUI.

Lines longer than 16 KiB are split into fragments to bound binary streams. The ring additionally caps combined raw/text payload at 64 MiB. Queues are bounded; if the UI cannot consume serial batches for 100 ms the connection closes with an error rather than silently dropping received data. File queue saturation stops accepting logging jobs and displays an error. Pause stops adding rows to the display while acquisition and logging continue; old rows may still expire at the ring limit. Resume shows the retained ring. Logging applies the filters active at arrival time; export applies the current filters. “Raw” logging means all decoded lines, with normalized newline endings; use hex view to export binary bytes in readable form.

Rotation retains one `.log.1` backup, using copy/truncate for Windows compatibility. Set the rotation threshold before starting logging. Buffered output flushes every 500 ms and when logging stops; this does not guarantee survival of power loss. Native file dialogs run on a separate thread; serial acquisition and the UI continue while choosing a file.

## Testing without hardware

Linux/macOS: install `socat`, then create a linked pseudoterminal pair:

```sh
socat -d -d pty,raw,echo=0 pty,raw,echo=0
```

Select one of the printed device paths in the application. If it is not enumerated, enter the path in the editable port field. In another terminal write to the other path:

```sh
printf 'INFO ready\r\nWARN voltage\nERROR test\rpartial' > /dev/pts/OTHER
```

Use `cat /dev/pts/OTHER` to inspect sent text. Close socat to exercise disconnect handling; recreate the same stable symlink paths to exercise reconnect.

Windows: install a signed com0com virtual null-modem pair, for example COM8 ↔ COM9. Connect this app to COM8; use a second terminal instance or a serial script on COM9 to send mixed line endings, binary data and bursts. Driver installation may require administrator access.

Validation:

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## Project tree

```text
Cargo.toml
Cargo.lock
README.md
src/
  main.rs          native entry point
  lib.rs           GUI-independent library/test entry point
  app.rs           UI, ring and event orchestration
  ansi.rs          SGR foreground rendering
  filter.rs        compiled filter engine and tests
  file_dialog.rs   asynchronous dialogs and preset loading
  line_buffer.rs   byte framing and tests
  logger.rs        asynchronous file output
  serial_worker.rs serial commands and events
  settings.rs      JSON settings
  ui.rs            shared theme, badges and controls
```
