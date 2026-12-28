//! What the command line says. It counts for this start and comes before the
//! environment variables, which come before the settings.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::OnceLock;

use rsing_library::{Language, PERSISTED_LANGUAGE_CODES};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Options {
    /// Folders with songs. The first one takes the place of the usual one.
    pub folders: Vec<PathBuf>,
    pub fullscreen: Option<bool>,
    pub language: Option<Language>,
    /// For settings, statistics and all other data of the game.
    pub data: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
enum Request {
    Play(Options),
    Help,
    Version,
}

static OPTIONS: OnceLock<Options> = OnceLock::new();

/// What was asked for; nothing special before [`start`].
pub(super) fn options() -> &'static Options {
    OPTIONS.get_or_init(Options::default)
}

const HELP: &str = "\
Usage: Dracanto [OPTIONS] [SONG FOLDER]...

The song folders are searched for songs. Without one the game takes RSING_SONGS,
the folder Dracanto in your music (macOS app), or the folder Songs.

  --songs FOLDER     a song folder, the same as a folder without an option
  --fullscreen       start in full screen
  --windowed         start in a window
  --language CODE    language of the game for this start, for example de
  --data FOLDER      own place for settings, statistics, profiles and themes
                     (a file portable.txt beside the program keeps them there)
  --help             show this help
  --version          show the version

An option comes before the environment variables, and they come before the
settings.";

fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Request, String> {
    let mut options = Options::default();
    let mut arguments = arguments.into_iter();
    let mut only_folders = false;
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy().into_owned();
        // Older macOS launch services may pass a process serial number.
        if text.starts_with("-psn_") {
            continue;
        }
        if only_folders || !text.starts_with('-') || text == "-" {
            options.folders.push(folder(&argument)?);
            continue;
        }
        let (name, given) = match text.split_once('=') {
            // Only here a path has to be readable text.
            Some((name, value)) if argument.to_str().is_some() => {
                (name.to_string(), Some(OsString::from(value)))
            }
            Some(_) => return Err(format!("{text}: write the folder without '='")),
            None => (text.clone(), None),
        };
        let takes_value = matches!(name.as_str(), "--songs" | "--language" | "--data");
        if given.is_some() && !takes_value {
            return Err(format!("{name} takes no value"));
        }
        let mut value = || {
            let value = given.clone().or_else(|| arguments.next());
            value.ok_or_else(|| format!("{name} needs a value"))
        };
        match name.as_str() {
            "--help" | "-h" => return Ok(Request::Help),
            "--version" | "-V" => return Ok(Request::Version),
            "--fullscreen" => options.fullscreen = Some(true),
            "--windowed" => options.fullscreen = Some(false),
            "--songs" => options.folders.push(folder(&value()?)?),
            "--data" => options.data = Some(folder(&value()?)?),
            "--language" => options.language = Some(language(&value()?)?),
            "--" => only_folders = true,
            _ => return Err(format!("unknown option {name}")),
        }
    }
    Ok(Request::Play(options))
}

fn folder(value: &OsStr) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("a folder has no name".into());
    }
    Ok(PathBuf::from(value))
}

fn language(value: &OsStr) -> Result<Language, String> {
    let code = value.to_string_lossy();
    let known = PERSISTED_LANGUAGE_CODES
        .iter()
        .find(|known| known.eq_ignore_ascii_case(&code));
    known.map(|code| Language::from_code(code)).ok_or_else(|| {
        let all = PERSISTED_LANGUAGE_CODES.join(", ");
        format!("unknown language {code}, there are: {all}")
    })
}

/// Read the command line. Help, version and mistakes end the program here,
/// before there is a window.
pub(super) fn start() {
    let tell = |text: &str, code: i32| -> ! {
        rsing_platform::console::tell(rsing_ui::GAME_NAME, text, code != 0);
        std::process::exit(code)
    };
    let options = match parse(std::env::args_os().skip(1)) {
        Ok(Request::Play(options)) => options,
        Ok(Request::Help) => tell(HELP, 0),
        Ok(Request::Version) => tell(
            &format!("{} {}", rsing_ui::GAME_NAME, env!("CARGO_PKG_VERSION")),
            0,
        ),
        Err(mistake) => tell(&format!("{mistake}\n\n{HELP}"), 2),
    };
    if let Some(folder) = &options.data {
        // The game may change its folder later; the data stays where it is.
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.clone());
        if let Err(error) = std::fs::create_dir_all(&folder) {
            tell(&format!("{}: {error}", folder.display()), 2);
        }
        rsing_platform::config::set_data_dir(folder);
    } else if let Err(problem) = rsing_platform::portable::start() {
        use rsing_platform::portable::Problem;
        match problem {
            Problem::Unwritable(folder, error) => super::stop_with_error(&format!(
                "The file portable.txt lies beside Dracanto, so everything is kept in\n{}\n\
                 The game cannot write there: {error}\n\n\
                 Move the whole folder of the game to a place where you may write, or delete \
                 portable.txt.",
                folder.display()
            )),
            Problem::NotCopied(error) => rsing_platform::alert::show(
                rsing_ui::GAME_NAME,
                &format!("Your data could not be copied: {error}\n\nThe original is unchanged."),
            ),
        }
    }
    let _ = OPTIONS.set(options);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &[&str]) -> Result<Request, String> {
        parse(line.iter().map(OsString::from))
    }

    fn play(line: &[&str]) -> Options {
        match read(line) {
            Ok(Request::Play(options)) => options,
            other => panic!("{line:?}: {other:?}"),
        }
    }

    #[test]
    fn one_folder_works_as_it_always_did() {
        assert_eq!(play(&[]), Options::default());
        assert_eq!(play(&["/songs"]).folders, [PathBuf::from("/songs")]);
        assert_eq!(play(&["-psn_0_12345"]), Options::default());
    }

    #[test]
    fn options_and_folders_come_in_any_order() {
        let options = play(&["a", "--windowed", "--songs", "b", "--data=own", "c"]);
        assert_eq!(options.folders, ["a", "b", "c"].map(PathBuf::from));
        assert_eq!(options.fullscreen, Some(false));
        assert_eq!(options.data, Some("own".into()));
        assert_eq!(play(&["--fullscreen"]).fullscreen, Some(true));
        // The last word counts.
        let last = play(&["--fullscreen", "--windowed"]);
        assert_eq!(last.fullscreen, Some(false));
        assert_eq!(play(&["--", "--odd"]).folders, [PathBuf::from("--odd")]);
    }

    #[test]
    fn a_language_is_known_by_its_code() {
        assert_eq!(play(&["--language", "de"]).language, Some(Language::German));
        assert_eq!(play(&["--language=DE"]).language, Some(Language::German));
        let mistake = read(&["--language", "xx"]).unwrap_err();
        assert!(mistake.contains("de"), "{mistake}");
    }

    #[test]
    fn mistakes_are_named() {
        for (line, part) in [
            (&["--langage", "de"][..], "--langage"),
            (&["--data"][..], "--data"),
            (&["--fullscreen=1"][..], "--fullscreen"),
            (&["--songs", ""][..], "folder"),
        ] {
            let mistake = read(line).unwrap_err();
            assert!(mistake.contains(part), "{mistake}");
        }
    }

    #[test]
    fn help_and_version_come_before_everything_behind_them() {
        assert_eq!(read(&["--help", "--nonsense"]), Ok(Request::Help));
        assert_eq!(read(&["songs", "--version"]), Ok(Request::Version));
        for option in [
            "--songs",
            "--fullscreen",
            "--windowed",
            "--language",
            "--data",
        ] {
            assert!(HELP.contains(option));
        }
    }
}
