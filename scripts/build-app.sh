#!/usr/bin/env bash
# Builds LemonSmartNotes.app into ./build (release, ad-hoc signed).
#   scripts/build-app.sh            # build only
#   scripts/build-app.sh --install  # also copy to ~/Applications (quits a running copy)
#   scripts/build-app.sh --run      # build and launch
#   scripts/build-app.sh --dmg      # also make build/LemonSmartNotes.dmg (drag-to-Applications installer)
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || . "$HOME/.cargo/env"

NAME=LemonSmartNotes
APP="build/$NAME.app"

# Rust embeds source file paths (e.g. ~/.cargo/registry/...) in the binary;
# map the home folder away so builds don't contain your username.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"
cargo build --release

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp packaging/Info.plist "$APP/Contents/Info.plist"
cp target/release/lemonsmartnotes "$APP/Contents/MacOS/$NAME"

# App icon (generated once, then cached in build/)
if [ ! -f build/AppIcon.icns ]; then
  ICONSET="$(swift scripts/make-icon.swift build)"
  iconutil -c icns "$ICONSET" -o build/AppIcon.icns
fi
cp build/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"

# Keep builds free of metadata: no extended attributes, ad-hoc signature
# (no identity, no team ID). Symbols are already stripped by Cargo.toml.
xattr -cr "$APP"
codesign --force --sign - "$APP" >/dev/null
echo "Built $APP"

for arg in "$@"; do
  case "$arg" in
    --install)
      pkill -x "$NAME" 2>/dev/null && sleep 1 || true
      mkdir -p ~/Applications
      rm -rf ~/Applications/"$NAME".app
      cp -R "$APP" ~/Applications/
      echo "Installed to ~/Applications/$NAME.app" ;;
    --run)
      open "$APP" ;;
    --dmg)
      # Installer disk image: the app + an Applications shortcut, staged
      # without resource forks/xattrs/quarantine.
      STAGE=build/dmg
      rm -rf "$STAGE" "build/$NAME.dmg"
      mkdir -p "$STAGE"
      ditto --norsrc --noextattr --noqtn "$APP" "$STAGE/$NAME.app"
      ln -s /Applications "$STAGE/Applications"
      xattr -cr "$STAGE" 2>/dev/null || true
      hdiutil create -quiet -volname "$NAME" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "build/$NAME.dmg"
      rm -rf "$STAGE"
      echo "Packaged build/$NAME.dmg" ;;
  esac
done
