#!/bin/bash
# Install or update Wireframe on a Mac.
#
#   curl -fsSL https://raw.githubusercontent.com/lukerosiak/wireframe/main/scripts/install-mac.sh | bash
#
# It builds the app from source on this Mac, so it isn't blocked as an
# "unidentified developer" download, puts Wireframe.app in ~/Applications
# with a shortcut on the Desktop, and opens it. Run the same command again
# to update. Nothing needs an administrator password.
#
# What it installs, if missing:
#   - Apple's command line tools (git and compilers; macOS shows a dialog)
#   - Rust, in ~/.cargo and ~/.rustup
#   - Node.js, privately in ~/.wireframe/node, unless a recent one is installed
# The source and the build live in ~/.wireframe/src (a few GB; don't edit
# files there: updates overwrite them).
#
# Overrides, for testing: WIREFRAME_REPO, WIREFRAME_BRANCH, WIREFRAME_HOME,
# WIREFRAME_APPS, WIREFRAME_DESKTOP, and WIREFRAME_NO_OPEN=1 to not open it.

set -euo pipefail

# Everything is inside main(), so bash reads the whole script before running
# any of it (it arrives through a pipe, and a step reading stdin would eat it).
main() {
  local repo="${WIREFRAME_REPO:-https://github.com/lukerosiak/wireframe.git}"
  local branch="${WIREFRAME_BRANCH:-main}"
  local home="${WIREFRAME_HOME:-$HOME/.wireframe}"
  local apps="${WIREFRAME_APPS:-$HOME/Applications}"
  local desktop="${WIREFRAME_DESKTOP:-$HOME/Desktop}"
  local src="$home/src"

  [ "$(uname -s)" = Darwin ] || die "This installer is for macOS."
  mkdir -p "$home"

  # ---- Apple's command line tools -----------------------------------------
  if ! xcode-select -p >/dev/null 2>&1; then
    say "Installing Apple's command line tools. Click Install in the window that opens; it takes a few minutes."
    xcode-select --install >/dev/null 2>&1 || true
    local waited=0
    until xcode-select -p >/dev/null 2>&1; do
      sleep 10
      waited=$((waited + 10))
      [ "$waited" -lt 3600 ] || die "The command line tools still aren't installed. Install them, then run this again."
    done
  fi

  # ---- Rust ------------------------------------------------------------------
  export PATH="$HOME/.cargo/bin:$PATH"
  if ! command -v cargo >/dev/null 2>&1; then
    say "Installing Rust…"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
  fi

  # ---- Node.js ---------------------------------------------------------------
  export PATH="$home/node/bin:$PATH"
  if ! node_ok; then
    say "Installing Node.js (just for Wireframe)…"
    install_node "$home"
    node_ok || die "Node.js didn't install properly."
  fi

  # ---- The source ------------------------------------------------------------
  if [ -d "$src/.git" ]; then
    say "Fetching the latest version…"
    git -C "$src" fetch --quiet --depth 1 origin "$branch"
    git -C "$src" reset --quiet --hard FETCH_HEAD
  else
    say "Downloading Wireframe…"
    git clone --quiet --depth 1 --branch "$branch" "$repo" "$src"
  fi

  # ---- Build -----------------------------------------------------------------
  say "Building Wireframe. The first time takes 5–15 minutes; updates are quicker."
  cd "$src"
  npm ci --no-audit --no-fund --loglevel=error
  npm run tauri build -- --bundles app
  local built="$src/src-tauri/target/release/bundle/macos/Wireframe.app"
  [ -d "$built" ] || die "The build didn't produce Wireframe.app."

  # ---- Install ---------------------------------------------------------------
  # Replacing the app under a running copy could lose its last few seconds of
  # typing, so wait for it to be quit rather than killing it.
  mkdir -p "$apps"
  local target="$apps/Wireframe.app"
  if pgrep -f "$target/Contents/MacOS/wireframe" >/dev/null 2>&1; then
    say "Wireframe is open. Quit it (⌘Q) to finish updating…"
    while pgrep -f "$target/Contents/MacOS/wireframe" >/dev/null 2>&1; do sleep 2; done
  fi
  if [ -d "$target" ]; then rm -rf "$target"; fi
  ditto "$built" "$target"
  # Let Spotlight and Launchpad know about it.
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$target" >/dev/null 2>&1 || true
  if [ -d "$desktop" ]; then ln -sfn "$target" "$desktop/Wireframe"; fi

  say "Done. Wireframe is in $apps, with a shortcut on your Desktop."
  if ! command -v pandoc >/dev/null 2>&1 && [ ! -x /opt/homebrew/bin/pandoc ] && [ ! -x /usr/local/bin/pandoc ]; then
    printf '%s\n' "Exporting to Word, HTML or PDF needs pandoc (https://pandoc.org/installing.html). Everything else works without it."
  fi
  [ -n "${WIREFRAME_NO_OPEN:-}" ] || open "$target"
}

say() { printf '\n\033[1m%s\033[0m\n' "$*"; }
die() {
  printf '\n\033[31m%s\033[0m\n' "$*" >&2
  exit 1
}

# Node 20.19+ or 22.12+ (what Vite needs).
node_ok() {
  command -v node >/dev/null 2>&1 &&
    node -e 'const [a,b]=process.versions.node.split(".").map(Number);process.exit(a>22||(a===22&&b>=12)||(a===20&&b>=19)?0:1)' 2>/dev/null
}

# The current Node 22 release, checked against its published checksum.
install_node() {
  local home="$1" arch base list file tmp
  arch="$(uname -m)"
  [ "$arch" = arm64 ] || arch=x64
  base="https://nodejs.org/dist/latest-v22.x"
  list="$(curl -fsSL "$base/SHASUMS256.txt")"
  file="$(printf '%s\n' "$list" | awk '{print $2}' | grep -E "^node-v[0-9.]+-darwin-$arch\.tar\.gz$" | head -1)"
  [ -n "$file" ] || die "Couldn't find a Node.js download for this Mac."
  tmp="$(mktemp -d)"
  curl -fsSL "$base/$file" -o "$tmp/$file"
  (cd "$tmp" && printf '%s\n' "$list" | grep " $file\$" | shasum -a 256 -c --status) || die "The Node.js download didn't match its checksum."
  rm -rf "$home/node.new"
  mkdir -p "$home/node.new"
  tar -xzf "$tmp/$file" -C "$home/node.new" --strip-components 1
  rm -rf "$home/node"
  mv "$home/node.new" "$home/node"
  rm -rf "$tmp"
}

main "$@"
