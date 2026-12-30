//! Phones as microphones. A guest scans a picture that lies over any screen, and says at
//! the phone who they are. The phone belongs to that person from then on: whoever sings
//! next has the own phone as microphone, whatever place the round gives them.

use super::*;
use rsing_library::Settings;
use rsing_phone::room::Room;
use rsing_phone::wishes::Microphone;
use rsing_phone::Phones;
use rsing_platform::config;
use rsing_platform::mic::{self, Assignments, MicState};
use rsing_render::ThemePalette;
use rsing_ui::mic_test::Assignment;
use rsing_ui::open_mic::{draw_picture, CONNECTED, SCAN, SING_WITH_PHONE, UNREACHABLE};
use rsing_ui::{pad, starlight};

/// Opens and closes the picture.
pub(super) const KEY: KeyCode = KeyCode::F10;
/// How often phones that left are looked for and new ones are saved.
const TIDY_MS: f64 = 1_000.0;

/// The delay of a microphone. Phones of one model share theirs, so a guest whose model
/// is known sings at once.
pub(super) fn delay_of(settings: &Settings, input: Option<&Assignment>) -> i64 {
    let phone = input.and_then(|input| mic::remote_input(&input.0));
    match phone {
        Some(phone) => settings.phone_delay_of(phone.model()),
        None => settings.mic_delay_of(input),
    }
}

/// Whether this input is a phone that is off or away.
pub(super) fn phone_missing(name: &str) -> bool {
    mic::remote_input(name).is_some_and(|phone| phone.state().phone_missing())
}

pub(super) fn set_delay(settings: &mut Settings, input: &Assignment, delay_ms: i64) {
    match mic::remote_input(&input.0) {
        Some(phone) => settings.set_phone_delay(phone.model(), delay_ms),
        None => settings.set_mic_delay(input, delay_ms),
    }
}

/// The page for the phones, and the picture that leads there.
#[derive(Default)]
pub(super) struct PhoneDesk {
    /// Nobody can connect before somebody asks for the picture.
    phones: Option<Phones>,
    /// The same room at the addresses that the computer had before. It may get one of them
    /// again, and then the printed picture has to work.
    before: Vec<Phones>,
    shown: bool,
    tidy_ms: f64,
    /// The inputs of the song that is sung.
    song: Assignments,
    watch: Watch,
}

/// Decides when the song waits for a phone.
#[derive(Default)]
struct Watch {
    /// Whose phone was missing when somebody let the song go on. It goes on without them
    /// until their phones are back.
    waived: [bool; mic::MAX_PLAYERS],
    /// The song was paused in the last frame.
    paused: bool,
}

impl Watch {
    /// Once per frame, with the microphones of the singers. Returns whether the running
    /// song has to pause now.
    fn look(&mut self, mics: &[MicState], paused: bool) -> bool {
        if paused {
            self.paused = true;
            return false;
        }
        let goes_on = std::mem::take(&mut self.paused);
        let mut lost = false;
        for (waived, mic) in self.waived.iter_mut().zip(mics) {
            let missing = mic.phone_missing();
            // Whoever continued has seen whose phone is missing.
            *waived = missing && (*waived || goes_on);
            lost |= missing && !*waived;
        }
        lost
    }
}

fn folder() -> std::path::PathBuf {
    config::user_config_dir().join("phones")
}

/// Ten minutes in the best usual quality. More is no song.
const MAX_SOUND_BYTES: usize = 512 << 20;

/// A small copy of a song for the preview on a phone, decoded as for the game.
fn small_copy(path: &std::path::Path) -> Option<Vec<u8>> {
    let sound = rsing_audio::decode_audio_limited(path, MAX_SOUND_BYTES);
    let small = sound.and_then(|sound| {
        rsing_video::small_sound(&sound.samples, sound.channels, sound.sample_rate)
    });
    small
        .map_err(|error| eprintln!("[phones] {}: sent as it is: {error}", path.display()))
        .ok()
}

impl PhoneDesk {
    pub(super) fn phones(&self) -> Option<&Phones> {
        self.phones.as_ref()
    }

    /// A page that a test has opened.
    #[cfg(test)]
    pub(super) fn set_phones(&mut self, phones: Phones) {
        phones.room().set_shrink(small_copy);
        self.phones = Some(phones);
    }

    pub(super) fn room(&self) -> Option<&Room> {
        self.phones
            .iter()
            .chain(&self.before)
            .next()
            .map(Phones::room)
    }

    /// At the start of the game: the phones of the last time look for their page.
    pub(super) fn expect(&mut self) {
        if !cfg!(test) && rsing_phone::expects_phones(&folder()) {
            self.connect();
        }
    }

    /// Open the page, or open it again if the computer is in another network.
    pub(super) fn connect(&mut self) {
        // Tests connect no phones, and no other computer sees them.
        if cfg!(test) {
            return;
        }
        // With several networks, the automatic choice may be the wrong one.
        let wanted = std::env::var("RSING_PHONE_ADDRESS").ok();
        let wanted = wanted.and_then(|address| address.parse().ok());
        match wanted.or_else(rsing_phone::local_address) {
            Some(address) => self.move_to(address, rsing_phone::PORT),
            // The page stays: the network may come back.
            None if self.phones.is_some() => {}
            None => eprintln!("[phones] this computer is in no network"),
        }
    }

    /// The phones find the page at this address from now on.
    pub(super) fn move_to(&mut self, address: std::net::IpAddr, port: u16) {
        let same = |phones: &Phones| phones.host().ip() == address;
        if self.phones.as_ref().is_some_and(same) {
            return;
        }
        self.before.extend(self.phones.take());
        if let Some(at) = self.before.iter().position(same) {
            self.phones = Some(self.before.swap_remove(at));
            return;
        }
        let opened = match self.before.first() {
            Some(known) => known.open_also(address, port),
            None => Phones::open(&folder(), address, port)
                .inspect(|phones| phones.room().set_shrink(small_copy)),
        };
        self.phones = opened.map_err(|error| eprintln!("[phones] {error}")).ok();
    }
}

/// Everybody's input: the one that this person has chosen, which may be a phone, or else
/// the `saved` one of the place.
fn with_phones(
    saved: &Assignments,
    singers: &[String],
    chosen: &[(String, Microphone)],
) -> Assignments {
    let of = |singer: &String| chosen.iter().find(|(person, _)| person == singer);
    let own: Assignments = singers
        .iter()
        .enumerate()
        .filter_map(|(place, singer)| Some((place as i64, of(singer)?.1.clone())))
        .collect();
    let mut inputs = saved.clone();
    // Nobody else has to share it while there is another one.
    inputs.retain(|_, input| !own.values().any(|taken| taken == input));
    inputs.extend(own);
    inputs
}

/// The colors that the page of the phones uses, under the same names as in the game.
fn style_sheet(palette: &ThemePalette) -> String {
    let hex = |color: Color| {
        let [r, g, b, _] = color.0.map(|part| (part * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let mut colors = vec![
        ("bg".to_string(), palette.bg),
        ("panel".to_string(), palette.panel),
        ("soft".to_string(), palette.surface_soft),
        ("border".to_string(), palette.panel_border),
        ("text".to_string(), palette.text),
        ("dim".to_string(), palette.text_dim),
        ("accent".to_string(), palette.accent),
        ("on-accent".to_string(), palette.ink_on(palette.accent)),
        ("gold".to_string(), palette.gold),
        ("good".to_string(), palette.good()),
        ("bad".to_string(), palette.danger),
    ];
    let players = palette.player_colors().into_iter().enumerate();
    colors.extend(players.map(|(player, color)| (format!("player{}", player + 1), color)));
    let scheme = match palette.ink_on(palette.bg) == Color::BLACK {
        true => "light",
        false => "dark",
    };
    let lines = colors
        .into_iter()
        .map(|(name, color)| format!("--{name}:{};", hex(color)));
    format!(
        ":root{{color-scheme:{scheme};{}}}",
        lines.collect::<String>()
    )
}

/// Every channel of the microphones at the computer.
fn wired(devices: &[mic::DeviceSpec]) -> Vec<Microphone> {
    let own = devices.iter().filter(|device| !device.remote);
    let channels = |device: &mic::DeviceSpec| {
        let name = device.name.clone();
        let count = device.max_input_channels.min(mic::MAX_PLAYERS) as i64;
        (0..count)
            .map(move |channel| (name.clone(), channel))
            .collect::<Vec<_>>()
    };
    own.flat_map(channels).collect()
}

fn named(names: &[String]) -> Vec<String> {
    let name = |(i, name): (usize, &String)| match name.trim() {
        "" => numbered("Player {n}", i + 1),
        _ => name.clone(),
    };
    names.iter().enumerate().map(name).collect()
}

impl App {
    pub(super) fn toggle_phones(&mut self) {
        self.phone_desk.shown = !self.phone_desk.shown;
        if self.phone_desk.shown {
            self.connect_phones();
        }
    }

    /// Open the page of the phones. A new room gets everything that guests can choose.
    pub(super) fn connect_phones(&mut self) {
        let known = self.phone_desk.room().is_some();
        self.phone_desk.connect();
        if !known && self.phone_desk.room().is_some() && self.open_mic.page.running {
            self.offer_songs();
            self.offer_profiles(self.open_mic.profiles.clone());
        }
    }

    /// Returns whether the key belongs to the picture. Everything else goes on below it.
    pub(super) fn phones_key(&mut self, key: KeyCode) -> bool {
        let closes = self.phone_desk.shown && key == KeyCode::Escape;
        if key == KEY || closes {
            self.toggle_phones();
        }
        key == KEY || closes
    }

    /// Who sings now or next, by place.
    fn singers(&self) -> Vec<String> {
        if self.game.state == AppState::PlayerSelect {
            let players = &self.player_select;
            return named(&players.names[..players.num_players]);
        }
        if self.game.state == AppState::PitchTest {
            // This page has all places, also those that nobody has now.
            let mut names = match self.game.players.names.as_slice() {
                [] => self.settings.player_names.clone(),
                names => names.to_vec(),
            };
            names.resize(mic::MAX_PLAYERS, String::new());
            return named(&names);
        }
        named(&self.game.players.names)
    }

    /// Everybody who may choose a phone: the whole party, or the singers.
    fn people(&self) -> Vec<String> {
        let mut people = if self.open_mic.page.running {
            let everybody = self.phone_desk.room().map(Room::everybody);
            let names = everybody.into_iter().flatten().map(|singer| singer.name);
            names.collect()
        } else if let Some(game) = &self.contest.game {
            let mut names = game.names();
            // Teams keep theirs together.
            if game.kind() != rsing_library::ContestKind::Teams {
                names.sort();
            }
            named(&names)
        } else {
            match self.singers() {
                names if names.is_empty() => named(&self.settings.player_names),
                names => names,
            }
        };
        if self.game.state == AppState::PitchTest {
            // Every place of that page can get a phone.
            people.extend(self.singers());
        }
        let mut seen = std::collections::HashSet::new();
        people.retain(|name| seen.insert(name.clone()));
        people
    }

    /// The input of every place, with the phones of the singers.
    pub(super) fn inputs(&self) -> Assignments {
        let chosen = self.phone_desk.room().map(Room::microphones);
        let chosen = chosen.unwrap_or_default();
        with_phones(&self.settings.channel_map, &self.singers(), &chosen)
    }

    /// Somebody chose a microphone on the microphone page. What concerns a phone is for
    /// this evening, the rest is saved for the place.
    pub(super) fn keep_input(&mut self, place: i64, input: Microphone) {
        let singers = self.singers();
        let singer = singers.get(place as usize);
        let room = self.phone_desk.room();
        let given = singer
            .zip(room)
            .is_some_and(|(s, room)| room.give(s, &input));
        if !given && mic::remote_input(&input.0).is_none() {
            self.settings.channel_map.insert(place, input);
        }
    }

    /// The colors of the game for the page of the phones.
    fn phone_theme(&self) -> String {
        let palette = self
            .theme_catalog
            .palette_for(&self.settings.theme, "player_select");
        style_sheet(&palette)
    }

    /// Once per frame: tell the phones who is there, and let somebody whose phone comes
    /// late go on singing with it.
    pub(super) fn follow_phones(&mut self, dt_ms: f64) {
        if self.phone_desk.phones.is_none() {
            return;
        }
        // The picture on the screen leads nowhere once the computer has left the network.
        let seen = self.phone_desk.shown || self.open_mic.page.running;
        let due = seen && self.phone_desk.tidy_ms + dt_ms >= TIDY_MS;
        if due && self.phone_desk.phones.as_ref().is_some_and(Phones::gone) {
            self.connect_phones();
        }
        let (people, theme) = (self.people(), self.phone_theme());
        let measured = self.pitch_test.as_ref().is_some_and(|page| page.measures());
        let desk = &mut self.phone_desk;
        let Some(phones) = &desk.phones else {
            return;
        };
        phones.room().set_people(people);
        phones.room().set_theme(&theme);
        if let Some(devices) = mic::input_devices() {
            phones.room().offer_microphones(wired(&devices.list));
        }
        phones.room().set_calibration(measured.then_some(0.0));
        desk.tidy_ms += dt_ms;
        if desk.tidy_ms >= TIDY_MS {
            desk.tidy_ms = 0.0;
            phones.room().tidy();
            phones.keep();
        }
        if self.game.state != AppState::Gameplay || self.game.session.karaoke {
            return;
        }
        let inputs = self.inputs();
        if let Screen::Gameplay(session) = &mut self.screen {
            if inputs != self.phone_desk.song {
                microphones::listen(&mut session.mic, session.num_players, &inputs);
                // The song was sung into two microphones and tells the delay of neither.
                session.playback.delay_changed = true;
                self.phone_desk.song = inputs;
            }
        }
        self.pause_for_phones();
    }

    /// The song waits for a singer whose phone is gone. Nobody gets another microphone
    /// without having chosen it.
    fn pause_for_phones(&mut self) {
        let Screen::Gameplay(session) = &mut self.screen else {
            return;
        };
        let watch = &mut self.phone_desk.watch;
        let mics = session.mic.states();
        let pauses = watch.look(&mics[..session.num_players], session.paused);
        if !session.paused && session.run_up().is_none() {
            // Who sings on without a phone does not get a bad result for it.
            for (uncounted, waived) in session.engine.uncounted.iter_mut().zip(watch.waived) {
                *uncounted |= waived;
            }
        }
        if pauses && !session.engine.all_decided() {
            self.key_down(KeyCode::KeyP, None);
        }
    }

    /// Remove the phone in this row of the microphone page. One that is heard stays.
    pub(super) fn forget_phone(&mut self, row: usize) {
        let Some(page) = &mut self.pitch_test else {
            return;
        };
        let phone = page.state.devices.get(row).filter(|device| device.remote);
        let away = phone.filter(|phone| phone_missing(&phone.name));
        if let (Some(phone), Some(phones)) = (away, &self.phone_desk.phones) {
            phones.room().forget(&phone.name);
            phones.keep();
        }
    }

    /// The inputs with which a song begins.
    pub(super) fn song_inputs(&mut self) -> Assignments {
        self.phone_desk.watch = Default::default();
        self.phone_desk.song = self.inputs();
        self.phone_desk.song.clone()
    }
}

impl GameplaySession {
    /// Take over what the phones of the singers have heard.
    pub(super) fn hear_phones(&mut self) {
        // Until the sound comes, the song stands at its beginning.
        if self.audio.position_ms() > self.playback.start_ms {
            self.engine.follow_clock(mic::clock_ms());
        }
        for (player, pitches) in self.mic.read_remote().iter().enumerate() {
            if !pitches.is_empty() {
                self.engine.process_stamped(player, pitches);
            }
        }
    }
}

/// What the card shows.
pub(super) enum Card<'a> {
    Picture {
        dark: &'a [Vec<bool>],
        connected: usize,
    },
    Unreachable,
}

impl PhoneDesk {
    pub(super) fn card(&self) -> Option<Card<'_>> {
        let card = match &self.phones {
            Some(phones) => Card::Picture {
                dark: phones.picture(),
                connected: phones.room().connected(),
            },
            None => Card::Unreachable,
        };
        self.shown.then_some(card)
    }
}

/// The way to the picture on the microphone page.
pub(super) fn draw_button(
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    place: Rect,
    s: f32,
    hits: &mut Vec<HitRegion>,
) {
    use rsing_render::{PANEL_BORDER, SURFACE_SOFT, TEXT};
    let radius = 10.0 * s;
    list.rrect(place.x, place.y, place.w, place.h, radius, SURFACE_SOFT);
    list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, PANEL_BORDER);
    let caption = pad::caption("F10", tr(SING_WITH_PHONE));
    let font = FontSpec::body(16.0 * s);
    starlight::button_content(text, gpu, list, &caption, place, font, TEXT, None);
    hits.push(HitRegion::new(place, Action::Phones).rounded(radius));
}

/// The card at the right edge, over whatever is there. A song goes on beside it.
pub(super) fn draw(
    card: &Card,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    use rsing_render::{PANEL, PANEL_BORDER, TEXT, TEXT_DIM};
    let s = rsing_ui::viewport_scale(w, h);
    let (width, height, pad) = (340.0 * s, 560.0 * s, 24.0 * s);
    let place = Rect::new(w - width - pad, (h - height) / 2.0, width, height);
    let radius = 22.0 * s;
    list.rrect(place.x, place.y, place.w, place.h, radius, PANEL);
    list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, PANEL_BORDER);
    let inner = width - 2.0 * pad;
    let row = |y: f32, h: f32| Rect::new(place.x + pad, place.y + y * s, inner, h * s);
    let (title, body) = (FontSpec::body(22.0 * s), FontSpec::body(16.0 * s));
    let mut line = |list: &mut DrawList, content: &str, rect, font, color| {
        starlight::button_content(text, gpu, list, content, rect, font, color, None);
    };
    line(list, tr(SING_WITH_PHONE), row(12.0, 40.0), title, TEXT);
    let close = pad::caption("F10", tr("Close"));
    line(list, &close, row(516.0, 32.0), body, TEXT_DIM);
    let Card::Picture { dark, connected } = card else {
        starlight::paragraph(
            text,
            gpu,
            list,
            tr(UNREACHABLE),
            row(70.0, 200.0),
            body,
            TEXT,
        );
        return;
    };
    let count = numbered(CONNECTED, *connected);
    line(list, &count, row(486.0, 30.0), body, TEXT_DIM);
    draw_picture(dark, list, row(58.0, 292.0));
    starlight::paragraph(text, gpu, list, tr(SCAN), row(362.0, 120.0), body, TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_waits_once_for_every_lost_phone() {
        use MicState::{Away, Failed, Muted, Off, Works};
        let mut watch = Watch::default();
        assert!(!watch.look(&[Works, Failed, Muted], false), "no phones");
        assert!(watch.look(&[Works, Away], false));
        assert!(!watch.look(&[Works, Away], true));
        // It is back, and leaves again.
        assert!(!watch.look(&[Works, Works], true));
        assert!(!watch.look(&[Works, Works], false));
        assert!(watch.look(&[Works, Off], false));
        // Somebody goes on without it, until the next phone is missing.
        assert!(!watch.look(&[Works, Off], true));
        for _ in 0..3 {
            assert!(!watch.look(&[Works, Away], false));
        }
        assert_eq!(watch.waived[..3], [false, true, false]);
        assert!(watch.look(&[Off, Away], false));
        assert!(!watch.look(&[Works, Works], true));
        assert!(!watch.look(&[Works, Works], false));
        assert!(watch.look(&[Works, Away], false), "a new loss");
    }

    #[test]
    fn the_microphone_goes_with_the_person_and_not_with_the_place() {
        let input = |name: &str| (name.to_string(), 0);
        let saved = Assignments::from([(0, input("USB")), (1, input("Built-in"))]);
        let chosen = [
            ("Ada".to_string(), input("Ada (iPhone)")),
            ("Cleo".to_string(), input("USB")),
        ];
        let inputs = |singers: &[&str]| {
            let singers: Vec<_> = singers.iter().map(|name| name.to_string()).collect();
            let inputs = with_phones(&saved, &singers, &chosen);
            inputs
                .into_iter()
                .map(|(place, input)| (place, input.0))
                .collect::<Vec<_>>()
        };
        let phone = "Ada (iPhone)".to_string();
        assert_eq!(
            inputs(&["Ada", "Bob"]),
            [(0, phone.clone()), (1, "Built-in".into())]
        );
        assert_eq!(inputs(&["Bob", "Ada"]), [(0, "USB".into()), (1, phone)]);
        // Cleo took the microphone of the first place: Bob gets a free one.
        assert_eq!(inputs(&["Bob", "Cleo"]), [(1, "USB".into())]);
    }

    #[test]
    fn the_page_of_the_phones_has_the_colors_of_every_theme() {
        let catalog = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/no-themes"));
        let mut sheets = std::collections::HashSet::new();
        for name in catalog.names() {
            let sheet = style_sheet(&catalog.palette_for(name, "player_select"));
            assert_eq!(sheet.matches("--").count(), 17, "{sheet}");
            assert_eq!(sheet.matches('#').count(), 17, "{sheet}");
            sheets.insert(sheet);
        }
        assert!(sheets.len() > 2);
        assert!(sheets.iter().any(|sheet| sheet.contains("scheme:light")));
        assert!(sheets.iter().any(|sheet| sheet.contains("scheme:dark")));
    }
}
