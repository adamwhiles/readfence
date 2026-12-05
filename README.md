[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Latest Release](https://img.shields.io/github/v/release/adamwhiles/readfence)](https://github.com/adamwhiles/readfence/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/adamwhiles/readfence/release.yml?label=build)](https://github.com/adamwhiles/readfence/actions)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue)](https://github.com/adamwhiles/readfence/releases/latest)

# Readfence

A clean, modern Markdown viewer built for developers and Linux users. Written in Rust using the [iced](https://iced.rs) GUI library.

![Readfence screenshot](https://readfence.com/screenshot.png?v=0.6.0)

## Features

- **Rendered Markdown by default** — beautifully formatted output with heading hierarchy, real table grids, lists, task lists, GitHub-style alerts, code blocks, inline styling, links, and blockquotes
- **A comfortable reading width** — text sits in a centred column about 85 characters wide that grows with the text size; choose Narrow, Comfortable, Wide or Full under **Aa** in the toolbar or in **Settings → Appearance**. Wide tables and code blocks scroll sideways instead of getting cut off
- **Image rendering** — local and remote images render in place, including SVG badges at their natural size; broken references degrade to a quiet placeholder
- **Selectable rendered text** — highlight and copy any portion of the rendered document, including selections that span headings, paragraphs, lists, quotes, and code blocks
- **Reader-friendly code blocks** — code is presented with a distinct background, monospace typography, and a language label and Copy button in the corner
- **Source view** — toggle to see raw Markdown at any time, with line numbers and light tinting; switching views keeps your place
- **Multi-file sidebar with an outline** — open multiple files and switch between them, jump to any heading from the outline, which marks the section you're reading, or hide the sidebar for a distraction-free reading experience. Drag its edge to resize it; on narrow windows it opens as a drawer over the page
- **Document switcher and recent files** — the document name in the toolbar lists open and recent documents, with a filter, and opens files or a whole folder of Markdown files
- **Find in document** — `Ctrl+F` (`⌘F` on macOS) opens a floating search box with a match count, next/previous stepping, and highlighted hits in both views
- **Session memory** — the files you had open, the active document, font size, sidebar and its width, view mode, recent files, and window size are restored on the next launch
- **Drag and drop opening** — drop `.md`, `.markdown`, `.txt` and other Markdown files onto the window to open them instantly
- **Fullscreen mode** — `F11` (`⌃⌘F` on macOS) for focused reading
- **Settings** — `Ctrl+,` (`⌘,` on macOS) or **Settings…** in the toolbar's ⋯ menu: default Markdown viewer, session restore, remote images, theme, text size and update checks
- **Adjustable font size** — increase or decrease with `Ctrl+=` / `Ctrl+-`, zoom with `Ctrl+scroll`, reset with `Ctrl+0` (`⌘` on macOS, where only a mouse wheel zooms so trackpad scrolling can't by accident)
- **Curated theme library** — fifteen themes that all render beautifully, from Nightfly and Dracula to Catppuccin and Kanagawa, with polished light-mode support. Readfence can follow your system's light or dark appearance, with a theme for each
- **Automatic updates** — Readfence checks for new releases at launch and every six hours; a quiet banner offers a one-click install that downloads the release, verifies its checksum, swaps it in place (the whole app on macOS), and restarts with your documents reopened
- **⋯ menu** — copy the document as plain text or Markdown, copy its path, show it in Finder or Explorer, open it in your text editor, check for updates, and see the installed version
- **Cross-platform** — Windows, Linux, and macOS
- **Clickable links** — web links open in your browser, heading links scroll to the section, and links to other Markdown files open in Readfence
- **Keyboard shortcuts** — full keyboard control for power users

## Installation

Prebuilt binaries and installers are published on the [GitHub Releases](https://github.com/adamwhiles/readfence/releases/latest) page.

### Windows

Windows releases currently target `x86_64-pc-windows-msvc`.

- Download `readfence-x86_64-pc-windows-msvc.msi` from the latest release and run the installer.
- If you prefer a portable build, download `readfence-x86_64-pc-windows-msvc.zip` and run `readfence.exe` directly.

The MSI is built in the release pipeline with WiX and includes normal Windows installer behavior such as add/remove programs integration.

### macOS

Readfence is a universal app for Apple Silicon and Intel Macs running macOS 11 or later. It is signed with an Apple Developer ID and notarized by Apple, so it opens without a security warning.

Download `Readfence-<version>-macos.dmg` from the [latest release](https://github.com/adamwhiles/readfence/releases/latest), open it, and drag Readfence to Applications.

Or install it from the terminal:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/adamwhiles/readfence/releases/latest/download/readfence-installer.sh | sh
```

The installer puts `Readfence.app` in `/Applications` (or `~/Applications` if you can't write there), so it shows up in Launchpad, Spotlight and Finder's **Open With** menu. It also adds a `readfence` command for the terminal. If you installed an earlier version into `~/.cargo/bin`, that command now starts the app. Earlier versions also move themselves into Applications the next time they update.

### Linux

Linux releases are built for `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`. Install with:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/adamwhiles/readfence/releases/latest/download/readfence-installer.sh | sh
```

The installer puts `readfence` in `~/.local/bin` (or updates an earlier install in `~/.cargo/bin`) and adds Readfence to your app launcher with a desktop entry and icon.

The installer takes `--version X.Y.Z` to install a specific release and `--prefix DIR` to choose where it goes. When piping, pass them after `sh -s --`.

### From source

Requires [Rust](https://rustup.rs) 1.88 or later.

```sh
git clone https://github.com/adamwhiles/readfence
cd readfence
cargo build --release
./target/release/readfence
```

The binary will be at `target/release/readfence` (or `readfence.exe` on Windows).

On macOS, build the app bundle, DMG and updater zip into `target/macos/` with:

```sh
packaging/macos/build-app.sh            # universal; needs: rustup target add aarch64-apple-darwin x86_64-apple-darwin
packaging/macos/build-app.sh --native   # this Mac's architecture only
```

A bare `target/release/readfence` runs fine for development, but documents opened from Finder only reach the app bundle.

### Linux build dependencies

No GTK or other GUI development headers are required. Readfence's file dialog
(`rfd`) uses the [XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/),
and rendering is handled by `iced`/`wgpu`. Just a Rust toolchain and a C
compiler (for a few transitive crates) are needed.

At runtime the **Open** dialog relies on a desktop portal backend, which every
mainstream desktop environment ships by default (e.g. `xdg-desktop-portal-gtk`,
`-kde`, or `-hyprland`).

## Usage

Launch Readfence and choose **Open a Markdown file** (or press `Ctrl+O`, `⌘O` on macOS) to open one or more Markdown files. **Open Folder…** (`Ctrl+Shift+O`, `⇧⌘O`) opens every Markdown file directly inside a folder. Both are also in the document switcher and the ⋯ menu. You can also drag files onto the window to open them directly. Readfence opens `.md`, `.markdown`, `.mdown`, `.mkd`, `.mkdn`, `.mdx` and `.txt` files up to 20 MB.

In rendered view, drag across the document to select exactly the text you need. Selections can cross Markdown block boundaries, and links remain clickable when they are not being selected. `Ctrl+C` (`⌘C`) copies the selection, `Ctrl+A` (`⌘A`) selects the whole document, and **Copy as Plain Text** in the ⋯ menu copies the entire rendered document at once.

Press `Ctrl+F` (`⌘F` on macOS) to search the open document. The search box shows how many hits there are, `Enter` or `F3` moves to the next hit, `Shift+Enter` or `Shift+F3` moves back, and `Esc` closes it. The sidebar's **Outline** lists the document's headings; click one to jump to that section.

At launch Readfence reopens the documents from your last session. Files passed on the command line, double-clicked or opened with "Open with" are added to them and shown first. Turn off **Settings → General → Reopen documents from last time** to start empty instead.

Opening a file while Readfence is already running adds it to that window. macOS always does this; on Windows and Linux it's the **Open files in the existing window** setting, which is on by default.

Clicking a link to a heading (`#install`) scrolls to it. A link to another Markdown file opens it in Readfence, and `guide.md#install` also jumps to that heading. Web and email links open in your browser or mail app. Links to any other local file are shown in Finder, Explorer, or your file manager rather than opened, so a document can't run a program by being clicked. Other link schemes are refused.

### Keyboard shortcuts

| macOS | Windows and Linux | Action |
|---|---|---|
| `⌘O` | `Ctrl+O` | Open file(s) |
| `⇧⌘O` | `Ctrl+Shift+O` | Open a folder |
| `⌘W` | `Ctrl+W` | Close the current document |
| `⌘B` | `Ctrl+B` | Toggle sidebar |
| `⌘U` | `Ctrl+U` | Switch between rendered and source view |
| `⌘F` | `Ctrl+F` | Find in document |
| `Enter` / `⌘G` | `Enter` / `F3` / `Ctrl+G` | Next search hit |
| `⇧Enter` / `⇧⌘G` | `Shift+Enter` / `Shift+F3` / `Ctrl+Shift+G` | Previous search hit |
| `Esc` | `Esc` | Close an open panel, the sidebar drawer, the search box or Settings, or leave fullscreen |
| `⌘C` | `Ctrl+C` | Copy the current selection |
| `⌘A` | `Ctrl+A` | Select the entire document |
| `⌃⌘F` | `F11` | Toggle fullscreen |
| `⌘=` | `Ctrl+=` | Increase font size |
| `⌘-` | `Ctrl+-` | Decrease font size |
| `⌘0` | `Ctrl+0` | Reset font size |
| `⌘` + scroll | `Ctrl` + scroll | Zoom the text |
| `⌘,` | `Ctrl+,` | Open Settings |

### Default Markdown viewer

The first time Readfence runs it offers to become the app that opens `.md` and `.markdown` files. Choose **Set as Default** or **Not now**; it won't ask again. You can change it any time in **Settings → General**, which also shows which app opens Markdown files now.

- **macOS** sets the default straight away, for every Markdown file type, and offers to undo it. It needs Readfence to run from the app in Applications.
- **Linux** uses `xdg-mime`, adding a desktop entry for Readfence first if there isn't one.
- **Windows** doesn't let apps change defaults themselves. Readfence registers itself for Markdown files and opens **Settings → Default apps** at its entry, where you pick it for `.md`.

### Remote images

Images that a document links to on the web are downloaded, four at a time. Turn off **Settings → General → Load remote images** to read without any network requests; this also stops tracking images. Local images always show.

### Themes

Choose a theme under **Aa** in the toolbar or in **Settings → Appearance**. **Mode** picks System, Light or Dark: Readfence remembers one theme for light and one for dark (Catppuccin Latte and Moonfly to start), and on System it switches between them when your operating system does. Your choices are remembered across launches. The list is curated so every theme renders beautifully:

- **Moonfly** — pitch-dark and focused (the default dark theme)
- **Dark** / **Light** — iced defaults
- **Nightfly** — Moonfly's deep navy sibling
- **Dracula** — the popular dark theme
- **Nord** — arctic, north-bluish colour palette
- **Tokyo Night** / **Tokyo Night Storm** — clean dark themes inspired by Tokyo at night
- **Catppuccin Mocha** / **Catppuccin Latte** — soothing pastels, dark and light
- **Gruvbox Dark** — retro groove dark theme
- **Solarized Dark** — precision colours for machines and people
- **Kanagawa Wave** — muted ink tones after Hokusai
- **Oxocarbon** — IBM carbon design inspired
- **Ferra** — warm rosewood and earth tones

Built with the [Elm architecture](https://guide.elm-lang.org/architecture/) pattern as implemented by iced:

- **State** — `App` struct holds all application state
- **Messages** — typed enum describes every possible event
- **Update** — pure state transitions per message
- **View** — declarative UI derived from state

### Dependencies

| Crate | Purpose |
|---|---|
| `iced` | Cross-platform GUI framework, image and SVG rendering |
| `pulldown-cmark` | Markdown parsing |
| `rfd` | Native async file dialogs |
| `open` | Open URLs in the system browser |
| `tokio` | Async file I/O and file watching |
| `image` | Application icon decoding |
| `unicode-width` | Column alignment for copied tables and code-block sizing |
| `ureq` | Remote image downloads, update checks, and release downloads |
| `dirs` | Platform config directory for saved preferences |
| `lzma-rs` / `tar` | Decoding release archives during self-update (`zip` on Windows) |
| `sha2` | Verifying release checksums before installing an update |
| `self-replace` | Swapping the running executable with the updated one |

## Roadmap

### Recently shipped

| Feature | Description |
|---|---|
| ✅ **Table grid rendering** | Tables are laid out as real cells, so emoji, symbols, and fallback fonts can no longer skew the columns |
| ✅ **Session memory** | Open files, the active document, font size, sidebar, view mode, and window size come back on the next launch |
| ✅ **Table of contents panel** | The sidebar's Outline lists every heading with jump-to-section navigation |
| ✅ **Find in document** | `Ctrl+F` search bar with a match count and highlighted hits in rendered and source view |
| ✅ **Zoom with Ctrl+scroll** | Scale the text with the scroll wheel while holding Ctrl; `Ctrl+0` resets |
| ✅ **In-place automatic updates** | Install a new release straight from the update banner — downloaded, checksum-verified, swapped in place, and restarted with your documents reopened |
| ✅ **New toolbar** | Icon toolbar with a document switcher, an **Aa** panel for text and theme, a ⋯ menu, and a floating find box; on macOS it sits in the title bar |
| ✅ **Recent files in the switcher** | The document switcher lists recently opened files, filtered as you type |
| ✅ **Open a folder's files** | Open every Markdown file directly inside a folder at once |
| ✅ **Follow the system theme** | A light and a dark theme, switched with the system's appearance |
| ✅ **About menu** | Installed version, manual update checks, and a link to the GitHub page, in the ⋯ menu |
| ✅ **Comfortable reading width** | A centred text column that grows with the text size, adjustable from Narrow to Full; wide tables and code blocks scroll sideways |
| ✅ **Rendering overhaul** | Aligned tables, real bullets, inline bold/italic/code, task lists, alerts, and a tuned reading rhythm |
| ✅ **Image rendering** | Local and remote images render in place, including SVG badges at natural size |
| ✅ **Curated themes + memory** | Fifteen polished themes with proper light-mode support; your choice persists across launches |
| ✅ **Update notifications** | A quiet banner when a newer release ships, checked at launch and every six hours |
| ✅ **Auto-reload on file change** | Watches open files and reloads instantly when saved — live preview alongside your editor |
| ✅ **Drag and drop to open** | Drop Markdown or text files onto the window to open them without using the file dialog |
| ✅ **Selectable rendered documents** | Select and copy text across rendered block boundaries while retaining clickable links |
| ✅ **Reader metadata** | The status bar shows the word count, estimated reading time, and how far through the document you are |

### On the radar

| Feature | Description |
|---|---|
| **Folder browsing** | Open a whole directory as a tree in the sidebar that follows files being added, renamed and removed |
| **YAML front matter support** | Detect and display front matter (Hugo, Jekyll, Obsidian) cleanly instead of as raw text |

Have a feature request? [Open an issue](https://github.com/adamwhiles/readfence/issues) to discuss it.

## Contributing

Contributions are welcome. Please open an issue to discuss significant changes before submitting a pull request.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/my-feature`)
3. Commit your changes (`git commit -m 'Add my feature'`)
4. Push to the branch (`git push origin feature/my-feature`)
5. Open a pull request

## License

MIT — see [LICENSE](LICENSE) for details.

Readfence bundles the [Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) typefaces, both under the SIL Open Font License 1.1. Their licenses are in [assets/fonts](assets/fonts).
