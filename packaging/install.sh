#!/bin/sh
# Readfence installer for macOS and Linux.
#
#   curl --proto '=https' --tlsv1.2 -LsSf \
#     https://github.com/adamwhiles/readfence/releases/latest/download/readfence-installer.sh | sh
#
# macOS: installs Readfence.app into /Applications (or ~/Applications when
#   that isn't writable) and a `readfence` command that starts it. An older
#   install in ~/.cargo/bin becomes that command.
# Linux: installs the `readfence` binary into ~/.local/bin (or updates an
#   older install in ~/.cargo/bin) plus a desktop entry and icon, so it shows
#   up in the app launcher.
#
# Options (pass after `sh -s --` when piping):
#   --version X.Y.Z   install that release instead of the latest
#   --prefix DIR      macOS: install Readfence.app into DIR
#                     Linux: install the binary into DIR

set -eu

REPO="adamwhiles/readfence"
APP_ID="com.readfence.Readfence"

VERSION=""
PREFIX=""
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
    --prefix) PREFIX="${2:?--prefix needs a value}"; shift 2 ;;
    -h|--help) sed -n '2,19p' "$0" 2>/dev/null || true; exit 0 ;;
    *) echo "readfence-installer: unknown option $1" >&2; exit 2 ;;
  esac
done

say() { printf 'readfence-installer: %s\n' "$*"; }
fail() { printf 'readfence-installer: error: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "this installer needs '$1'"; }

need curl
need uname
need mktemp

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT INT TERM

# READFENCE_RELEASE_BASE points at a folder of release files instead of
# GitHub, for testing the installer against a local build.
CURL_PROTO="--proto =https --tlsv1.2"
if [ -n "${READFENCE_RELEASE_BASE:-}" ]; then
  BASE="$READFENCE_RELEASE_BASE"
  TAG="${VERSION:-local}"
  CURL_PROTO=""
elif [ -z "$VERSION" ]; then
  # The latest-release page redirects to /releases/tag/<tag>.
  url="$(curl --proto '=https' --tlsv1.2 -fsSLI -o /dev/null -w '%{url_effective}' \
    "https://github.com/$REPO/releases/latest")" || fail "couldn't reach GitHub"
  TAG="${url##*/tag/}"
  [ "$TAG" != "$url" ] || fail "couldn't find the latest release"
  BASE="https://github.com/$REPO/releases/download/$TAG"
else
  TAG="$VERSION"
  BASE="https://github.com/$REPO/releases/download/$TAG"
fi

download() {
  # shellcheck disable=SC2086 # CURL_PROTO is deliberately split.
  curl $CURL_PROTO -fsSL "$BASE/$1" -o "$TMP/$1" || fail "couldn't download $1 from release $TAG"
  # shellcheck disable=SC2086
  curl $CURL_PROTO -fsSL "$BASE/$1.sha256" -o "$TMP/$1.sha256" || fail "couldn't download $1.sha256"
  expected="$(cut -d ' ' -f 1 < "$TMP/$1.sha256")"
  if command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$TMP/$1" | cut -d ' ' -f 1)"
  else
    need sha256sum
    actual="$(sha256sum "$TMP/$1" | cut -d ' ' -f 1)"
  fi
  [ "$expected" = "$actual" ] || fail "$1 failed checksum verification"
}

# Replaces $1 with a script that runs $2, keeping a `readfence` command.
write_shim() {
  mkdir -p "$(dirname "$1")"
  {
    printf '#!/bin/sh\n'
    printf '# Readfence lives in %s. This keeps the `readfence` command working.\n' "$3"
    printf "exec '%s' \"\$@\"\n" "$(printf '%s' "$2" | sed "s/'/'\\\\''/g")"
  } > "$1.tmp.$$"
  chmod 755 "$1.tmp.$$"
  mv -f "$1.tmp.$$" "$1"
}

on_path() {
  case ":$PATH:" in *":$1:"*) return 0 ;; *) return 1 ;; esac
}

install_macos() {
  need ditto
  asset="Readfence-macos-universal.zip"
  say "downloading Readfence $TAG for macOS"
  download "$asset"
  ditto -x -k "$TMP/$asset" "$TMP/unpacked"
  [ -x "$TMP/unpacked/Readfence.app/Contents/MacOS/readfence" ] || fail "the download doesn't contain Readfence.app"

  if [ -n "$PREFIX" ]; then
    dir="$PREFIX"
  elif [ -w /Applications ]; then
    dir="/Applications"
  else
    dir="$HOME/Applications"
  fi
  mkdir -p "$dir" || fail "couldn't create $dir"
  app="$dir/Readfence.app"

  # Swap in the new bundle, keeping the old one until the new one is placed.
  if [ -e "$app" ]; then
    mv "$app" "$TMP/previous.app" || fail "couldn't replace $app (is Readfence running from there? quit it first)"
  fi
  if ! mv "$TMP/unpacked/Readfence.app" "$app"; then
    [ -e "$TMP/previous.app" ] && mv "$TMP/previous.app" "$app"
    fail "couldn't install into $dir"
  fi
  lsregister="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
  [ -x "$lsregister" ] && "$lsregister" -f "$app" >/dev/null 2>&1 || true
  say "installed $app"

  binary="$app/Contents/MacOS/readfence"
  old="${CARGO_HOME:-$HOME/.cargo}/bin/readfence"
  if [ -f "$old" ]; then
    grep -q "Readfence lives in" "$old" 2>/dev/null || say "replacing the old $old with a command that starts the app"
    write_shim "$old" "$binary" "$app"
  else
    shim="$HOME/.local/bin/readfence"
    write_shim "$shim" "$binary" "$app"
    say "added the readfence command at $shim"
    on_path "$HOME/.local/bin" || say "add $HOME/.local/bin to your PATH to use it from the terminal"
  fi
  say "open Readfence from Applications, Launchpad or Spotlight"
}

install_linux() {
  need tar
  case "$(uname -m)" in
    x86_64|amd64) target="x86_64-unknown-linux-gnu" ;;
    aarch64|arm64) target="aarch64-unknown-linux-gnu" ;;
    *) fail "no prebuilt Readfence for $(uname -m) Linux; build it from source" ;;
  esac
  asset="readfence-$target.tar.xz"
  say "downloading Readfence $TAG for $target"
  download "$asset"
  mkdir -p "$TMP/unpacked"
  tar -xJf "$TMP/$asset" -C "$TMP/unpacked"
  found="$(find "$TMP/unpacked" -type f -name readfence | head -n 1)"
  [ -n "$found" ] || fail "the download doesn't contain the readfence binary"

  old="${CARGO_HOME:-$HOME/.cargo}/bin/readfence"
  if [ -n "$PREFIX" ]; then
    bindir="$PREFIX"
  elif [ -f "$old" ]; then
    bindir="$(dirname "$old")"
  else
    bindir="$HOME/.local/bin"
  fi
  mkdir -p "$bindir"
  install -m 755 "$found" "$bindir/readfence.tmp.$$"
  mv -f "$bindir/readfence.tmp.$$" "$bindir/readfence"
  say "installed $bindir/readfence"
  on_path "$bindir" || say "add $bindir to your PATH to use readfence from the terminal"

  data="${XDG_DATA_HOME:-$HOME/.local/share}"
  mkdir -p "$data/applications" "$data/icons/hicolor/512x512/apps"
  if curl --proto '=https' --tlsv1.2 -fsSL \
    "https://raw.githubusercontent.com/$REPO/$TAG/assets/icon.png" \
    -o "$data/icons/hicolor/512x512/apps/$APP_ID.png"; then
    :
  else
    say "couldn't download the icon; the launcher entry will use a generic one"
  fi
  exec_path="$(printf '%s' "$bindir/readfence" | sed 's/[\\"]/\\&/g')"
  cat > "$data/applications/$APP_ID.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Readfence
GenericName=Markdown Viewer
Comment=Read Markdown documents
Exec="$exec_path" %F
Icon=$APP_ID
Terminal=false
Categories=Office;Viewer;TextTools;Utility;
MimeType=text/markdown;text/x-markdown;
Keywords=markdown;md;reader;viewer;
StartupWMClass=$APP_ID
EOF
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" >/dev/null 2>&1 || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$data/icons/hicolor" >/dev/null 2>&1 || true
  say "added Readfence to your app launcher"
}

case "$(uname -s)" in
  Darwin) install_macos ;;
  Linux) install_linux ;;
  *) fail "this installer supports macOS and Linux; on Windows use the .msi from https://github.com/$REPO/releases/latest" ;;
esac
