# Wireframe

A simple desktop app for keeping notes and gathering evidence in a sprawling investigation. Do you have a giant Word document with a bunch of sections that you constantly jump around in – or in the alternative, a bunch of separate notes files where you have to remember which to re-open? Wireframe fixes that.

Point it at a directory for a given project and start taking notes. You organize your notes as a tree of **topics**, which can link to other topics via **references**. You'll never need to jump around in different windows and documents again.

Anytime you want to go off on a tangent or provide more granular detail about something within the topic, just type `##` and then a title/heading. The #s create the tree branching. This turns all your notes into an outline you can navigate using the left sidebar. 

You can click a sub-topic on the outline to open it like a standalone file, or click higher up the tree to view it as one long document. More commonly, I press CMD-G for global search, and type any text. It will search all your notes *and* any PDFs, Word documents, etc stored in the `wireframe/Documents` directory of your project folder. (CMD-F only searches what's open on the screen.)

You can open two panes side-by-side, by right-clicking on a topic in the outline, or holding SHIFT while you click.

The text is stored as Markdown, meaning it's deliberately simple and strips out Word formatting cruft, wacky fonts, etc. Everything is stored as simple text files on your local computer – nothing hits the cloud. Everything is constantly auto-saved.

You can paste in screenshots and it will show you thumbnails of them in your document, while also storing full-size versions. 

It might look like this:

```
# Acme Corp

Acme is a corrupt company. <All your general notes about Acme here, as long as you want>

## Executives <two #s means we're creating a sub-directory under Acme>

### CEO Joe Smith

Born January 9, 1960. <drag in a picture>

### CFO Jane Allen

From Talahassee, Florida

-> Reference: Talahassee properties <drag a topic from the sidebar to link to it here. We know that not everything is just a sub-topic of something else; sub-topics also inter-relate to each other in various ways>

# Talahassee properties

## 123 Main St

A dead body was found here [] <type `[]` to add a footnote. Footnotes avoid bogging down your document with stuff you want to store, but not distract you. Footnote text is hidden unless you click the footnote.>

-> Reference: 123-Main-tax-record.pdf <store PDFs in the Documents directory of your folder and they automatically appear as topics, so you can drag them in as a reference>

<- Referenced by: CFO Jane Allen <when Topic A references Topic B, it automatically makes note of that in Topic B. You can use this as tagging of sorts.>

```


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

## Installing on Windows

Download `Wireframe_…_x64-setup.exe` from the [latest release](https://github.com/lukerosiak/wireframe/releases/latest) and run it. It installs for you alone, with no administrator password, and fetches Microsoft's WebView2 if the PC doesn't have it (Windows 10 and 11 usually do).

The installer isn't code-signed, so Windows SmartScreen says it "protected your PC". Click **More info**, then **Run anyway**.

Reading PDFs, OCR and Word files need nothing else: PDFs are read with PDFium (Chrome's PDF engine, included), and scans with Windows' own OCR, which reads the languages installed in Windows (Settings → Time & language → Language & region). Exporting to Word, HTML or PDF needs pandoc: `winget install --id JohnMacFarlane.Pandoc`.

## Building and running

You need Node.js (24 or later, for the tests), Rust (via rustup) and Tauri's system dependencies. Word, OpenDocument and RTF files are read in Rust on every platform. On macOS, PDFs and OCR use the system's own PDFKit and Vision; on Windows, PDFium (downloaded by the build) and Windows' OCR. On Linux, poppler and tesseract do that; anything missing just means that file type isn't extracted.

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

**Windows**

Install the [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (the "Desktop development with C++" workload), then:

```powershell
winget install Rustlang.Rustup OpenJS.NodeJS.LTS
```

Then, on any platform:

```sh
npm install
npm run tauri dev      # run the app
npm run tauri build    # build a release bundle
```

On Wayland with NVIDIA, webkit2gtk can crash at launch; the app sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` for itself on Linux to avoid this.


## Architecture

Built with Tauri 2, SvelteKit (Svelte 5) and CodeMirror 6. It runs on macOS, Windows and Linux (developed on macOS and Omarchy / Hyprland).

## Development

```sh
npm run check                      # Svelte and TypeScript type check
npm test                           # frontend unit tests (Node's test runner)
cd src-tauri && cargo test --lib   # backend tests
```

- The tutorial's screenshots are taken from the real UI with a fake backend: run `npm run dev`, then `npm run shots`.
- GitHub Actions runs the checks and tests on macOS, Windows and Linux for every push (`.github/workflows/ci.yml`). Pushing a tag like `v0.2.0` builds the Windows installer into a draft release (`release.yml`); set the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` first.
- The PDFium test runs on Windows, or anywhere `WIREFRAME_PDFIUM` points at a PDFium library.
