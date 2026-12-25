#!/bin/bash
# Build Wireframe on another Linux machine over the tailnet and install it there.
#
#   scripts/deploy-linux.sh            # the laptop, omac@aurora
#   scripts/deploy-linux.sh user@host  # somewhere else
#
# Development happens on this machine; the other one is only a target. The
# working tree (uncommitted work included) is copied over, built there, and
# the binary is put in ~/.local/bin with an app-launcher entry. Cargo's build
# directory stays on that machine, so the first deploy takes several minutes
# and later ones a minute or two.
#
# Nothing in the vault is touched: Syncthing already syncs it, and the index
# is per-machine and rebuilds itself.
#
# Overrides: WIREFRAME_HOST, WIREFRAME_REMOTE_SRC.

set -euo pipefail

main() {
  local host="${1:-${WIREFRAME_HOST:-omac@aurora}}"
  local src="${WIREFRAME_REMOTE_SRC:-.wireframe/src}"   # relative to the remote home
  local here
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

  ssh -o BatchMode=yes -o ConnectTimeout=10 "$host" true 2>/dev/null ||
    die "Can't reach $host over SSH. On that machine: sudo systemctl enable --now sshd, then ssh-copy-id $host from here."

  say "Copying the source to $host…"
  # --delete so a file deleted here doesn't linger there. Excluded paths are
  # per-machine and rsync leaves them alone (target/ is the build cache).
  rsync -a --delete \
    --exclude .git \
    --exclude node_modules \
    --exclude .svelte-kit \
    --exclude /build \
    --exclude /src-tauri/target \
    --exclude /src-tauri/binaries \
    "$here/" "$host:$src/"

  say "Building on $host…"
  ssh "$host" REMOTE_SRC="$src" bash -s <<'REMOTE'
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$HOME/$REMOTE_SRC"

missing=""
for p in base-devel webkit2gtk-4.1 libappindicator-gtk3 librsvg openssl nodejs npm; do
  pacman -Qq "$p" >/dev/null 2>&1 || missing="$missing $p"
done
command -v cargo >/dev/null 2>&1 || missing="$missing rustup(+ rustup default stable)"
[ -z "$missing" ] || {
  printf 'Missing on this machine:%s\nInstall with: sudo pacman -S --needed%s\n' "$missing" "$missing" >&2
  exit 1
}

# npm ci takes a while, so only when the lock file actually changed. The stamp
# lives outside the source tree, which rsync --delete rewrites every time.
stamp="$HOME/.wireframe/npm-ci-stamp"
mkdir -p "$(dirname "$stamp")"
lock="$(sha256sum package-lock.json | cut -d' ' -f1)"
if [ ! -d node_modules ] || [ "$(cat "$stamp" 2>/dev/null)" != "$lock" ]; then
  npm ci --no-audit --no-fund --loglevel=error
  printf '%s' "$lock" > "$stamp"
fi

# --no-bundle: a .deb or AppImage would only be unpacked again on Arch.
npm run tauri build -- --no-bundle

bin="src-tauri/target/release/wireframe"
[ -x "$bin" ] || { echo "The build didn't produce $bin." >&2; exit 1; }

mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" \
  "$HOME/.local/share/icons/hicolor/128x128/apps"
# Copy then rename: a running copy keeps the old inode and carries on, so
# there's no need to quit the app before deploying.
cp "$bin" "$HOME/.local/bin/.wireframe.new"
chmod 755 "$HOME/.local/bin/.wireframe.new"
mv -f "$HOME/.local/bin/.wireframe.new" "$HOME/.local/bin/wireframe"
cp src-tauri/icons/128x128.png "$HOME/.local/share/icons/hicolor/128x128/apps/wireframe.png"

cat > "$HOME/.local/share/applications/wireframe.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Wireframe
Comment=Topic-tree notes for investigations
Exec=$HOME/.local/bin/wireframe
Icon=wireframe
Terminal=false
Categories=Office;
StartupWMClass=wireframe
DESKTOP
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "Installed $(du -h "$HOME/.local/bin/wireframe" | cut -f1) binary in ~/.local/bin."
REMOTE

  say "Done. Wireframe is installed on $host; it's in the app launcher, or run wireframe."
}

say() { printf '\n\033[1m%s\033[0m\n' "$*"; }
die() {
  printf '\n\033[31m%s\033[0m\n' "$*" >&2
  exit 1
}

main "$@"
