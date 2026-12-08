<p align="center">
  <img src="docs/images/icon.png" width="128" alt="LemonSmartNotes icon">
</p>

<h1 align="center">LemonSmartNotes</h1>

A tiny menu-bar notes app for macOS. Press **⌃⌥N** anywhere to jot something down. Notes you haven't ticked off come back as a reminder **the next morning**, so nothing you meant to do slips away.

> [!NOTE]
> **This app is vibe coded.** It was built by describing what I wanted to an AI coding assistant ([Claude Code](https://claude.com/claude-code)) and iterating on the results. It works and I use it, but expect rough edges, and read the code before trusting it with anything important.

## Features

- **Lives in the menu bar:** click the note icon to drop down your notes, with no Dock icon and no windows to manage.
- **Global hotkey ⌃⌥N:** opens straight into a new note from any app. Press it again on an empty note to close.
- **Today and From Earlier:** notes are grouped by day. Unfinished notes from previous days are highlighted in orange.
- **Next-morning reminders:** at 9:00, notes still open from earlier days show up as a notification.
- **Tick things off:** click the circle, or press ⌘D in a note. Finished notes from past days tidy themselves away, and *Clear done* removes the rest.
- **Autosave:** every keystroke is saved within a second, and it's all plain text.
- **Keyboard-first:** ⌘N new, ⌘[ / ⌘] previous and next note, ⌘D done, ⌘⌫ delete, ⌘F find, esc back or close.
- **Open at Login:** right-click the menu bar icon. This is needed for the morning reminders after a restart.
- **Native and light:** a Rust app driving real AppKit controls (`NSTableView`, `NSTextView`), with no Electron or web views.

Your notes are stored locally in `~/Library/Application Support/LemonSmartNotes/notes.json` and never leave your Mac.

## Install

Requires **macOS 12 or later**.

**Download:** grab `LemonSmartNotes.dmg` from [Releases](https://github.com/notpolyglot/lemonsmartnotes/releases), open it, and drag **LemonSmartNotes** onto **Applications**. The app isn't notarized (it's a free side project), so the first time you open it macOS will block it. Go to **System Settings → Privacy & Security** and click **Open Anyway**. Then right-click the menu bar icon and turn on **Open at Login**.

**Build it yourself** (needs [Rust](https://rustup.rs) and the Xcode Command Line Tools):

```bash
git clone https://github.com/notpolyglot/lemonsmartnotes.git
cd lemonsmartnotes
scripts/build-app.sh --install   # builds LemonSmartNotes.app and copies it to ~/Applications
```

Or `scripts/build-app.sh --dmg` to make an installer disk image, or `--run` to build and launch.

## Docs

See [`docs/`](docs/README.md): [how it works](docs/architecture.md), [building](docs/building.md) and [releasing](docs/releasing.md).

## License

[MIT](LICENSE): free to use, change and share, including in your own projects.

---

## 🍋 Lemon Mac App Collection

LemonSmartNotes is part of a little collection of minimal, slightly goofy macOS apps.

| App | What it is |
|---|---|
| [🍋 LemonFile](https://github.com/notpolyglot/lemonfile) | A minimal file explorer for macOS |
| **🍋 LemonSmartNotes** | Menu-bar notes with next-morning reminders |
| [🍋 LemonShift](https://github.com/notpolyglot/lemonshift) | Blue light filter |
| [🍋 LemonMusic](https://github.com/notpolyglot/lemonmusic) | Light, fast music player for a folder of music |
