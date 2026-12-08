use chrono::{DateTime, Local, NaiveTime};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone)]
pub struct Note {
    pub id: u64,
    pub text: String,
    pub created: DateTime<Local>,
    #[serde(default)]
    pub updated: Option<DateTime<Local>>,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub reminded: bool,
}

pub struct Store {
    path: PathBuf,
    pub notes: Vec<Note>,
}

/// Hour of the day (local time) at which yesterday's notes get surfaced.
const REMIND_AT: (u32, u32) = (9, 0);

impl Store {
    pub fn load() -> Self {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("LemonSmartNotes");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("notes.json");
        // The app used to be called SmartNotes: copy its notes over once.
        // (Copy, never move: the original stays untouched as a backup.)
        let legacy = base.join("SmartNotes").join("notes.json");
        if !path.exists() && legacy.exists() {
            let _ = fs::copy(&legacy, &path);
        }
        let notes: Vec<Note> = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut store = Self { path, notes };
        store.prune();
        store
    }

    fn save(&self) {
        let tmp = self.path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_vec_pretty(&self.notes) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Finished notes from previous days have served their purpose.
    fn prune(&mut self) {
        let today = Local::now().date_naive();
        let before = self.notes.len();
        self.notes
            .retain(|n| !(n.done && n.created.date_naive() < today));
        if self.notes.len() != before {
            self.save();
        }
    }

    /// Create or update a note. Notes edited down to nothing are removed.
    pub fn save_note(&mut self, id: u64, text: &str) {
        let now = Local::now();
        if text.trim().is_empty() {
            self.notes.retain(|n| n.id != id);
        } else if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            if n.text == text {
                return;
            }
            n.text = text.to_string();
            n.updated = Some(now);
        } else {
            self.notes.push(Note {
                id,
                text: text.to_string(),
                created: now,
                updated: None,
                done: false,
                reminded: false,
            });
        }
        self.save();
    }

    pub fn toggle(&mut self, id: u64) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.done = !n.done;
            self.save();
        }
    }

    pub fn delete(&mut self, id: u64) {
        self.notes.retain(|n| n.id != id);
        self.save();
    }

    pub fn clear_done(&mut self) {
        self.notes.retain(|n| !n.done);
        self.save();
    }

    /// Open notes from before today that haven't been reminded yet,
    /// once it's past the reminder time. Marks them as reminded.
    pub fn take_due_reminders(&mut self) -> Vec<String> {
        let now = Local::now();
        let remind_time = NaiveTime::from_hms_opt(REMIND_AT.0, REMIND_AT.1, 0).unwrap();
        if now.time() < remind_time {
            return vec![];
        }
        let today = now.date_naive();
        let mut due = vec![];
        for n in self.notes.iter_mut() {
            if !n.done && !n.reminded && n.created.date_naive() < today {
                n.reminded = true;
                due.push(n.text.clone());
            }
        }
        if !due.is_empty() {
            self.save();
        }
        due
    }

    pub fn open_count(&self) -> usize {
        self.notes.iter().filter(|n| !n.done).count()
    }
}
