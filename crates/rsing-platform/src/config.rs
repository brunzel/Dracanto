//! OS-specific user config paths for Dracanto.
//!
//! All filesystem paths that depend on the OS live here so core crates
//! never branch on the target OS.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Keep settings, statistics and all other data of the game in this folder. Only
/// the first call counts, and it has to come before anything is read.
pub fn set_data_dir(folder: PathBuf) {
    let _ = DATA_DIR.set(folder);
}

/// Folder of the backing tracks that the game has made from songs.
pub const BACKING_CACHE: &str = "backing-cache";

/// Optional weights belong to this profile only.
pub fn demucs_model() -> PathBuf {
    user_config_dir().join("models/htdemucs.safetensors")
}

/// Per-user directory for the data of the game (settings, statistics,
/// files of the song editor), or the one that the command line names, or the one of
/// the [portable game](crate::portable).
pub fn user_config_dir() -> PathBuf {
    DATA_DIR.get().cloned().unwrap_or_else(usual_config_dir)
}

/// Where the data is without any choice.
pub(crate) fn usual_config_dir() -> PathBuf {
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

/// The playlists of the player.
pub fn playlists_path() -> PathBuf {
    user_config_dir().join("playlists.json")
}

/// Which chart every file of the library held, see `rsing_library::song_files`.
pub fn song_files_path() -> PathBuf {
    user_config_dir().join("song-files.json")
}

/// Keys that the player changed in the song editor.
pub fn editor_shortcuts_path() -> PathBuf {
    user_config_dir().join("editor-shortcuts.json")
}

/// Folder for the unsaved work of the song editor.
pub fn recovery_dir() -> PathBuf {
    user_config_dir().join("recovery")
}

/// Folder for recorded voices: the one that is chosen on the settings page, see
/// [`crate::folders::output_dir`], or where people look for sound.
/// `RSING_RECORDINGS` replaces both.
pub fn recordings_dir(choice: &str) -> PathBuf {
    let own = std::env::var_os("RSING_RECORDINGS").map(PathBuf::from);
    let usual = match crate::portable::home() {
        Some(_) => user_config_dir().join("Recordings"),
        None => crate::folders::user_folder("XDG_MUSIC_DIR", "Music").join("Dracanto"),
    };
    recordings_dir_from(own, choice, usual)
}

fn recordings_dir_from(own: Option<PathBuf>, choice: &str, usual: PathBuf) -> PathBuf {
    own.unwrap_or_else(|| match choice {
        crate::folders::PICTURES => usual,
        choice => crate::folders::output_dir(choice),
    })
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

pub(crate) fn home_dir() -> PathBuf {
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

/// The time on the clock of this computer, counted as if it were UTC. UltraStar stores
/// its dates like that.
pub fn utc_to_clock(seconds: i64) -> i64 {
    let utc = chrono::DateTime::from_timestamp(seconds, 0);
    utc.map_or(seconds, |utc| {
        utc.with_timezone(&chrono::Local)
            .naive_local()
            .and_utc()
            .timestamp()
    })
}

/// The reverse of [`utc_to_clock`]. Of an hour that comes twice in autumn it is the
/// first one.
pub fn clock_to_utc(seconds: i64) -> i64 {
    let clock = chrono::DateTime::from_timestamp(seconds, 0).map(|clock| clock.naive_utc());
    let utc = clock.and_then(|clock| clock.and_local_timezone(chrono::Local).earliest());
    utc.map_or(seconds, |utc| utc.timestamp())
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
    fn recordings_go_to_the_chosen_folder_or_to_the_music() {
        let chosen = PathBuf::from("voices");
        // The music has another name in other languages.
        let music = Path::new("someone").join("Musik").join("Dracanto");
        let folder = |own, choice| recordings_dir_from(own, choice, music.clone());
        assert_eq!(folder(Some(chosen.clone()), "/party"), chosen);
        assert_eq!(folder(None, "/party"), Path::new("/party"));
        assert_eq!(folder(None, ""), music);
    }

    #[test]
    fn a_clock_and_utc_lead_to_each_other() {
        // One in winter, one in summer; no zone changes its clock in these hours.
        for time in [1_768_478_400, 1_784_116_800] {
            assert_eq!(clock_to_utc(utc_to_clock(time)), time);
            let zone = utc_to_clock(time) - time;
            assert!(zone.abs() <= 14 * 3600 && zone % 900 == 0, "{zone}");
        }
    }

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
