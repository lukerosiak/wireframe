# Wireframe

A desktop app for keeping notes and gathering evidence in a sprawling investigation. Notes are a tree of **topics** written in Markdown, with **references** between them, and a **Documents** section that holds your source files (PDFs, Word files, and so on) and makes their text searchable.


## What it does

- **Topics as a tree.** Each topic has a title, a Markdown body and sub-topics. A pane shows a topic and everything under it as one continuous page. Typing `# ` at the start of a line splits the topic there (`## ` makes a sub-topic); Backspace at the start of a title merges it back.
- **Outline sidebar.** Click a topic to open it on the left, Shift-click to open it in a second pane on the right. Drag to move or reorder, and filter it from the box at the bottom.
- **References.** Drag a topic from the outline into a page to reference it. References show as collapsible cards, and the referenced topic lists what points back to it. Drag a card's grip to move it.
- **Documents.** Files dropped into the vault's `docs/` folder appear under the Documents topic. Their text is extracted (with OCR for scanned PDFs under 20 pages) and included in search. They can be referenced from topics like any other topic, and renamed from the outline.
- **Images.** Paste a screenshot or drop an image file onto a page. You're asked for a title and source, and the image is saved in `images/`.
- **Writing.** Live preview of links, bold, italic, code and tables. Footnotes (type `[]`). Pasting from web pages and Word is converted to Markdown, and headings in pasted text become sub-topics.
- **Search and find.** ⌘/Ctrl-G searches everything (topics and document text). ⌘/Ctrl-F finds within the current pane.
- **History and sync.** Revision history per topic, Syncthing conflict handling, and export of a topic and its sub-topics to Markdown, HTML, Word or PDF (via pandoc).

The tutorial (⌘/Ctrl-T, and on first launch) walks through all of this with screenshots, and the **Help** button at the bottom of the outline lists every keyboard shortcut.

## Your data

When the app starts you choose a folder. Wireframe keeps everything in a `wireframe/` folder inside it:

```
wireframe/
  topics/      one Markdown file per topic (a small header, then the body)
  docs/        your source documents; put files here
  docs-text/   text extracted from them
  images/      pasted and dropped images
  history/     earlier versions of topics
```

(Vaults created before the app was renamed from Treemap keep a `treemap/` folder, and it goes on working.)

It's all plain files, so the folder can be synced between machines (it's designed for Syncthing) and read without the app. The search index is kept outside the folder, in the app's data directory, and is rebuilt when needed.

## Installing on a Mac

Paste this into Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/lukerosiak/wireframe/main/scripts/install-mac.sh | bash
```

It installs what's needed to build the app (Apple's command line tools, Rust and Node.js; no administrator password), builds Wireframe on your Mac, puts it in your Applications folder with a shortcut on the Desktop, and opens it. Run the same command again to update. The first build takes 5–15 minutes.

Building it on your own Mac is what lets it open without Apple's "unidentified developer" warning, since nothing is downloaded as an app. Reading PDFs, OCR and Word files use what's built into macOS. Exporting to Word, HTML or PDF needs [pandoc](https://pandoc.org/installing.html).

## Building and running

You need Node.js, Rust (via rustup) and Tauri's system dependencies. On macOS, text extraction and OCR use the system's own PDFKit, Vision and `textutil`, and the command-line tools below are optional extras. On Linux they do the extracting; anything missing just means that file type isn't extracted.

**macOS**

```sh
xcode-select --install
brew install node rustup poppler tesseract pandoc
rustup default stable
```

**Arch Linux / Omarchy**

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 libappindicator-gtk3 librsvg openssl \
  rustup nodejs npm poppler tesseract tesseract-data-eng pandoc-cli
rustup default stable
```

Then:

```sh
npm install
npm run tauri dev      # run the app
npm run tauri build    # build a release bundle
```

On Wayland with NVIDIA, webkit2gtk can crash at launch. The `tauri` npm script sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` to avoid this.


## Architecture

Built with Tauri 2, SvelteKit (Svelte 5) and CodeMirror 6. It runs on macOS and Linux (developed on Omarchy / Hyprland).

## Development

```sh
npm run check                      # Svelte and TypeScript type check
npm test                           # frontend unit tests (Node's test runner)
cd src-tauri && cargo test --lib   # backend tests
```

- [SPECS.md](SPECS.md) is the original request (from when the app was called Treemap).
- The tutorial's screenshots are taken from the real UI with a fake backend: run `npm run dev`, then `npm run shots`.
