//! "Open at Login" via a per-user LaunchAgent. Works for an unsigned/ad-hoc
//! signed app and needs no helper bundle. Login matters for this app: the
//! next-morning reminders only fire while it's running.

use std::{fs, path::PathBuf};

const LABEL: &str = "app.lemon.LemonSmartNotes";
/// LaunchAgent label used when the app was called SmartNotes.
const LEGACY_LABEL: &str = "local.smartnotes";

fn agent_path(label: &str) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home).join(format!("Library/LaunchAgents/{label}.plist"))
}

pub fn is_enabled() -> bool {
    agent_path(LABEL).exists()
}

/// If the old SmartNotes login item exists, replace it with this app's.
pub fn migrate_legacy() {
    let legacy = agent_path(LEGACY_LABEL);
    if legacy.exists() {
        let _ = fs::remove_file(legacy);
        set(true);
    } else if is_enabled() {
        set(true); // refresh the path in case the app was moved
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn set(enabled: bool) {
    let path = agent_path(LABEL);
    if !enabled {
        let _ = fs::remove_file(path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = xml_escape(&exe.to_string_lossy());
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{LABEL}</string>
    <key>ProgramArguments</key><array><string>{exe}</string></array>
    <key>RunAtLoad</key><true/>
    <key>ProcessType</key><string>Interactive</string>
    <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
"#
    );
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::read_to_string(&path).ok().as_deref() != Some(plist.as_str()) {
        let _ = fs::write(path, plist);
    }
}
