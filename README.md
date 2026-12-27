# Search for Arch Linux (`search-linux`)

A fast, quiet, low-memory WebKit browser for Arch Linux, ported from [Search](https://github.com/driceroland/Search).

## Phase 1 (MVP) Features
- **WebKitGTK 6.0** engine (`webkitgtk-6.0`) with zero Chromium overhead.
- **Lazy tab restoration:** Restored tabs keep only metadata until clicked (`1` WebKit process at rest).
- **Virtualized tab list:** `GtkListView` renders only visible tab rows for O(1) scrolling at 400+ tabs.
- **Single-field Omnibox (`Ctrl+L`):** Opens URLs or searches via DuckDuckGo.
- **Private tabs (`Ctrl+Shift+N`):** Ephemeral `NetworkSession`, never persisted to `session.json`.
- **Keyboard-first:** `Ctrl+T` new tab, `Ctrl+W` close, `Ctrl+Shift+T` reopen, `Ctrl+S` fold sidebar, `Ctrl+Shift+S` left/top layout, `Ctrl+Shift+D` dark mode, `Ctrl+F` find in page, `Ctrl+1`–`9` jump to tab.

## Arch Linux Dependencies
```bash
sudo pacman -S rust gtk4 webkitgtk-6.0 libsecret gstreamer gst-plugins-good
```

## Build & Test
```bash
cargo test
cargo build --release
```
