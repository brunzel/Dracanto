//! The playlists in a list: put the selected song into them, and change them.
//! The songs of a list are looked up in the library once per change, not in
//! every frame.

use rsing_library::playlists::{NameProblem, Playlist, SongFinder, NAME_MAX};
use rsing_library::{Playlists, SongIndexEntry};

use crate::i18n::{counted, message, tr};
use crate::list_panel::{Cursor, Line, Press, View};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Page {
    Lists,
    Songs(usize),
    /// Type the name of a new list or of this one.
    Name {
        list: Option<usize>,
        typed: String,
    },
    /// Shall this list really go? The answer is no until somebody says yes.
    Delete {
        list: usize,
        yes: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PlaylistPanel {
    page: Page,
    lists: Cursor,
    songs: Cursor,
    /// Library indices of the songs of the open list.
    places: Vec<Option<usize>>,
    /// The song of the song selection.
    song: Option<usize>,
    /// There is no list yet: whoever does not name one wants none.
    first: bool,
    /// Which lists have it. Thousands of names take too long for every frame.
    marked: Vec<bool>,
    /// Something that went wrong or was just done.
    pub notice: Option<String>,
    /// A medley cannot begin here.
    pub no_medley: bool,
}

/// What the application has to do after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    /// Save the lists and show them in the song selection.
    Changed,
    /// The song is in this list now, or no longer. That was all: save and close.
    Done(usize),
    /// The same, and this list has another name.
    Renamed(usize),
    Import,
    Export(usize),
    Medley(usize),
    /// Show the list in the song selection, with this song of the library.
    Show(usize, Option<usize>),
}

impl PlaylistPanel {
    pub fn new(song: Option<usize>, lists: &Playlists, library: &[SongIndexEntry]) -> Self {
        let mut panel = Self {
            page: Page::Lists,
            lists: Cursor::default(),
            songs: Cursor::default(),
            places: Vec::new(),
            song,
            first: false,
            marked: Vec::new(),
            notice: None,
            no_medley: false,
        };
        panel.mark(lists, library);
        panel
    }

    /// Ask for the name of a first list for this song, and for nothing else.
    pub fn first(song: usize, lists: &Playlists, library: &[SongIndexEntry]) -> Self {
        Self {
            page: Page::Name {
                list: None,
                typed: String::new(),
            },
            first: true,
            ..Self::new(Some(song), lists, library)
        }
    }

    /// Look up which lists have the song, after every change of them.
    fn mark(&mut self, lists: &Playlists, library: &[SongIndexEntry]) {
        let song = self.song.and_then(|song| library.get(song));
        self.marked = song.map_or(Vec::new(), |song| {
            let lists = lists.all().iter();
            lists.map(|list| list.position(song).is_some()).collect()
        });
    }

    /// Whether letters are part of a name now.
    pub fn typing(&self) -> bool {
        matches!(self.page, Page::Name { .. })
    }

    /// The name so far.
    pub fn name(&self) -> Option<&str> {
        match &self.page {
            Page::Name { typed, .. } => Some(typed),
            _ => None,
        }
    }

    /// Select a list, for example one that was just imported.
    pub fn select(&mut self, list: usize, lists: &Playlists, library: &[SongIndexEntry]) {
        self.mark(lists, library);
        self.show_list(list, lists);
    }

    fn show_list(&mut self, list: usize, lists: &Playlists) {
        self.page = Page::Lists;
        self.lists.go(list, lists.all().len() + 1);
    }

    pub fn type_char(&mut self, c: char) {
        if let Page::Name { typed, .. } = &mut self.page {
            if !c.is_control() && typed.chars().count() < NAME_MAX {
                typed.push(c);
                self.notice = None;
            }
        }
    }

    pub fn press(
        &mut self,
        press: Press,
        lists: &mut Playlists,
        library: &[SongIndexEntry],
    ) -> Outcome {
        self.notice = None;
        if self.no_medley && press == Press::Medley {
            return Outcome::Stay;
        }
        let outcome = match self.page.clone() {
            Page::Lists => self.press_lists(press, lists, library),
            Page::Songs(list) => self.press_songs(list, press, lists, library),
            Page::Name { list, typed } => self.press_name(list, typed, press, lists, library),
            Page::Delete { list, yes } => self.press_delete(list, yes, press, lists),
        };
        if matches!(outcome, Outcome::Changed | Outcome::Done(_)) {
            self.mark(lists, library);
        }
        outcome
    }

    fn press_lists(
        &mut self,
        press: Press,
        lists: &mut Playlists,
        library: &[SongIndexEntry],
    ) -> Outcome {
        let count = lists.all().len();
        // The row below the lists makes a new one.
        if self.lists.press(press, count + 1) {
            return Outcome::Stay;
        }
        let list = Some(self.lists.at).filter(|list| *list < count);
        let song = self.song.and_then(|song| library.get(song));
        match (press, list) {
            (Press::Back, _) => return Outcome::Close,
            (Press::Import, _) => return Outcome::Import,
            (Press::New, _) | (Press::Enter | Press::Into, None) => {
                let typed = String::new();
                self.page = Page::Name { list: None, typed };
            }
            (Press::Enter, Some(list)) if song.is_some() => {
                let (at, song) = (self.song.expect("checked"), song.expect("checked"));
                if lists.all()[list].position(song).is_some() {
                    lists.take_out(list, at, library);
                } else {
                    lists.add(list, song);
                }
                return Outcome::Done(list);
            }
            (Press::Enter | Press::Into, Some(list)) => {
                self.page = Page::Songs(list);
                self.songs = Cursor::default();
                self.look_up(list, lists, library);
            }
            (Press::Rename, Some(list)) => self.rename(list, lists),
            (Press::Remove, Some(list)) => self.page = Page::Delete { list, yes: false },
            (Press::Export, Some(list)) => return Outcome::Export(list),
            (Press::Medley, Some(list)) => return Outcome::Medley(list),
            _ => {}
        }
        Outcome::Stay
    }

    fn press_songs(
        &mut self,
        list: usize,
        press: Press,
        lists: &mut Playlists,
        library: &[SongIndexEntry],
    ) -> Outcome {
        let count = lists.all().get(list).map_or(0, |list| list.songs.len());
        if self.songs.press(press, count) {
            return Outcome::Stay;
        }
        let at = self.songs.at;
        match press {
            Press::Back | Press::Out => self.page = Page::Lists,
            Press::Enter => {
                return Outcome::Show(list, self.places.get(at).copied().flatten());
            }
            Press::Remove if at < count => {
                lists.remove(list, at);
                self.look_up(list, lists, library);
                self.songs.go(at, count - 1);
                return Outcome::Changed;
            }
            Press::Earlier | Press::Later => {
                let delta = if press == Press::Earlier { -1 } else { 1 };
                let to = lists.shift(list, at, delta);
                self.songs.go(to, count);
                if to != at {
                    self.places.swap(at, to);
                    return Outcome::Changed;
                }
            }
            Press::Rename => self.rename(list, lists),
            Press::Export => return Outcome::Export(list),
            Press::Medley => return Outcome::Medley(list),
            _ => {}
        }
        Outcome::Stay
    }

    fn press_name(
        &mut self,
        list: Option<usize>,
        mut typed: String,
        press: Press,
        lists: &mut Playlists,
        library: &[SongIndexEntry],
    ) -> Outcome {
        match press {
            Press::Back if self.first => return Outcome::Close,
            Press::Back => {
                self.page = Page::Lists;
                return Outcome::Stay;
            }
            Press::Erase => {
                typed.pop();
                self.page = Page::Name { list, typed };
                return Outcome::Stay;
            }
            Press::Enter => {}
            _ => return Outcome::Stay,
        }
        let done = match list {
            Some(list) => lists.rename(list, &typed).map(|()| list),
            None => lists.create(&typed),
        };
        match (done, list) {
            (Err(problem), _) => {
                let text = match problem {
                    NameProblem::Empty => "The list needs a name.",
                    NameProblem::Taken => "Another list has this name.",
                };
                self.notice = Some(tr(text).into());
                Outcome::Stay
            }
            (Ok(at), Some(_)) => {
                self.show_list(at, lists);
                Outcome::Renamed(at)
            }
            (Ok(at), None) => {
                // Whoever makes a list while a song is selected wants it there.
                if let Some(song) = self.song.and_then(|song| library.get(song)) {
                    lists.add(at, song);
                    return Outcome::Done(at);
                }
                self.show_list(at, lists);
                Outcome::Changed
            }
        }
    }

    fn press_delete(
        &mut self,
        list: usize,
        yes: bool,
        press: Press,
        lists: &mut Playlists,
    ) -> Outcome {
        match press {
            Press::Enter if yes => {
                lists.delete(list);
                self.show_list(list, lists);
                return Outcome::Changed;
            }
            Press::Enter | Press::Back | Press::Out => self.page = Page::Lists,
            Press::Up | Press::Down => self.page = Page::Delete { list, yes: !yes },
            _ => {}
        }
        Outcome::Stay
    }

    fn rename(&mut self, list: usize, lists: &Playlists) {
        if let Some(name) = lists.all().get(list).map(|list| list.name.clone()) {
            self.page = Page::Name {
                list: Some(list),
                typed: name,
            };
        }
    }

    fn look_up(&mut self, list: usize, lists: &Playlists, library: &[SongIndexEntry]) {
        let list = lists.all().get(list);
        self.places = list.map_or(Vec::new(), |list| SongFinder::new(library).places(list));
    }

    /// Go to a row, as a click does. Returns whether it was selected already.
    pub fn go(&mut self, row: usize, lists: &Playlists) -> bool {
        let cursor = match &mut self.page {
            Page::Lists => (&mut self.lists, lists.all().len() + 1),
            Page::Songs(list) => {
                let count = lists.all().get(*list).map_or(0, |list| list.songs.len());
                (&mut self.songs, count)
            }
            Page::Delete { yes, .. } => {
                let same = *yes == (row == 1);
                *yes = row == 1;
                return same;
            }
            Page::Name { .. } => return false,
        };
        let same = cursor.0.at == row;
        cursor.0.go(row, cursor.1);
        same
    }

    pub fn view(&self, lists: &Playlists, library: &[SongIndexEntry]) -> View {
        let song = self.song.and_then(|song| library.get(song));
        let mut view = match &self.page {
            Page::Lists => self.view_lists(lists, song),
            Page::Songs(list) => match lists.all().get(*list) {
                Some(list) => self.view_songs(list, library),
                None => View::default(),
            },
            Page::Name { list, typed } => {
                let title = match list {
                    Some(_) => "Rename playlist",
                    None => "New playlist",
                };
                View {
                    title: tr(title).into(),
                    note: tr("Type a name for the playlist").into(),
                    field: Some(typed.clone()),
                    ..Default::default()
                }
                .button("Enter", tr("Save"), Press::Enter)
                .button("Esc", tr("Cancel"), Press::Back)
            }
            Page::Delete { list, yes } => {
                let name = lists.all().get(*list).map(|list| list.name.clone());
                let name = name.unwrap_or_default();
                let mut answers = Cursor::default();
                answers.go(usize::from(*yes), 2);
                View {
                    title: message("Delete the playlist {name}?", &[("name", name)]),
                    note: tr("The songs stay in your library.").into(),
                    ..Default::default()
                }
                .rows(&answers, 2, |row| match row {
                    0 => Line::new("arrow_left", tr("Keep it")),
                    _ => Line::new("cross", tr("Delete it")),
                })
                .button("Enter", tr("Select"), Press::Enter)
                .button("Esc", tr("Cancel"), Press::Back)
            }
        };
        if let Some(notice) = &self.notice {
            (view.note, view.alert) = (notice.clone(), true);
        }
        if self.no_medley {
            view.buttons.retain(|button| button.press != Press::Medley);
        }
        view
    }

    fn view_lists(&self, lists: &Playlists, song: Option<&SongIndexEntry>) -> View {
        let all = lists.all();
        let line = |i: usize| {
            let Some(list) = all.get(i) else {
                return Line::new("sparkle", tr("New playlist"));
            };
            let icon = match self.marked.get(i) {
                Some(true) => "check",
                _ => "disc",
            };
            Line::new(icon, &list.name).detail(counted("1 song", "{n} songs", list.songs.len()))
        };
        let view = View {
            title: tr("Playlists").into(),
            note: song.map_or(String::new(), |song| {
                format!("{} – {}", song.artist, song.title)
            }),
            ..Default::default()
        }
        .rows(&self.lists, all.len() + 1, line);
        let view = match (all.get(self.lists.at), song) {
            (None, _) => view.button("Enter", tr("New playlist"), Press::Enter),
            (Some(_), song) => {
                let listed = song.and(self.marked.get(self.lists.at));
                let view = match listed {
                    Some(true) => view.button("Enter", tr("Take the song out"), Press::Enter),
                    Some(false) => view.button("Enter", tr("Add the song"), Press::Enter),
                    None => view,
                };
                view.button("→", tr("Show songs"), Press::Into)
                    .button("F2", tr("Rename"), Press::Rename)
                    .button("Del", tr("Delete list"), Press::Remove)
                    .button("F7", tr("Export"), Press::Export)
                    .button("F9", tr("Medley"), Press::Medley)
            }
        };
        view.button("F3", tr("New playlist"), Press::New)
            .button("F4", tr("Import"), Press::Import)
            .button("Esc", tr("Close"), Press::Back)
    }

    fn view_songs(&self, list: &Playlist, library: &[SongIndexEntry]) -> View {
        let missing = self.places.iter().filter(|place| place.is_none()).count();
        let line = |i: usize| {
            let song = &list.songs[i];
            let place = self.places.get(i).copied().flatten();
            // The library knows the spelling of today.
            let found = place.and_then(|index| library.get(index));
            let (artist, title) = found.map_or((&song.artist, &song.title), |found| {
                (&found.artist, &found.title)
            });
            Line {
                quiet: found.is_none(),
                detail: match found {
                    None => tr("not in your library").into(),
                    Some(found) if found.facts.duet => crate::duet_sign().into(),
                    Some(_) => String::new(),
                },
                ..Line::new("music_note", format!("{}. {artist} – {title}", i + 1))
            }
        };
        let note = match missing {
            0 => counted("1 song", "{n} songs", list.songs.len()),
            missing => message(
                "Songs: {n}, not in your library: {missing}",
                &[
                    ("n", list.songs.len().to_string()),
                    ("missing", missing.to_string()),
                ],
            ),
        };
        let view = View {
            title: list.name.clone(),
            note,
            empty: tr("This playlist is empty.").into(),
            ..Default::default()
        }
        .rows(&self.songs, list.songs.len(), line);
        let view = match list.songs.is_empty() {
            true => view,
            false => view
                .button("Enter", tr("Show in the song list"), Press::Enter)
                .button("Alt+↑", tr("Up"), Press::Earlier)
                .button("Alt+↓", tr("Down"), Press::Later)
                .button("Del", tr("Take the song out"), Press::Remove)
                .button("F9", tr("Medley"), Press::Medley),
        };
        view.button("F2", tr("Rename"), Press::Rename)
            .button("F7", tr("Export"), Press::Export)
            .button("Esc", tr("Back"), Press::Back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Press::*;

    fn song(title: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: title.into(),
            lyrics: Default::default(),
            artist: "Test".into(),
            txt_path: format!("{title}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: format!("v1:{title}"),
                ..Default::default()
            },
        }
    }

    fn library() -> Vec<SongIndexEntry> {
        ["One", "Two", "Three"].map(song).into()
    }

    fn titles(lists: &Playlists, list: usize) -> Vec<&str> {
        let songs = lists.all()[list].songs.iter();
        songs.map(|song| song.title.as_str()).collect()
    }

    fn write(panel: &mut PlaylistPanel, name: &str) {
        name.chars().for_each(|c| panel.type_char(c));
    }

    #[test]
    fn a_new_list_gets_the_selected_song_and_enter_takes_it_out_again() {
        let (library, mut lists) = (library(), Playlists::default());
        let mut panel = PlaylistPanel::new(Some(1), &lists, &library);
        // Nobody types into the list of lists.
        write(&mut panel, "x");
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Stay);
        assert!(panel.typing());
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Stay);
        assert!(panel.notice.is_some(), "it needs a name");
        write(&mut panel, "Partyy");
        panel.press(Erase, &mut lists, &library);
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Done(0));
        assert_eq!(lists.all()[0].name, "Party");
        assert_eq!(titles(&lists, 0), ["Two"]);
        // The next one asks nothing: the list is selected already.
        for (song, wanted) in [(1, vec![]), (1, vec!["Two"]), (2, vec!["Two", "Three"])] {
            let mut panel = PlaylistPanel::new(Some(song), &lists, &library);
            assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Done(0));
            assert_eq!(titles(&lists, 0), wanted);
        }
        let mut panel = PlaylistPanel::new(Some(0), &lists, &library);
        assert_eq!(panel.press(Back, &mut lists, &library), Outcome::Close);
    }

    #[test]
    fn without_a_list_the_song_gets_one_with_a_name_or_none() {
        let (library, mut lists) = (library(), Playlists::default());
        let mut panel = PlaylistPanel::first(2, &lists, &library);
        assert!(panel.typing());
        assert_eq!(panel.press(Back, &mut lists, &library), Outcome::Close);
        write(&mut panel, "Party");
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Done(0));
        assert_eq!(titles(&lists, 0), ["Three"]);
    }

    #[test]
    fn a_check_mark_follows_every_change_of_the_lists() {
        let (library, mut lists) = (library(), Playlists::default());
        for name in ["A", "B"] {
            lists.create(name).unwrap();
        }
        lists.add(1, &library[1]);
        let mut panel = PlaylistPanel::new(Some(1), &lists, &library);
        let marks = |panel: &PlaylistPanel, lists: &Playlists| -> Vec<bool> {
            let view = panel.view(lists, &library);
            view.lines
                .iter()
                .map(|line| line.icon == Some("check"))
                .collect()
        };
        // The last row makes a new list.
        assert_eq!(marks(&panel, &lists), [false, true, false]);
        panel.press(Enter, &mut lists, &library);
        assert_eq!(marks(&panel, &lists), [true, true, false]);
        panel.press(Enter, &mut lists, &library);
        assert_eq!(marks(&panel, &lists), [false, true, false]);
        for key in [Remove, Down, Enter] {
            panel.press(key, &mut lists, &library);
        }
        assert_eq!(marks(&panel, &lists), [true, false]);
        // An imported list with the name of the song.
        let imported = rsing_library::playlists::read_upl(b"Test : Two\n", "C", &library);
        let at = lists.insert(imported.list);
        panel.select(at, &lists, &library);
        assert_eq!(marks(&panel, &lists), [true, true, false]);
        // Taken out in the list itself.
        for key in [Into, Remove, Back] {
            panel.press(key, &mut lists, &library);
        }
        assert_eq!(marks(&panel, &lists), [true, false, false]);
    }

    #[test]
    fn a_list_is_renamed_and_deleted_only_after_a_yes() {
        let (library, mut lists) = (library(), Playlists::default());
        for name in ["A", "B"] {
            lists.create(name).unwrap();
        }
        let mut panel = PlaylistPanel::new(None, &lists, &library);
        panel.press(Rename, &mut lists, &library);
        panel.press(Erase, &mut lists, &library);
        write(&mut panel, "b");
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Stay);
        assert!(panel.notice.is_some(), "the name is taken");
        write(&mut panel, "2");
        let outcome = panel.press(Enter, &mut lists, &library);
        assert_eq!((outcome, panel.typing()), (Outcome::Renamed(0), false));
        assert_eq!(lists.all()[0].name, "b2");

        for no in [Enter, Back] {
            panel.press(Remove, &mut lists, &library);
            assert_eq!(panel.press(no, &mut lists, &library), Outcome::Stay);
            assert_eq!(lists.all().len(), 2);
        }
        panel.press(Remove, &mut lists, &library);
        panel.press(Down, &mut lists, &library);
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Changed);
        assert_eq!(lists.all().len(), 1);
        assert_eq!(lists.all()[0].name, "B");
        // The row for a new list has nothing to rename or delete.
        panel.press(Last, &mut lists, &library);
        panel.press(Remove, &mut lists, &library);
        panel.press(Rename, &mut lists, &library);
        assert_eq!(panel.page, Page::Lists);
    }

    #[test]
    fn a_song_that_is_taken_out_is_out_even_if_its_chart_was_changed() {
        let (mut library, mut lists) = (library(), Playlists::default());
        let list = lists.create("L").unwrap();
        for song in &library {
            lists.add(list, song);
        }
        library[1].facts.key = "v1:changed".into();
        let found = |lists: &Playlists, library: &[SongIndexEntry]| {
            rsing_library::playlist_songs(&lists.all()[list], library)
        };
        let mut panel = PlaylistPanel::new(Some(1), &lists, &library);
        panel.press(Enter, &mut lists, &library);
        assert_eq!(found(&lists, &library), [0, 1, 2]);
        assert_eq!(panel.press(Enter, &mut lists, &library), Outcome::Done(0));
        assert_eq!(found(&lists, &library), [0, 2]);
        assert_eq!(lists.all()[list].songs.len(), 2);
    }

    #[test]
    fn songs_are_moved_taken_out_and_found() {
        let (mut library, mut lists) = (library(), Playlists::default());
        let list = lists.create("L").unwrap();
        for song in &library {
            lists.add(list, song);
        }
        library.remove(1);
        let mut panel = PlaylistPanel::new(None, &lists, &library);
        panel.press(Enter, &mut lists, &library);
        let view = panel.view(&lists, &library);
        assert_eq!((view.count, view.lines[1].quiet), (3, true));
        assert_eq!(panel.press(Earlier, &mut lists, &library), Outcome::Stay);
        assert_eq!(panel.press(Later, &mut lists, &library), Outcome::Changed);
        assert_eq!(titles(&lists, list), ["Two", "One", "Three"]);
        assert_eq!(
            panel.press(Enter, &mut lists, &library),
            Outcome::Show(0, Some(0))
        );
        panel.press(First, &mut lists, &library);
        let missing = Outcome::Show(0, None);
        assert_eq!(panel.press(Enter, &mut lists, &library), missing);
        assert_eq!(panel.press(Remove, &mut lists, &library), Outcome::Changed);
        assert_eq!(titles(&lists, list), ["One", "Three"]);
        assert!(!panel.view(&lists, &library).lines[0].quiet);
        assert!(!panel.go(1, &lists));
        assert!(panel.go(1, &lists), "a second click opens it");
        panel.press(Out, &mut lists, &library);
        assert_eq!(panel.page, Page::Lists);
        assert_eq!(
            panel.press(Medley, &mut lists, &library),
            Outcome::Medley(0)
        );
    }
}
