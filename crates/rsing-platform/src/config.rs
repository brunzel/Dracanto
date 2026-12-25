//! OS-specific user config paths for Dracanto.
//!
//! All filesystem paths that depend on the OS live here so core crates
//! never branch on the target OS.

use std::path::{Path, PathBuf};

/// Per-user directory for the data of the game (settings, statistics,
/// files of the song editor).
pub fn user_config_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        base_data_dir().join("rsing")
    } else if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join("rsing")
    } else {
        home_dir().join(".config").join("rsing")
    }
}

/// Path of the settings JSON file.
pub fn settings_path() -> PathBuf {
    user_config_dir().join("settings.json")
}

/// Keys that the player changed in the song editor.
pub fn editor_shortcuts_path() -> PathBuf {
    user_config_dir().join("editor-shortcuts.json")
}

/// Folder for the unsaved work of the song editor.
pub fn recovery_dir() -> PathBuf {
    user_config_dir().join("recovery")
}

/// Folders that may hold the player's own themes, best first; the first one
/// that exists counts. `RSING_THEMES` replaces all others.
pub fn theme_dirs() -> Vec<PathBuf> {
    theme_dirs_from(
        std::env::var_os("RSING_THEMES").map(PathBuf::from),
        std::env::current_exe().ok(),
    )
}

fn theme_dirs_from(chosen: Option<PathBuf>, exe: Option<PathBuf>) -> Vec<PathBuf> {
    if let Some(chosen) = chosen {
        return vec![chosen];
    }
    let beside_exe = exe.as_deref().and_then(Path::parent);
    [
        Some(PathBuf::from("Themes")),
        beside_exe.map(|folder| folder.join("Themes")),
        Some(user_config_dir().join("Themes")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A path for people: complete, and with `~` for the home folder.
pub fn display_path(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    match full.strip_prefix(home_dir()) {
        Ok(rest) if !cfg!(target_os = "windows") => Path::new("~").join(rest).display().to_string(),
        _ => full.display().to_string(),
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os(if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    })
    .map(PathBuf::from)
    .unwrap_or_else(|| PathBuf::from("."))
}

fn base_data_dir() -> PathBuf {
    // Roaming app data on Windows; fall back to the home directory.
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(home_dir)
}

/// Persistent local singing history, separate from settings.
pub fn statistics_path() -> PathBuf {
    user_config_dir().join("statistics.sqlite3")
}

/// Format persisted UTC timestamps in the user's local timezone.
pub fn format_local_date(seconds: i64) -> String {
    if seconds == 0 {
        return "—".into();
    }
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|utc| {
            utc.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "—".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_come_from_the_chosen_folder_or_the_usual_places_in_order() {
        let exe = Path::new("games").join("dracanto").join("rsing");
        assert_eq!(
            theme_dirs_from(None, Some(exe.clone())),
            [
                PathBuf::from("Themes"),
                exe.with_file_name("Themes"),
                user_config_dir().join("Themes"),
            ]
        );
        assert_eq!(theme_dirs_from(None, None).len(), 2);
        let chosen = PathBuf::from("my-themes");
        assert_eq!(theme_dirs_from(Some(chosen.clone()), Some(exe)), [chosen]);
    }

    #[test]
    fn shown_paths_are_complete_and_shorten_the_home_folder() {
        let shown = display_path(&home_dir().join("Music").join("Dracanto"));
        if cfg!(target_os = "windows") {
            assert!(shown.ends_with("Dracanto") && !shown.starts_with('~'));
        } else {
            assert_eq!(shown, "~/Music/Dracanto");
            assert_eq!(display_path(Path::new("/srv/songs")), "/srv/songs");
        }
        // A relative root says where the game really looks.
        let shown = display_path(Path::new("Songs"));
        assert!(shown.ends_with("Songs") && shown != "Songs");
    }
}
