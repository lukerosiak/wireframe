# Developing Wireframe

How to build Wireframe and work on it. To just install and use it, see the
[README](README.md).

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
