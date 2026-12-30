<div align="center">
  <img src="data/kglance.svg" alt="Kglance logo" width="96" height="96" />
  <h1>Kglance</h1>
  <p><strong>Near-instant file previews for Linux &amp; KDE Plasma 6, built in Rust and Iced.</strong></p>

  <p>
    <a href="https://github.com/Mintori09/kglance/releases/latest">
      <img src="https://img.shields.io/github/v/release/Mintori09/kglance?style=flat-square&color=blue" alt="Latest Release" />
    </a>
    <a href="https://github.com/Mintori09/kglance/actions/workflows/test.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/Mintori09/kglance/test.yml?branch=main&style=flat-square" alt="CI Status" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-AGPL--3.0--only-orange?style=flat-square" alt="License: AGPL-3.0-only" />
    </a>
    <img src="https://img.shields.io/badge/platform-Linux%20(Wayland%20%2F%20X11)-lightgrey?style=flat-square" alt="Platform: Linux" />
  </p>

  <p>
    <a href="#highlights">Highlights</a> •
    <a href="#supported-formats">Formats</a> •
    <a href="#installation">Installation</a> •
    <a href="#usage">Usage</a> •
    <a href="#keyboard-shortcuts">Shortcuts</a> •
    <a href="#configuration">Configuration</a> •
    <a href="#documentation">Docs</a>
  </p>
</div>

<p align="center">
  <img src="data/images/demo.gif" width="96%" alt="Kglance live demo with Yazi hover sync previewing Markdown, 3D STL, CBZ comic book, audio, text, and Grid view" />
  <br />
  <sub><em>Live demo with Yazi hover sync: Markdown (tables, LaTeX, code), 3D STL, CBZ comic reader, audio, text, and Grid view.</em></sub>
</p>

Inspired by macOS QuickLook, **Kglance** (also known as *Oxiview*) previews code, Markdown, PDFs, EPUBs, comics, images, 3D models, spreadsheets, archives, and media with a single keypress.

- **Daemon Mode:** Long-running background service on DBus (`org.mintori.Kglance`) that reuses the GPU-accelerated window for **~80ms first-render latency**.
- **Standalone Mode:** Direct single-file preview (`kglance --standalone <file>`) that exits when closed.

---

## Highlights

- **Instant Architecture & Fluid Motion**
  - DBus-backed daemon with LRU memory/disk caching and virtualized loading for large files.
  - Physics-based smooth scrolling, touchpad kinetic fling, and VSync-synchronized rendering.
- **Rich Format & Reader Support**
  - **Code & Text:** `syntect` syntax highlighting (including Slint and `justfile`), line numbers, search (`Ctrl+F`), word wrap, 4-space tab stops, and multiline selection.
  - **Markdown & Readers:** 720px reading column, callouts, GFM tables, Mermaid diagrams, **inline SVG blocks** with diagram/source toggle, LaTeX math, `<ruby>` Furigana, **`.mdz` Markdown archives**, PDF continuous scroll with text selection/HTML copy, EPUB chapter reader, **`.cbz` Comic Book reader** (Manga RTL mode), and Typst (`.typ`) preview.
  - **Images, Creative & 3D:** PNG/JPEG/WebP/GIF (animated playback), SVG (`resvg`), `.psd`, `.kra`, `.ora`, lossless rotation/flip, pixel clipboard copy, EXIF sidebar, plus interactive GPU `.stl`/`.obj` 3D viewer.
  - **Data, Archives & Media:** Multi-tab SQLite inspector (`.db`, `.sqlite`), CSV/TSV/XLSX/ODS spreadsheets with dynamic font zoom, ZIP/Tar/GZ/7z tree view, font specimens, and GStreamer audio/video playback with waveforms.
- **Power-User Workflow & File Triage**
  - **Floating Selection Menu:** Instant plain/HTML copy and configurable custom shell actions (translation, dictionaries, AI streaming) with `$KGLANCE_TEXT` and `$KGLANCE_FILE_*` context.
  - **Navigation & Triage:** Directory File Tree (`ge`), Document TOC (`gt`), Grid ↔ Detail view (`Tab`), and FreeDesktop Trash (`Delete`) with instant undo (`Ctrl+Z`).
- **Native KDE Plasma 6 & Terminal Integration**
  - Automatic Dark/Light theme sync (`"theme": "auto"`) via the freedesktop settings portal.
  - Native Wayland outgoing drag-and-drop (`Ctrl + Drag`), plus first-class **Dolphin** (`Space` key via KIO Service Menu) and **Yazi** (`kglance.yazi`) integration.

---

## Supported Formats

| Category | Formats |
| :--- | :--- |
| **Code & Config** | `.rs`, `.py`, `.js`, `.ts`, `.tsx`, `.go`, `.c`, `.cpp`, `.java`, `.kt`, `.sh`, `.json`, `.toml`, `.yaml`, `.sql`, `.diff`, `.slint`, `justfile`, and 30+ more |
| **Markdown** | `.md`, `.markdown`, `.mdz` (archive), variants (GFM tables, task lists, Mermaid, inline SVG blocks, LaTeX math, `<ruby>` Furigana, animated GIFs) |
| **Documents** | `.pdf` (text selection & rich copy), `.epub`, `.cbz` (Manga RTL), `.typ` (`typst`), `.docx`, `.pptx`, `.odt`, `.odp` |
| **Spreadsheets & DB** | `.csv`, `.tsv`, `.xlsx`, `.ods`, `.sqlite`, `.sqlite3`, `.db`, `.db3` |
| **Images & Creative** | `.png`, `.jpg`, `.webp`, `.gif` (animated), `.bmp`, `.ico`, `.svg`, `.psd`, `.kra`, `.ora` |
| **3D Models** | `.stl` (binary & ASCII), `.obj` (GPU orbit camera, flat/smooth/wireframe shading) |
| **Archives & Fonts** | `.zip`, `.tar`, `.gz`, `.tgz`, `.xz`, `.txz`, `.7z` · `.ttf`, `.otf`, `.woff`, `.woff2` |
| **Audio & Video** | `.mp3`, `.wav`, `.flac`, `.ogg`, `.aac`, `.m4a`, `.opus` · `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm` |
| **Folders** | Any directory — browse and navigate contents directly |

Files without a matching extension fall back to plain text rendering. See the full list in [Supported File Formats](docs/user-guide/supported-formats.md).

---

## Installation

### Pre-built Packages (GitHub Releases)

Download pre-built binaries for `x86_64` (`amd64`) and `aarch64` (`arm64`) from [GitHub Releases](https://github.com/Mintori09/kglance/releases/latest) (or browse [all versions](https://github.com/Mintori09/kglance/releases)):

| Format | `x86_64` (`amd64`) | `aarch64` (`arm64`) | Distro / Use |
| :--- | :--- | :--- | :--- |
| **AppImage** | [Kglance-0.5.5-x86_64.AppImage](https://github.com/Mintori09/kglance/releases/download/v0.5.5/Kglance-0.5.5-x86_64.AppImage) | [Kglance-0.5.5-aarch64.AppImage](https://github.com/Mintori09/kglance/releases/download/v0.5.5/Kglance-0.5.5-aarch64.AppImage) | Universal Linux (portable) |
| **Debian (`.deb`)** | [kglance_0.5.5-1_amd64.deb](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance_0.5.5-1_amd64.deb) | [kglance_0.5.5-1_arm64.deb](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance_0.5.5-1_arm64.deb) | Debian, Ubuntu, Mint |
| **RPM (`.rpm`)** | [kglance-0.5.5-1.x86_64.rpm](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance-0.5.5-1.x86_64.rpm) | [kglance-0.5.5-1.aarch64.rpm](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance-0.5.5-1.aarch64.rpm) | Fedora, openSUSE |
| **Arch Linux (`.pkg.tar.zst`)** | [kglance-0.5.6-1-x86_64.pkg.tar.zst](https://github.com/Mintori09/kglance/releases/download/v0.5.6/kglance-0.5.6-1-x86_64.pkg.tar.zst) | [kglance-0.5.6-1-aarch64.pkg.tar.zst](https://github.com/Mintori09/kglance/releases/download/v0.5.6/kglance-0.5.6-1-aarch64.pkg.tar.zst) | Arch Linux, CachyOS, EndeavourOS |
| **Archive (`.tar.gz`)** | [x86_64-unknown-linux-gnu.tar.gz](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance-0.5.5-x86_64-unknown-linux-gnu.tar.gz) | [aarch64-unknown-linux-gnu.tar.gz](https://github.com/Mintori09/kglance/releases/download/v0.5.5/kglance-0.5.5-aarch64-unknown-linux-gnu.tar.gz) | Manual install / other distros |

Verify checksums with [SHA256SUMS](https://github.com/Mintori09/kglance/releases/download/v0.5.5/SHA256SUMS). Want the latest unreleased commits? Check the [Nightly pre-release](https://github.com/Mintori09/kglance/releases/tag/nightly).

```bash
# Debian / Ubuntu
sudo apt install ./kglance_*_amd64.deb

# Fedora
sudo dnf install ./kglance-*.x86_64.rpm

# Arch Linux
sudo pacman -U ./kglance-*.pkg.tar.zst

# AppImage
chmod +x Kglance-*.AppImage && ./Kglance-*.AppImage
```

### Arch Linux (AUR)

Build and install using the included [`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD):

```bash
cd packaging/aur && makepkg -si
```

### Build from Source

Requires **Rust 1.85+** (Edition 2024) and system development libraries (`fontconfig`, `freetype2`, `libxkbcommon`, `gstreamer`).

<details>
<summary>System build dependencies (Arch / Ubuntu &amp; Debian / Fedora)</summary>

| Component | Purpose |
| :--- | :--- |
| `fontconfig`, `freetype2` | Font matching and rendering |
| `libxkbcommon` | Wayland &amp; X11 keycode handling |
| `gstreamer`, `gst-plugins-base` (+ `good`/`bad`/`libav`) | Audio/video decoding &amp; playback |
| `typst` *(optional CLI)* | `.typ` document compilation |
| `libreoffice` *(optional CLI)* | Fallback conversion for `.docx`, `.pptx`, `.odt`, `.ods`, `.odp` |

- **Arch Linux:**

  ```bash
  sudo pacman -Syu fontconfig freetype2 libxkbcommon gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav gst-plugin-va gst-plugins-ugly libreoffice-fresh
  ```

- **Ubuntu / Debian:**

  ```bash
  sudo apt install libfontconfig1-dev libfreetype-dev libxkbcommon-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-plugins-good gstreamer1.0-plugins-bad libreoffice
  ```

- **Fedora:**

  ```bash
  sudo dnf install fontconfig-devel freetype-devel libxkbcommon-devel gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugins-bad-free-devel libreoffice
  ```

</details>

```bash
cargo build --release
# Binary output: target/release/kglance
```

### File Manager Integrations

#### Dolphin (KDE Plasma 6)

Ensure `kglance` is in your `PATH` (or pass `BIN=/path/to/kglance`), then install the KIO Service Menu and bind `Space`:

```bash
# Install context menu + automatically bind Space in dolphinui.rc
./scripts/dolphin-setup.sh install --shortcut

# Or run directly from GitHub
bash <(curl -s https://raw.githubusercontent.com/Mintori09/kglance/main/scripts/dolphin-setup.sh) install --shortcut
```

Restart Dolphin (`killall dolphin`) to apply. To uninstall: `./scripts/dolphin-setup.sh uninstall`. See [Dolphin Integration Guide](docs/user-guide/integrations/dolphin.md) for manual shortcut setup.

#### Yazi (Terminal File Manager)

1. Install the plugin:

   ```bash
   mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/yazi/plugins/kglance.yazi"
   curl -fsSL https://raw.githubusercontent.com/Mintori09/kglance/main/kglance.yazi/main.lua -o "${XDG_CONFIG_HOME:-$HOME/.config}/yazi/plugins/kglance.yazi/main.lua"
   ```

2. Enable hover sync in `${XDG_CONFIG_HOME:-$HOME/.config}/yazi/init.lua`:

   ```lua
   require("kglance"):setup()
   ```

3. Bind `<Space>` in `${XDG_CONFIG_HOME:-$HOME/.config}/yazi/keymap.toml`:

   ```toml
   [[mgr.prepend_keymap]]
   on   = [ "<Space>" ]
   run  = "shell --orphan -- kglance %h"
   desc = "Open hovered file with kglance"
   ```

See [Yazi Integration Guide](docs/user-guide/integrations/yazi.md) for troubleshooting and details.

---

## Usage

```bash
# Start background Daemon (DBus: org.mintori.Kglance)
kglance daemon

# Preview a file (auto-connects to Daemon or falls back to Standalone)
kglance /path/to/file

# Force Standalone mode (exits on close)
kglance --standalone /path/to/file
```

---

## Keyboard Shortcuts

| Shortcut | Action | Context |
| :--- | :--- | :--- |
| `Space` / `Esc` | Close preview (or close search bar) | Global |
| `Tab` | Toggle Detail ↔ Grid view | Global |
| `j` / `k` · `u` / `d` · `gg` / `G` | Vim scroll, half-page, top/bottom | Scrollable content |
| `Ctrl` + `F` / `/` | Search text (or type directly in Grid view) | Text, Markdown, JSON, CSV, Grid |
| `ge` / `gt` | Toggle File Tree / Table of Contents sidebar | Global / Documents |
| `Ctrl` + `=` / `Ctrl` + `-` / `Ctrl` + Wheel | Zoom or scale font size | Images, PDF, Text, Spreadsheets |
| `Ctrl` + `C` | Copy path, selected text, or image bitmap | Global |
| `Delete` / `Ctrl` + `Z` | Move file to Trash / Undo trash | Global |
| `Ctrl` + `,` | Open Settings | Global |

<details>
<summary>View all keyboard shortcuts (Images, JSON, Typst, Comic, Media, Playlist)</summary>

| Shortcut | Action | Scope / Context |
| :--- | :--- | :--- |
| `Enter` | Open file in default app / Open folder | Global / Folder view |
| `Ctrl` + `T` | Cycle color theme | Global |
| `Ctrl` + `A` | Select all text | Text, Code, Markdown, EPUB |
| `Ctrl` + `Drag` | Drag current file/folder to external apps | Detail view / Lightbox |
| `Ctrl` + `Shift` + `←` / `Ctrl` + `PageUp` | Previous file in directory | Playlist |
| `Ctrl` + `Shift` + `→` / `Ctrl` + `PageDown` | Next file in directory | Playlist |
| `←` / `→` | Seek -5s / +5s or Previous / Next chapter | Video, Audio, EPUB |
| `h` / `l` / `←` / `→` | Horizontal scroll / Expand or collapse node | Spreadsheets, JSON Tree, Code |
| `Shift` + Scroll | Adjust reading column width | Markdown, EPUB |
| `Shift` + `=` / `Shift` + `0` | Reset font size (14px) / reader width (820px) | Text, Code, Markdown, EPUB |
| `=` / `0` (or `Ctrl` + `0`) | Fit image to window / Reset zoom, pan, rotation, flip | Image preview |
| `r` / `Shift` + `R` | Rotate image 90° clockwise / counter-clockwise | Image preview |
| `h` / `v` | Flip image horizontally / vertically | Image preview |
| `Ctrl` + `W` | Toggle word wrap | Text, Code, JSON, Typst |
| `Ctrl` + `e` / `Ctrl` + `E` | Expand / Collapse all JSON tree nodes | JSON preview |
| `Ctrl` + `P` | Toggle JSON Tree vs Raw formatted view | JSON preview |
| `s` / `S` | Toggle Compiled Preview vs Source | Typst (`.typ`) preview |
| `Right` / `d` / `l` / `Space` | Next page (LTR) / Previous page (Manga RTL) | Comic (`.cbz`) preview |
| `Left` / `a` / `h` | Previous page (LTR) / Next page (Manga RTL) | Comic (`.cbz`) preview |
| `PageDown` / `PageUp` | Jump 5 pages forward / backward | Comic (`.cbz`) preview |
| `Home` / `End` | First page / Last page | Comic (`.cbz`) preview |
| `m` | Toggle Manga mode (RTL vs LTR) | Comic (`.cbz`) preview |
| `f` | Cycle fit mode (Fit Both, Fit Width, Fit Height) | Comic (`.cbz`) preview |

Full cheatsheet: [Keyboard Shortcuts](docs/user-guide/keyboard-shortcuts.md).

</details>

---

## Configuration

Kglance auto-creates `${XDG_CONFIG_HOME:-$HOME/.config}/kglance/config.json` on first launch. Minimal example:

```json
{
  "ui": {
    "theme": "auto",
    "theme_light": "gruvbox-light",
    "theme_dark": "nord",
    "font_size": 14.0,
    "epub_reading_mode": "single_chapter",
    "ruby_display_mode": "stacked"
  },
  "scroll": {
    "smooth_scroll_enabled": true,
    "friction": 1.8,
    "spring_stiffness": 180.0
  },
  "selection_menu": {
    "enabled": true,
    "custom_actions": [
      {
        "name": "Translate VI",
        "command": "trans -b :vi",
        "enabled": true,
        "popup": true,
        "toast": false,
        "stream": false
      }
    ]
  }
}
```

- **Themes:** `auto` (syncs with system light/dark), Dark (`dark`, `catppuccin-mocha`, `tokyo-night`, `gruvbox-dark`, `nord`, `dracula`, `proper-dark`), Light (`light`, `catppuccin-latte`, `tokyo-night-day`, `gruvbox-light`, `nord-light`, `solarized-light`).
- **Custom Actions Context:** Commands receive selected text via `stdin` and `$KGLANCE_TEXT`, plus `$KGLANCE_FILE`, `$KGLANCE_FILE_DIR`, `$KGLANCE_FILE_NAME`, `$KGLANCE_FILE_STEM`, and `$KGLANCE_FILE_EXT`.
- **Full Reference:** [`data/examples/config.example.json`](data/examples/config.example.json) · [Configuration Guide](docs/user-guide/configuration.md) · [Custom Actions Guide](docs/user-guide/custom-actions.md).

---

## Architecture

```mermaid
flowchart LR
    FM["File Manager / Terminal<br/>(Dolphin, Yazi, CLI)"] -->|DBus IPC via zbus| D["Kglance Daemon"]
    D --> P["Preview Engine<br/>(Parsers &amp; LRU Cache)"]
    D --> UI["Iced UI<br/>(Hardware Accelerated)"]
    P --> UI
```

---

## Documentation

- **User Guide:** [Installation](docs/user-guide/installation.md) · [Configuration](docs/user-guide/configuration.md) · [Custom Actions](docs/user-guide/custom-actions.md) · [Shortcuts](docs/user-guide/keyboard-shortcuts.md) · [Formats](docs/user-guide/supported-formats.md) · [Autostart](docs/user-guide/integrations/autostart.md) · [Dolphin](docs/user-guide/integrations/dolphin.md) · [Yazi](docs/user-guide/integrations/yazi.md)

---

## Contributing & License

Contributions are welcome. Use the `just` recipes in [`justfile`](justfile) for building and verification (`just build`, `just test`, `just clippy`, `just fmt-check`), and review [`AGENTS.md`](AGENTS.md) for architecture and code standards.

Distributed under the **GNU AGPL-3.0-only** license. See [`LICENSE`](LICENSE) for details.
