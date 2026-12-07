# Changelog

## 0.6.1 - 2026-12-06

### Fixes

- An image Readfence can't draw, such as a corrupt file or a video linked as an image, now shows its alt text as a placeholder instead of an empty gap. This applies to local and remote images
- Quotes inside quotes are indented with one bar per level, so nesting is visible
- Footnotes work: references become numbered links ([1], [2], …) in the order they appear, the notes move to the end of the document under a rule, and each note has a ↩ link back to where it was referenced
- A code block's language label and Copy button no longer cover a long first line; the code starts below them when it would reach that far

## 0.6.0 - 2026-12-05

### A real Mac app

- Readfence on macOS is now `Readfence.app`, with a proper Mac icon. The installer puts it in Applications, so it shows up in Launchpad, Spotlight and Finder's **Open With** menu
- Documents opened from Finder (double-click, **Open With**, dragging onto the Dock icon, `open -a Readfence file.md`) now open in Readfence, joining the documents already open
- A full menu bar: File, Edit, View, Window and Help, with the usual shortcuts, About, Check for Updates, Hide, Minimize and Full Screen
- Quitting from the Dock or by logging out saves your session, as quitting from the window already did
- Releases include a DMG and a universal (Apple Silicon and Intel) app

### Settings and default viewer

- A Settings page (`⌘,` / `Ctrl+,`, **Settings…** in the toolbar's ⋯ menu, or **Readfence → Settings…** on macOS) with General, Appearance, Updates, Shortcuts and About sections. Changes apply immediately
- Readfence offers once to become the default app for Markdown files. On macOS and Linux it sets the default directly, with Undo on macOS; on Windows it registers itself and opens the Default Apps page. The setting and the current default app are always in Settings → General
- Files opened from outside Readfence join the session instead of replacing it. Turning off **Reopen documents from last time** starts with an empty window
- On Windows and Linux, opening a file while Readfence is running hands it to the open window, which comes to the front, instead of starting a second copy. This can be turned off
- **Load remote images** can be turned off to read without network requests. Downloads run four at a time, and an image that failed is tried again when its document is reopened
- Automatic update checks can be turned off
- Settings are saved in one `settings` file next to `session`. The theme moves into it from the old `theme` file automatically
- The toolbar's Fullscreen button is gone; fullscreen is still `F11` / `⌃⌘F` and **View → Enter Full Screen** on macOS

### A quieter, more readable layout

- Text sits in a centred column about 85 characters wide that grows with the text size, instead of stretching across the window. Choose Narrow, Comfortable, Wide or Full under **Aa** in the toolbar or in Settings → Appearance; the source view uses the same column
- Documents read on the theme's own background, without the card around them. The header card, the brand block, the sidebar's subtitles and counters, and the repeated status-bar items are gone; the status bar shows messages, the word count, the reading time and how far through the document you are
- One toolbar row at every window size. Below 720 pt the sidebar becomes a drawer over the page and the margins shrink, so a 520 pt window still has a usable column. Controls that need a document are disabled until one is open
- Secondary text, links, markers and search hits use colours checked for contrast in every theme, and a test asserts it. Hovered, pressed, selected and disabled controls look consistent everywhere
- The text size goes down to 12 and actually shrinks the text below 15; **Aa** shows it as a percentage, which resets it when clicked. On macOS only a mouse wheel zooms with ⌘, so trackpad momentum can't zoom by accident
- List items hang: wrapped lines line up under the text, not the bullet, and copying a list keeps its bullets and numbers
- Sidebar rows are one line each, with the close button on the active row and under the pointer, and the full path in a tooltip. The outline indents from the document's top heading level instead of from H1
- Code blocks lost their header strip; the language and a Copy button sit in the corner, and the button says "Copied" right there. Table columns take the width of their content and wide tables scroll sideways
- The welcome screen is just the mark, **Open a Markdown file**, and a link to the keyboard shortcuts. Dragging files over the window shows a drop target, and files that couldn't be opened are reported on the welcome screen too
- Search hits no longer turn bold, so lines don't re-wrap as you step through them
- A dismissed update banner stays dismissed for that version after restarting

### A new toolbar

- The toolbar is one row of icons with tooltips: show or hide the sidebar, the document switcher, Rendered/Source, find, **Aa** and a ⋯ menu. On macOS it is the title bar too, beside the window buttons; drag its empty space to move the window, and double-click it to zoom
- The document switcher lists the open documents and up to six recent ones, with a filter field; Enter opens the first match. **Open File…** and **Open Folder…** are there too
- **Open Folder…** (`⇧⌘O` / `Ctrl+Shift+O`, also in the File menu on macOS) opens every Markdown file directly inside a folder, up to 100
- **Aa** holds the text size, reading width, theme mode and theme. Theme mode is System, Light or Dark: System follows the operating system's appearance as it changes, and Readfence remembers one theme for light and one for dark (Catppuccin Latte and Moonfly to start). A theme from an earlier version is kept, with the mode fixed to its tone
- The ⋯ menu has Open, the copy commands (**Copy as Plain Text**, **Copy Markdown Source**, **Copy File Path**), **Reveal in Finder** (**Show in Explorer** on Windows, **Show in File Manager** on Linux), **Open in Editor**, Settings, keyboard shortcuts, **Check for Updates…** and About. A manual update check always says what it found. Below 720 pt, **Text and Theme…** stands in for **Aa**
- Find is a floating pill at the top right, with the hit count, previous/next, and a "No results" state. Stepping through hits in code blocks and in the source view scrolls to the hit's line
- Escape closes, in order, an open panel, the drawer, find, Settings and fullscreen

### Sidebar

- Below 720 pt the sidebar opens as a drawer over the page, with a scrim behind it; choosing a document or a heading closes it
- Drag the sidebar's edge to make it 180 to 360 pt wide. The width is remembered
- The outline marks the section you are reading, in both views
- Opening the drawer, docking the sidebar, opening a panel or resizing no longer resets the page's scroll position

### Source view

- Line numbers, which stay beside the right line when long lines wrap
- Light Markdown tinting: heading and link text in the accent colour, and markers, link targets and code dimmed
- Switching between Rendered and Source keeps your place: the other view opens at the same part of the document, or at the current search hit

### Installing and updating

- The one-line installer for macOS and Linux is now Readfence's own. On macOS it installs the app and a `readfence` command; on Linux it also adds a desktop entry and icon so Readfence appears in your app launcher
- On macOS, updates replace the whole app, keeping its code signature intact. Copies installed by earlier versions into `~/.cargo/bin` move themselves into Applications on their next update and leave a `readfence` command behind
- An update can't run from a temporary location (an app opened straight from a download); Readfence says to move it to Applications first
- The macOS app and DMG are signed with an Apple Developer ID and notarized by Apple, so the DMG opens without a security warning
- On Windows, `readfence.exe` and the MSI are signed, so Windows shows a verified publisher instead of an unknown-publisher warning
- Every download comes with a signed build-provenance attestation, which you can check with `gh attestation verify <file> -R adamwhiles/readfence`

### Links

- Links to headings in the same document (`#details-section`) scroll to that heading, using GitHub's heading-anchor rules
- Links to other Markdown files open them in Readfence, or switch to them if they're already open, and `other.md#install` jumps to that heading
- Links to any other local file (scripts, programs, folders) are shown in Finder, Explorer, or the file manager. They are no longer opened or run
- Links with other schemes (`javascript:`, `vbscript:`, custom app schemes) are refused with a notice, and a link to a missing file says so in the status bar
- Percent-encoded and `file://` paths now work in links and image sources, so `my%20pic.svg` finds `my pic.svg`

### Keyboard and window

- On macOS shortcuts use `⌘` instead of `Ctrl`, and fullscreen is `⌃⌘F`. The welcome screen shows the right keys for each platform
- New shortcuts: `⌘W`/`Ctrl+W` closes the current document, `⌘U`/`Ctrl+U` switches between rendered and source view, and `⌘G`/`Ctrl+G` (with `Shift` to go back) steps through search hits
- Shortcuts work with Caps Lock on or with Shift held
- Clicking the view segment that's already selected no longer flips to the other view
- Closing a document keeps the one you were reading active instead of jumping to a neighbor, and opening a file that's already open switches to it
- Fullscreen state follows the window even when it's changed from the title bar, `Esc` leaves fullscreen, and the saved window size is no longer replaced by the fullscreen size

### Typography

- Readfence now ships its own fonts, Inter for text and JetBrains Mono for code, so documents look the same everywhere. On macOS bold text and headings no longer fall back to a monospace font

### Opening files

- `.mdown`, `.mkd`, `.mkdn` and `.mdx` files open alongside `.md`, `.markdown` and `.txt`
- Files that can't be opened (an unsupported type, a folder, a missing file, or over the new 20 MB limit) are reported in the status bar instead of being skipped silently, including documents from the last session that are gone
- Files that aren't valid UTF-8 open with the bad bytes replaced instead of failing, and a leading byte-order mark is dropped
- Live reload now always updates the document that changed, even after other documents are opened or closed
- Local images are decoded once and cached instead of on every redraw

### Project

- Continuous integration runs `cargo fmt`, `clippy` with warnings as errors, and the test suite on Linux, macOS and Windows, and checks the minimum Rust version
- The minimum supported Rust version is now declared as 1.88
- Removed the unused Flatpak packaging and the app's Flatpak-only update handling

## 0.5.0 - 2026-09-04

- Tables now render as a real grid of cells instead of monospace text, so columns stay aligned no matter which glyphs (emoji, symbols, fallback fonts) the cells contain; inline bold, italic, code, links, and strikethrough render inside cells, and links in cells are clickable
- Readfence remembers your session: the documents you had open, which one was active, the font size, the sidebar and view mode, and the window size all come back on the next launch (files passed on the command line take precedence)
- New Outline section in the sidebar lists the document's headings; click one to jump to that section
- Find in document: `Ctrl+F` opens a search bar with a match count, `Enter`/`Shift+Enter` and `F3`/`Shift+F3` step through hits, `Esc` closes it; hits are highlighted in both the rendered and source views
- Zoom with `Ctrl+scroll`; `Ctrl+0` resets the text size
- Copying is more forgiving: `Ctrl+C` and `Ctrl+A` work in the reading view even when no block has keyboard focus, select-all now shows the selection in every block, clicking a block clears stale selections elsewhere, copied list items and quote lines keep their line breaks, and the status bar confirms what was copied
- `Esc` also closes the About menu

## 0.4.2 - 2026-08-26

- Readfence can now install updates in place: the update banner's Install button downloads the new release, verifies its checksum, swaps the executable, and offers a one-click restart that reopens your documents
- New About menu in the toolbar with the installed version, manual update checks, and a link to the GitHub page
- Flatpak and other store-managed installs continue to update through the store; the in-app installer is hidden there

## 0.4.1 - 2026-08-25

- The reading view now fills the width of the window instead of being capped at a narrow column
- Wide tables and code blocks scroll horizontally instead of being cut off at the edge of the page

## 0.4.0 - 2026-07-18

The biggest Readfence release yet: a full rendering overhaul, image support, a curated theme system, and update notifications.

### Rendering

- **Tables** render as aligned columns with bold headers, honoring `:---:` / `---:` alignment, instead of collapsing into misaligned plain text
- **Inline styling** now renders: `**bold**`, `*italic*`, inline `code`, and `~~strikethrough~~` inside any block, including list items, quotes, and table cells
- **Lists** get real bullets (`•`/`◦`/`▪` by nesting depth), accent-colored markers, correct nesting, and tighter item spacing; task lists show proper checkboxes
- **Blockquotes** carry an accent bar over a soft tint; GitHub-style alerts (`> [!NOTE]` etc.) get a bold accent label
- **Headings** are bold with a clear size ramp; H1/H2 get hairline underlines
- Comfortable reading line-height, a capped text measure on wide windows, and a tuned vertical rhythm throughout
- Fixed: nested lists losing the parent item's text, stray indentation in table rows, YAML front matter leaking into documents

### Images

- Local images referenced by relative or absolute path render in place at natural size, never upscaled
- Remote images download asynchronously and swap in when ready
- SVG support, including README badges at their natural size
- Broken references degrade to a quiet placeholder

### Themes and app polish

- Theme list curated to fifteen palettes that all render well; low-quality combinations removed
- Light themes now read like proper documents: white page on a grey canvas with softer shadows
- Your theme choice is saved and restored on the next launch; first launch defaults to Moonfly
- Styled theme picker, slim rounded scrollbars, and a responsive toolbar that adapts down to small windows (with a sensible minimum window size)

### Updates

- Readfence now checks GitHub releases at launch and every six hours, showing a quiet banner with a one-click jump to the download page when a newer version is available
- Dismissing a notice silences that version for the session; Flatpak installs rely on the store and skip the check

## 0.3.4 - 2026-07-09

- Open files passed on the command line or via a file-manager "Open with" action
- Register a desktop entry and icon, and associate Markdown files with Readfence
- Initial Flatpak packaging

## 0.3.3 - 2026-07-08

- Reworked the Markdown rendering pipeline
- Improved the visual presentation of rendered documents
