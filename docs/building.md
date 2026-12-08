# Building & running

## Requirements

- macOS 12 or later
- [Rust](https://rustup.rs) (stable; the crate uses edition 2024)
- Xcode Command Line Tools (for `codesign`, `iconutil`, `hdiutil` and the Swift icon script)

## Commands

```bash
cargo run                         # quick dev run (no .app bundle)
scripts/build-app.sh              # release build → build/LemonSmartNotes.app
scripts/build-app.sh --run        # …and launch it
scripts/build-app.sh --install    # …and copy to ~/Applications (quits a running copy first)
scripts/build-app.sh --dmg        # …and package build/LemonSmartNotes.dmg (drag-to-Applications installer)
```

## What `build-app.sh` does

1. Runs `cargo build --release` with `RUSTFLAGS=--remap-path-prefix=$HOME=~`. Rust embeds source file paths in the binary (for panic messages), including `~/.cargo/registry/...`. The remap means they show `~` instead of `/Users/<you>`.
2. Assembles `build/LemonSmartNotes.app` from `packaging/Info.plist` and the binary.
3. On the first run, draws the icon with `scripts/make-icon.swift` and converts it with `iconutil` (cached as `build/AppIcon.icns`; delete it to regenerate).
4. Removes all extended attributes and ad-hoc signs the app, with no signing identity or team ID. Symbols are already stripped by the release profile (`strip = true`).
5. With `--dmg`, builds a compressed disk image containing the app and an `Applications` shortcut, staged without resource forks, extended attributes or quarantine flags.

The only attribute that can't be removed is `com.apple.provenance`, which macOS stamps on files created by apps such as Terminal. It's 3 bytes, contains no name, path or device ID, and means nothing on another Mac.

## Automatic builds

`.github/workflows/build.yml` builds every push to `main` on GitHub's `macos-26` runner. It fails if the binary contains any `/Users/` path, and it publishes a release when the version is new. See [releasing.md](releasing.md).

The app is ad-hoc signed, not notarized, so people who download it allow it once in System Settings → Privacy & Security → Open Anyway.
