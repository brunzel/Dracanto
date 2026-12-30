//! The menu of the selected song. It lists only what can be done now.

use crate::i18n::tr;
use crate::list_panel::{Cursor, Line, Press, View};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Sing,
    /// Choose who sings before this song starts.
    Together,
    /// Begin a medley with it; more songs can follow.
    Medley,
    /// Put the song into the queue of the medley.
    Queue,
    /// Sing random songs of the group at once.
    QuickMedley,
    /// Fill the queue with the whole group.
    GroupMedley,
    Playlist,
    Favourite,
    /// Everybody who sang the song.
    Ranking,
    RandomSong,
    /// Listen to random songs without singing.
    Playback,
    /// Read all song folders again.
    ReadSongs,
    CheckFile,
    Editor,
}

impl Entry {
    const ALL: [Self; 14] = [
        Self::Sing,
        Self::Together,
        Self::Medley,
        Self::Queue,
        Self::QuickMedley,
        Self::GroupMedley,
        Self::Playlist,
        Self::Favourite,
        Self::Ranking,
        Self::RandomSong,
        Self::Playback,
        Self::ReadSongs,
        Self::CheckFile,
        Self::Editor,
    ];
}

/// What the menu has to know about the song and the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Offers {
    /// "Artist – Title"
    pub song: String,
    pub favourite: bool,
    /// The song has an excerpt that a medley can use.
    pub medley: bool,
    /// Songs are chosen for a medley, not for a round of their own.
    pub queueing: bool,
    /// Songs of the shown group that a medley can use.
    pub group_songs: usize,
    /// Karaoke: nobody chooses who sings, and a medley is another mode.
    pub karaoke: bool,
    /// A controller is used. The song editor needs a keyboard and a mouse.
    pub gamepad: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SongMenu {
    offers: Offers,
    entries: Vec<Entry>,
    pub cursor: Cursor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    Chosen(Entry),
}

impl SongMenu {
    pub fn new(offers: Offers) -> Self {
        let shown = |entry: &Entry| match entry {
            Entry::Together | Entry::Medley | Entry::QuickMedley | Entry::GroupMedley
                if offers.karaoke =>
            {
                false
            }
            Entry::Sing | Entry::Together | Entry::Playback => !offers.queueing,
            Entry::Editor => !offers.queueing && !offers.gamepad,
            Entry::Medley => offers.medley && !offers.queueing,
            Entry::Queue => offers.medley && offers.queueing,
            Entry::QuickMedley => offers.group_songs > 1 && !offers.queueing,
            Entry::GroupMedley => offers.group_songs > 1,
            Entry::Playlist | Entry::Favourite | Entry::Ranking => true,
            Entry::RandomSong | Entry::ReadSongs | Entry::CheckFile => true,
        };
        Self {
            entries: Entry::ALL.into_iter().filter(shown).collect(),
            cursor: Cursor::default(),
            offers,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn press(&mut self, press: Press) -> Outcome {
        match press {
            Press::Back => Outcome::Close,
            Press::Enter => Outcome::Chosen(self.entries[self.cursor.at]),
            press => {
                self.cursor.press(press, self.entries.len());
                Outcome::Stay
            }
        }
    }

    pub fn view(&self) -> View {
        let offers = &self.offers;
        let line = |i: usize| {
            let (icon, text) = match self.entries[i] {
                Entry::Sing => ("mic", "Sing"),
                Entry::Together => ("users", "Sing together"),
                Entry::Medley => ("music_note", "Medley with this song"),
                Entry::Queue => ("music_note", "Add to the queue"),
                Entry::QuickMedley => ("dice", "Medley of 5 random songs"),
                Entry::GroupMedley if offers.queueing => ("disc", "Add the whole group"),
                Entry::GroupMedley => ("disc", "Medley from this group"),
                Entry::Playlist => ("playlist_add", "Playlists"),
                Entry::Favourite if offers.favourite => ("heart", "Remove from favorites"),
                Entry::Favourite => ("heart_outline", "Add to favorites"),
                Entry::Ranking => ("trophy", "Ranking"),
                Entry::RandomSong => ("dice", "Random song from all groups"),
                Entry::Playback => ("play", "Playback without singing"),
                Entry::ReadSongs => ("reload", "Read the songs again"),
                Entry::CheckFile => ("check", "Check song file"),
                Entry::Editor => ("gear", "Edit song"),
            };
            let detail = match self.entries[i] {
                Entry::Sing | Entry::Queue => crate::pad::key_name("Enter"),
                Entry::Together => tr("Choose who sings").into(),
                Entry::GroupMedley => {
                    crate::i18n::counted("1 song", "{n} songs", offers.group_songs)
                }
                Entry::Favourite => "F3".into(),
                Entry::Playlist => crate::pad::key_name("Shift+F5"),
                Entry::RandomSong => crate::pad::key_name("Shift+Tab"),
                Entry::Playback => "F7".into(),
                Entry::ReadSongs => crate::pad::key_name("Ctrl+R"),
                Entry::QuickMedley => "F2".into(),
                Entry::Medley => "F9".into(),
                _ => String::new(),
            };
            Line::new(icon, tr(text)).detail(detail)
        };
        View {
            title: tr("Song menu").into(),
            note: offers.song.clone(),
            ..Default::default()
        }
        .rows(&self.cursor, self.entries.len(), line)
        .button("Enter", tr("Select"), Press::Enter)
        .button("Esc", tr("Close"), Press::Back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(medley: bool, queueing: bool, group_songs: usize) -> SongMenu {
        SongMenu::new(Offers {
            medley,
            queueing,
            group_songs,
            ..Default::default()
        })
    }

    #[test]
    fn the_menu_offers_only_what_is_possible() {
        let all = menu(true, false, 5);
        assert!(all.entries().contains(&Entry::Medley));
        assert!(all.entries().contains(&Entry::GroupMedley));
        assert!(!all.entries().contains(&Entry::Queue));
        let plain = menu(false, false, 1);
        for entry in [
            Entry::Medley,
            Entry::Queue,
            Entry::QuickMedley,
            Entry::GroupMedley,
        ] {
            assert!(plain.entries().contains(&Entry::Ranking));
            assert!(!plain.entries().contains(&entry));
        }
        // While a medley is put together nothing else can begin.
        let queue = menu(true, true, 5);
        assert_eq!(queue.entries()[0], Entry::Queue);
        for entry in [
            Entry::Sing,
            Entry::Together,
            Entry::Medley,
            Entry::QuickMedley,
            Entry::Playback,
            Entry::Editor,
        ] {
            assert!(!queue.entries().contains(&entry));
        }
        // Karaoke has no players and is no medley.
        let karaoke = SongMenu::new(Offers {
            medley: true,
            group_songs: 5,
            karaoke: true,
            ..Default::default()
        });
        let without: Vec<_> = (all.entries().iter())
            .filter(|entry| !karaoke.entries().contains(entry))
            .collect();
        assert_eq!(
            without,
            [
                &Entry::Together,
                &Entry::Medley,
                &Entry::QuickMedley,
                &Entry::GroupMedley
            ]
        );
        let gamepad = SongMenu::new(Offers {
            gamepad: true,
            ..Default::default()
        });
        assert!(!gamepad.entries().contains(&Entry::Editor));
    }

    #[test]
    fn keys_choose_and_leave() {
        let mut menu = menu(true, false, 5);
        assert_eq!(menu.press(Press::Enter), Outcome::Chosen(Entry::Sing));
        assert_eq!(menu.press(Press::Up), Outcome::Stay);
        assert_eq!(menu.press(Press::Enter), Outcome::Chosen(Entry::Editor));
        assert_eq!(menu.press(Press::Back), Outcome::Close);
        let view = menu.view();
        assert_eq!(view.selected, menu.entries().len() - 1);
        assert_eq!(view.first + view.lines.len(), view.count);
    }
}
