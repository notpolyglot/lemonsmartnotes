mod login;
mod store;
mod ui;

use std::cell::OnceCell;
use std::ptr::NonNull;

use block2::RcBlock;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::NSTimer;

use store::Store;
use ui::Controller;

thread_local! {
    static CONTROLLER: OnceCell<Retained<Controller>> = const { OnceCell::new() };
}

fn with_controller(f: impl FnOnce(&Controller)) {
    CONTROLLER.with(|c| {
        if let Some(c) = c.get() {
            f(c)
        }
    });
}

fn main() {
    let mtm = MainThreadMarker::new().expect("must run on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    // Menu bar app: no Dock icon, no app switcher entry.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    // Carry an "open at login" item over from the app's old name.
    login::migrate_legacy();

    let controller = Controller::new(mtm, Store::load());
    controller.install_main_menu(mtm);
    CONTROLLER.with(|c| {
        let _ = c.set(controller);
    });

    // ⌃⌥N from anywhere opens a new note. Carbon delivers hotkeys on the main
    // thread; anywhere else the thread-local is empty and this is a no-op.
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
    let _hotkeys = GlobalHotKeyManager::new().ok().inspect(|m| {
        let _ = m.register(hotkey);
    });
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.id == hotkey.id() && e.state == HotKeyState::Pressed {
            with_controller(|c| c.hotkey());
        }
    }));

    // Autosave typing every second (cheap no-op when nothing changed).
    let autosave = RcBlock::new(|_: NonNull<NSTimer>| with_controller(|c| c.flush()));
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.0, true, &autosave) };

    // Morning reminders for notes left open from previous days.
    let remind = RcBlock::new(|_: NonNull<NSTimer>| with_controller(check_reminders));
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(60.0, true, &remind) };
    with_controller(check_reminders);

    // `open -a LemonSmartNotes --args --open` shows the panel on launch.
    if std::env::args().any(|a| a == "--open") {
        let open = RcBlock::new(|_: NonNull<NSTimer>| with_controller(|c| c.show(false)));
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.5, false, &open) };
    }

    app.run();
}

fn check_reminders(c: &Controller) {
    let due = c.take_due_reminders();
    if due.is_empty() {
        return;
    }
    let subtitle = match due.len() {
        1 => "1 note from yesterday".to_string(),
        n => format!("{n} notes from yesterday"),
    };
    let body = due
        .iter()
        .map(|t| t.trim().to_string())
        .collect::<Vec<_>>()
        .join("\n\n");
    notify("LemonSmartNotes", &subtitle, &body);
}

fn notify(title: &str, subtitle: &str, body: &str) {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display notification \"{}\" with title \"{}\" subtitle \"{}\" sound name \"Glass\"",
        esc(body),
        esc(title),
        esc(subtitle)
    );
    let _ = std::process::Command::new("osascript").args(["-e", &script]).spawn();
}
