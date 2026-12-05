#!/usr/bin/env bash
# Builds Readfence.app, a drag-to-Applications DMG, and the zip the in-app
# updater downloads, each with a .sha256 file, into target/macos/.
#
#   packaging/macos/build-app.sh            # universal (Apple Silicon + Intel)
#   packaging/macos/build-app.sh --native   # this Mac's architecture only
#
# Signing: set MACOS_SIGN_IDENTITY to a "Developer ID Application: …"
# identity in the keychain (its name or SHA-1 hash) to sign for
# distribution. Without it the app is ad-hoc signed, which runs fine when
# installed by install.sh or the updater but is blocked by Gatekeeper when
# downloaded in a browser.
#
# Notarization: with a Developer ID identity, also give Apple notary
# credentials, either an App Store Connect API key
#   MACOS_NOTARY_KEY=/path/AuthKey_XXXX.p8 MACOS_NOTARY_KEY_ID=… MACOS_NOTARY_ISSUER=…
# or a profile saved with `xcrun notarytool store-credentials <name>`
#   MACOS_NOTARY_PROFILE=<name>
# The app is notarized and stapled before the zip and DMG are made from it,
# then the DMG is notarized and stapled too.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

NATIVE=0
for arg in "$@"; do
  case "$arg" in
    --native) NATIVE=1 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
[ -n "$VERSION" ] || { echo "couldn't read the version from Cargo.toml" >&2; exit 1; }

HOST_TARGET="$(uname -m | sed 's/arm64/aarch64/')-apple-darwin"
if [ "$NATIVE" = 1 ]; then
  TARGETS=("$HOST_TARGET")
else
  TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
  INSTALLED="$(rustup target list --installed 2>/dev/null || true)"
  for target in "${TARGETS[@]}"; do
    if ! grep -qx "$target" <<<"$INSTALLED"; then
      echo "Rust target $target is not installed." >&2
      echo "Run: rustup target add ${TARGETS[*]}   (or pass --native)" >&2
      exit 1
    fi
  done
fi

NOTARY_ARGS=()
if [ -n "${MACOS_NOTARY_PROFILE:-}" ]; then
  NOTARY_ARGS=(--keychain-profile "$MACOS_NOTARY_PROFILE")
elif [ -n "${MACOS_NOTARY_KEY:-}" ]; then
  [ -f "$MACOS_NOTARY_KEY" ] || { echo "MACOS_NOTARY_KEY is not a file: $MACOS_NOTARY_KEY" >&2; exit 1; }
  [ -n "${MACOS_NOTARY_KEY_ID:-}" ] && [ -n "${MACOS_NOTARY_ISSUER:-}" ] \
    || { echo "MACOS_NOTARY_KEY needs MACOS_NOTARY_KEY_ID and MACOS_NOTARY_ISSUER" >&2; exit 1; }
  NOTARY_ARGS=(--key "$MACOS_NOTARY_KEY" --key-id "$MACOS_NOTARY_KEY_ID" --issuer "$MACOS_NOTARY_ISSUER")
fi
if [ "${#NOTARY_ARGS[@]}" -gt 0 ] && [ -z "${MACOS_SIGN_IDENTITY:-}" ]; then
  echo "Notarization needs a Developer ID identity in MACOS_SIGN_IDENTITY" >&2
  exit 1
fi

# Sends $1 to Apple's notary service and waits for the verdict; prints
# Apple's log and fails unless it is accepted.
notarize() {
  local file="$1" result status id
  echo "==> Notarizing $(basename "$file")"
  result="$(mktemp)"
  if ! xcrun notarytool submit "$file" "${NOTARY_ARGS[@]}" --wait --output-format json > "$result"; then
    cat "$result" >&2
    exit 1
  fi
  status="$(plutil -extract status raw -o - "$result" 2>/dev/null || true)"
  id="$(plutil -extract id raw -o - "$result" 2>/dev/null || true)"
  rm -f "$result"
  echo "    $status (submission $id)"
  if [ "$status" != "Accepted" ]; then
    [ -n "$id" ] && xcrun notarytool log "$id" "${NOTARY_ARGS[@]}" >&2 || true
    echo "Notarization of $(basename "$file") was not accepted" >&2
    exit 1
  fi
}

PROFILE="${CARGO_PROFILE:-release}"
OUT="$ROOT/target/macos"
APP="$OUT/Readfence.app"
rm -rf "$OUT"
mkdir -p "$OUT"

binaries=()
for target in "${TARGETS[@]}"; do
  echo "==> Building $target ($PROFILE)"
  cargo build --locked --profile "$PROFILE" --target "$target"
  binaries+=("$ROOT/target/$target/$PROFILE/readfence")
done

echo "==> Assembling Readfence.app $VERSION"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
if [ "${#binaries[@]}" -gt 1 ]; then
  lipo -create -output "$APP/Contents/MacOS/readfence" "${binaries[@]}"
  ARCH_LABEL=universal
else
  cp "${binaries[0]}" "$APP/Contents/MacOS/readfence"
  ARCH_LABEL="$(uname -m)"
fi
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
plutil -lint -s "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
cp packaging/macos/Readfence.icns "$APP/Contents/Resources/Readfence.icns"

if [ -n "${MACOS_SIGN_IDENTITY:-}" ]; then
  echo "==> Signing with $MACOS_SIGN_IDENTITY"
  codesign --force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY" "$APP"
else
  echo "==> Ad-hoc signing (set MACOS_SIGN_IDENTITY to sign for distribution)"
  codesign --force --sign - "$APP"
fi
codesign --verify --strict "$APP"

ZIP="$OUT/Readfence-macos-$ARCH_LABEL.zip"
if [ "${#NOTARY_ARGS[@]}" -gt 0 ]; then
  # Apple takes the app as a zip; the stapled app then goes into the
  # release zip and the DMG, so both open without a network check.
  ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
  notarize "$ZIP"
  rm -f "$ZIP"
  xcrun stapler staple "$APP"
  xcrun stapler validate "$APP"
  spctl --assess --type execute --verbose "$APP"
fi
echo "==> $(basename "$ZIP")"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"

DMG="$OUT/Readfence-$VERSION-macos.dmg"
echo "==> $(basename "$DMG")"
STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT
cp -R "$APP" "$STAGING/"
ln -s /Applications "$STAGING/Applications"
hdiutil create -quiet -volname "Readfence" -srcfolder "$STAGING" -fs HFS+ -format UDZO -ov "$DMG"
if [ -n "${MACOS_SIGN_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$MACOS_SIGN_IDENTITY" "$DMG"
fi
if [ "${#NOTARY_ARGS[@]}" -gt 0 ]; then
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose "$DMG"
fi

cd "$OUT"
for file in "$(basename "$ZIP")" "$(basename "$DMG")"; do
  shasum -a 256 -b "$file" > "$file.sha256"
done

echo
echo "Built in $OUT:"
ls -1 "$OUT"
