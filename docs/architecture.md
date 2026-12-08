# Architecture

A small Rust app that drives AppKit directly through the [`objc2`](https://github.com/madsmtm/objc2) crates. There's no SwiftUI, Electron or web view: the UI is a real `NSStatusItem`, `NSPanel`, `NSTableView` and `NSTextView`.

## Source layout

```
Cargo.toml              Crate "lemonsmartnotes"; release profile: LTO, panic=abort, strip
packaging/Info.plist    Bundle metadata (LSUIElement = menu bar only, no Dock icon)
src/
  main.rs               App setup, ⌃⌥N global hotkey, autosave + reminder timers, notifications
  ui.rs                 Menu bar item, drop-down panel, note list, editor, shortcuts
  store.rs              Notes model and JSON storage, pruning, reminder logic
  login.rs              "Open at Login" LaunchAgent
scripts/
  build-app.sh          Builds and signs build/LemonSmartNotes.app (--install, --run, --dmg)
  make-icon.swift       Draws the app icon
  bump-version.sh       Bumps the version (Info.plist + Cargo.toml)
.github/workflows/build.yml   CI build and automatic releases
```

## How it works

- **Menu bar and panel:** `ui.rs` creates an `NSStatusItem` (a note icon plus the count of open notes). Left-click drops down a borderless `NSPanel` with the system popover material. A plain panel is used instead of `NSPopover` because it uses much less memory. Right-click shows a menu: New Note, Open at Login, Quit. Clicking anywhere else closes the panel.
- **List and editor:** the panel has two views, the list (`NSTableView` with "From earlier" and "Today" sections) and the editor (plain-text `NSTextView` with undo and a find bar). The first line of a note is its title.
- **Shortcuts:** a local `NSEvent` monitor handles esc, ⌘N, ⌘W, ⌘[, ⌘], ⌘D and ⌘⌫ while the panel is open. A hidden main menu routes ⌘Z, ⌘C, ⌘V and ⌘F to the text view. The global ⌃⌥N hotkey uses the `global-hotkey` crate.
- **Storage (`store.rs`):** notes are a JSON array in `~/Library/Application Support/LemonSmartNotes/notes.json`, written atomically (temp file, then rename). Typing is flushed by a 1-second timer and whenever you switch or close notes. Finished notes from previous days are pruned on launch.
- **Reminders:** a 60-second timer checks whether it's past **9:00**. Any unfinished note from an earlier day that hasn't been reminded yet is shown in a single notification (via `osascript`) and marked as reminded.
- **Open at Login (`login.rs`):** writes a per-user LaunchAgent (`~/Library/LaunchAgents/app.lemon.LemonSmartNotes.plist`). This works without a helper app or a paid signing certificate.

## Migration from "SmartNotes"

The app used to be called SmartNotes. On first launch, LemonSmartNotes **copies** `~/Library/Application Support/SmartNotes/notes.json` into its own folder. The original is never modified or deleted, so it stays as a backup. An old `local.smartnotes` login item is replaced with the new one.
