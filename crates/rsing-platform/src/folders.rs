//! Where the game puts files that players look for themselves: screenshots,
//! recordings and session logs.

use std::path::{Path, PathBuf};

use crate::config::home_dir;

/// Folder inside the chosen one, so that nobody finds loose files.
const OWN: &str = "Dracanto";
/// The choices of the settings page. Anything else is a path.
pub const PICTURES: &str = "";
pub const DESKTOP: &str = "desktop";
pub const DOCUMENTS: &str = "documents";

/// Show a file in the program that usually opens it.
pub fn open(path: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        Command::new("explorer")
    } else {
        Command::new("xdg-open")
    };
    let command = command.arg(path).stdin(Stdio::null());
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Nobody waits for the program, but its end has to be collected.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The folder for a choice of the settings page or a path.
pub fn output_dir(choice: &str) -> PathBuf {
    match choice {
        // The portable game leaves nothing on the computer unasked.
        PICTURES if crate::portable::home().is_some() => {
            crate::config::user_config_dir().join("Pictures")
        }
        PICTURES => user_folder("XDG_PICTURES_DIR", "Pictures").join(OWN),
        DESKTOP => user_folder("XDG_DESKTOP_DIR", "Desktop").join(OWN),
        DOCUMENTS => user_folder("XDG_DOCUMENTS_DIR", "Documents").join(OWN),
        path => PathBuf::from(path),
    }
}

/// A folder that every user has, where the system says it is.
pub(crate) fn user_folder(xdg: &str, name: &str) -> PathBuf {
    let home = home_dir();
    if cfg!(target_os = "windows") {
        return known_folder(name).unwrap_or_else(|| home.join(name));
    }
    if cfg!(target_os = "linux") {
        // Linux names these folders in the language of the user.
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
        let list = std::fs::read_to_string(xdg_list(config, &home));
        let named = list.ok().and_then(|list| xdg_folder(&list, xdg, &home));
        return named.unwrap_or_else(|| home.join(name));
    }
    home.join(name)
}

/// The player or OneDrive may have moved a folder, and OneDrive names it in the
/// language of the user. Only Windows itself knows.
fn known_folder(name: &str) -> Option<PathBuf> {
    match name {
        "Pictures" => dirs::picture_dir(),
        "Desktop" => dirs::desktop_dir(),
        "Documents" => dirs::document_dir(),
        "Downloads" => dirs::download_dir(),
        "Music" => dirs::audio_dir(),
        _ => None,
    }
}

/// The file with the folders of a Linux user. A relative path does not count.
fn xdg_list(config: Option<PathBuf>, home: &Path) -> PathBuf {
    let config = config.filter(|folder| folder.is_absolute());
    let config = config.unwrap_or_else(|| home.join(".config"));
    config.join("user-dirs.dirs")
}

/// One line of the file is `XDG_PICTURES_DIR="$HOME/Pictures"`.
fn xdg_folder(list: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let value = list.lines().find_map(|line| {
        let (name, value) = line.trim().split_once('=')?;
        (name == key).then(|| value.trim().trim_matches('"'))
    })?;
    let folder = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    // The home folder itself means that the user has switched it off.
    (folder.is_absolute() && folder != home).then_some(folder)
}

/// The local time for a file name, without signs that a system refuses.
pub fn file_time() -> String {
    chrono::Local::now().format("%Y-%m-%d %H.%M.%S").to_string()
}

/// A path that does not exist yet: `name.ext`, then `name (2).ext` and so on.
pub fn free_path(folder: &Path, name: &str, extension: &str) -> PathBuf {
    let path = |n: usize| match n {
        1 => folder.join(format!("{name}.{extension}")),
        n => folder.join(format!("{name} ({n}).{extension}")),
    };
    (1..1000)
        .map(path)
        .find(|path| !path.exists())
        .unwrap_or_else(|| path(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_a_folder_of_the_user_and_a_path_stays_itself() {
        for (choice, xdg) in [(PICTURES, "Pictures"), (DESKTOP, "Desktop")] {
            let folder = output_dir(choice);
            assert!(folder.ends_with(OWN), "{xdg}");
        }
        assert_ne!(output_dir(PICTURES), output_dir(DESKTOP));
        assert_eq!(output_dir("/srv/pictures"), Path::new("/srv/pictures"));
    }

    #[test]
    fn linux_names_folders_in_the_language_of_the_user() {
        let list = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\n\
                    XDG_PICTURES_DIR=\"/data/Bilder\"\nXDG_DOCUMENTS_DIR=\"$HOME/\"\n";
        let home = Path::new("/home/someone");
        let folder = |key| xdg_folder(list, key, home);
        if cfg!(unix) {
            let desktop = home.join("Schreibtisch");
            assert_eq!(folder("XDG_DESKTOP_DIR"), Some(desktop));
            assert_eq!(folder("XDG_PICTURES_DIR"), Some("/data/Bilder".into()));
        }
        assert_eq!(folder("XDG_DOCUMENTS_DIR"), None);
        assert_eq!(folder("XDG_MUSIC_DIR"), None);
    }

    #[test]
    fn the_list_of_linux_is_in_the_folder_for_settings() {
        let home = std::env::temp_dir();
        let usual = home.join(".config").join("user-dirs.dirs");
        assert_eq!(xdg_list(None, &home), usual);
        assert_eq!(xdg_list(Some("relative".into()), &home), usual);
        let own = home.join("settings");
        let list = own.join("user-dirs.dirs");
        assert_eq!(xdg_list(Some(own), &home), list);
    }

    /// Linux has its own list, which may be missing.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn the_system_knows_every_folder() {
        for name in ["Pictures", "Desktop", "Documents", "Downloads", "Music"] {
            // Windows names no folder that is missing, as those of a service.
            let usual = || cfg!(windows).then(|| home_dir().join(name));
            let expected = known_folder(name).or_else(usual);
            assert_eq!(Some(user_folder("", name)), expected, "{name}");
        }
    }

    #[test]
    fn no_file_is_overwritten() {
        let folder = std::env::temp_dir().join(format!("dracanto-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = free_path(&folder, "a", "png");
        assert_eq!(first, folder.join("a.png"));
        std::fs::write(&first, b"").unwrap();
        assert_eq!(free_path(&folder, "a", "png"), folder.join("a (2).png"));
        std::fs::remove_dir_all(&folder).unwrap();
        let time = file_time();
        assert!(!time.contains([':', '/', '\\']), "{time}");
    }
}
