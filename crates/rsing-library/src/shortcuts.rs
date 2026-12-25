//! The player's own keys for the song editor, in a file beside the settings.
//! Dracanto 1.0 would drop them from the settings file with its next save.
//!
//! This module only keeps the names of commands and key combinations. What they
//! mean, and which of them exist, is up to the editor.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value};

/// The key combinations of every command that differs from the default. An empty
/// list is a command without a key.
pub type Shortcuts = BTreeMap<String, Vec<String>>;

/// Raise it only if an older program would misread the file.
const VERSION: u64 = 1;

/// Load the file and describe an unusable one. Like the settings, it is moved to
/// `<name>.bak`. An entry that cannot be read is left out, so its command has
/// the default keys.
pub fn load_shortcuts(path: &Path) -> (Shortcuts, Option<String>) {
    match crate::files::read_json(path, from_json) {
        Ok(shortcuts) => (shortcuts.unwrap_or_default(), None),
        Err(report) => (Shortcuts::new(), Some(report)),
    }
}

fn from_json(data: &Map<String, Value>) -> Result<Shortcuts, String> {
    let version = data.get("version").and_then(Value::as_u64);
    if version.is_some_and(|version| version > VERSION) {
        return Err("made by a newer version of the game".into());
    }
    let Some(entries) = data.get("shortcuts").and_then(Value::as_object) else {
        return Err("no list of shortcuts".into());
    };
    let chords = |value: &Value| -> Option<Vec<String>> {
        let names = value.as_array()?.iter();
        names
            .map(|name| name.as_str().map(str::to_string))
            .collect()
    };
    Ok(entries
        .iter()
        .filter_map(|(command, value)| Some((command.clone(), chords(value)?)))
        .collect())
}

/// Replace the file in one step. Missing folders are created.
pub fn save_shortcuts(shortcuts: &Shortcuts, path: &Path) -> std::io::Result<()> {
    let data = serde_json::json!({ "version": VERSION, "shortcuts": shortcuts });
    let text = serde_json::to_string_pretty(&data).expect("serializable");
    crate::files::replace(path, text.as_bytes())
}
