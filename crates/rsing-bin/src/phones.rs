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
use rsing_ui::open_mic::{draw_picture, SCAN, SING_WITH_PHONE, UNREACHABLE};
use rsing_ui::party_screen::{Invitation, PhoneGuests, Target as PhoneTarget};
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
    page: usize,
    /// Only contest setups hold a modal invitation with an unchanged roster.
    inviting: Option<Vec<String>>,
    back: bool,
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
    let of = |singer: &String| {
        chosen
            .iter()
            .find(|(person, _)| !singer.is_empty() && person == singer)
    };
    let own: Assignments = singers
        .iter()
        .enumerate()
        .filter_map(|(place, singer)| Some((place as i64, of(singer)?.1.clone())))
        .collect();
    let mut inputs = saved.clone();
    // Nobody else has to share it while there is another one.
    inputs.retain(|_, input| input.0.is_empty() || !own.values().any(|taken| taken == input));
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
        self.phone_desk.page = 0;
        self.phone_desk.back = false;
        self.phone_desk.inviting = None;
        if self.phone_desk.shown {
            if self.game.state == AppState::ChallengeSetup || self.party_setup_open() {
                let players = self.setup_players();
                players.adjusting = false;
                self.phone_desk.inviting = Some(players.names[..players.num_players].to_vec());
            }
            self.connect_phones();
        }
    }

    pub(super) fn turn_phones(&mut self, delta: i32) {
        if self.phone_desk.shown {
            self.phone_desk.page = self.phone_desk.guests().turn(delta);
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
        if key == KEY && self.helping_phones() {
            return self.pages_key(KeyCode::F1, None);
        }
        if key == KeyCode::F1 && self.phone_desk.shown && self.help.is_none() {
            return self.pages_key(key, None);
        }
        let closes = self.phone_desk.shown && key == KeyCode::Escape;
        if key == KEY || closes {
            self.toggle_phones();
            return true;
        }
        if !self.phone_desk.shown {
            return false;
        }
        if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
            self.turn_phones(if key == KeyCode::PageUp { -1 } else { 1 });
            return true;
        }
        let Some(invite) = self.phone_desk.invitation() else {
            return false;
        };
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if invite.back || !invite.can_add() {
                    self.toggle_phones();
                } else {
                    self.take_phones();
                }
            }
            KeyCode::Tab if invite.can_add() => self.phone_desk.back ^= true,
            KeyCode::ArrowLeft | KeyCode::ArrowUp if invite.can_add() => {
                self.phone_desk.back = true
            }
            KeyCode::ArrowRight | KeyCode::ArrowDown => self.phone_desk.back = false,
            _ => {}
        }
        true
    }

    /// Who sings now or next, by place.
    pub(super) fn singers(&self) -> Vec<String> {
        let page = self.intermission.mic_origin.unwrap_or(self.game.state);
        if let Some(game) = self
            .contest
            .game
            .as_ref()
            .filter(|_| matches!(page, AppState::ChallengeRound | AppState::Party))
        {
            // The microphone page and the round cards keep their seat numbers
            // even while another team is still choosing a singer.
            let core = game.core();
            let seats = core.current().into_iter().flat_map(|round| &round.seats);
            return seats
                .take(mic::MAX_PLAYERS)
                .map(|seat| {
                    let person = seat.singer.and_then(|i| core.people.get(i));
                    person
                        .filter(|person| person.here())
                        .map_or_else(String::new, |person| person.name().to_owned())
                })
                .collect();
        }
        if self.game.state == AppState::PlayerSelect {
            let players = &self.player_select;
            return named(&players.names[..players.num_players]);
        }
        if self.game.state == AppState::PitchTest {
            // The draw has not assigned anyone to a seat yet. Do not bind
            // microphones to the singers of an earlier song during setup.
            if matches!(page, AppState::ChallengeSetup | AppState::Party) {
                return named(&vec![String::new(); mic::MAX_PLAYERS]);
            }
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
        let page = self.intermission.mic_origin.unwrap_or(self.game.state);
        let mut people = if self.open_mic.page.running {
            let everybody = self.phone_desk.room().map(Room::everybody);
            let names = everybody.into_iter().flatten().map(|singer| singer.name);
            names.collect()
        } else if page == AppState::ChallengeSetup
            || (page == AppState::Party && self.contest.page == rsing_ui::party_screen::Page::Setup)
        {
            let players = if page == AppState::ChallengeSetup {
                &self.challenge_setup.players
            } else {
                &self.contest.setup.players
            };
            players.names[..players.num_players]
                .iter()
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .collect()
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
        self.inputs_for(&self.singers())
    }

    pub(super) fn inputs_for(&self, singers: &[String]) -> Assignments {
        let chosen = self.phone_desk.room().map(|room| {
            if self.open_mic.page.running {
                room.microphones()
            } else {
                room.phone_inputs()
            }
        });
        let chosen = chosen.unwrap_or_default();
        with_phones(&self.settings.channel_map, singers, &chosen)
    }

    /// Somebody chose a microphone on the microphone page. What concerns a phone is for
    /// this evening, the rest is saved for the place.
    pub(super) fn keep_input(&mut self, place: i64, input: Microphone) {
        let singers = self.singers();
        let singer = singers.get(place as usize).filter(|name| !name.is_empty());
        let room = self.phone_desk.room();
        let given = singer.zip(room).is_some_and(|(s, room)| {
            if self.open_mic.page.running {
                room.give(s, &input)
            } else {
                room.give_phone_or_use_seat(s, &input)
            }
        });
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
            for (accepted, waived) in self.intermission.waived.iter_mut().zip(watch.waived) {
                *accepted |= waived;
            }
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
    /// Keep a single batch of local and phone input across a quick resume.
    pub(super) fn hear_inputs(&mut self, blocks: &[Vec<mic::Block>]) {
        let now = mic::clock_ms();
        let remote = self.mic.read_remote();
        self.engine.pending_input(now, blocks, &remote);
        // Until the sound comes, the song stands at its beginning.
        if self.audio.position_ms() > self.playback.start_ms {
            self.engine.follow_clock(now);
        }
        for (player, pitches) in remote.iter().enumerate() {
            if !pitches.is_empty() {
                self.engine.process_stamped(player, pitches);
            }
        }
        self.engine.process_sound(blocks);
    }
}

/// What the card shows.
pub(super) enum Card<'a> {
    Picture {
        dark: &'a [Vec<bool>],
        guests: PhoneGuests,
    },
    Unreachable(PhoneGuests),
}

impl PhoneDesk {
    /// A remembered phone or a local name without a phone isn't a connection.
    pub(super) fn connected_names(&self) -> Vec<String> {
        self.room()
            .map(|room| {
                room.everybody()
                    .into_iter()
                    .filter(|s| s.phone && s.here)
                    .map(|s| s.name)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn guests(&self) -> PhoneGuests {
        PhoneGuests {
            names: self.connected_names(),
            page: self.page,
        }
    }

    /// Temporarily hide the picture while help is open. Keep the current
    /// guests, page and selection, including an invitation in progress.
    pub(super) fn show_card(&mut self, shown: bool) {
        self.shown = shown;
    }

    pub(super) fn invitation(&self) -> Option<Invitation<'_>> {
        if !self.shown {
            return None;
        }
        Some(Invitation {
            roster: self.inviting.as_ref()?,
            guests: self.guests(),
            picture: self.phones().map(Phones::picture),
            back: self.back,
        })
    }

    pub(super) fn card(&self) -> Option<Card<'_>> {
        if !self.shown {
            return None;
        }
        let card = match &self.phones {
            Some(phones) => Card::Picture {
                dark: phones.picture(),
                guests: self.guests(),
            },
            None => Card::Unreachable(self.guests()),
        };
        Some(card)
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

/// A setup invitation masks the setup controls while people sign in.
pub(super) fn draw_invitation(
    invite: Invitation<'_>,
    renderer: &mut Renderer,
    text: &mut TextRenderer,
    target: &Target,
    hits: &mut Vec<HitRegion>,
) {
    let (w, h) = (target.width as f32, target.height as f32);
    let scale = rsing_ui::viewport_scale(w, h);
    let mut list = DrawList::new();
    list.rrect(0.0, 0.0, w, h, 0.0, rsing_render::SCRIM.with_alpha(0.78));
    hits.clear();
    invite.draw(&mut rsing_ui::stats::Canvas {
        gpu: renderer.gpu(),
        text,
        list: &mut list,
        hits,
        scale,
        left: (w - 1280.0 * scale) / 2.0,
    });
    renderer.render(&mut text.atlas, target, None, &list);
}

/// The card at the right edge, over whatever is there. A song goes on beside it.
pub(super) fn draw(
    card: &Card,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    use rsing_render::{PANEL, PANEL_BORDER, TEXT};
    let s = rsing_ui::viewport_scale(w, h);
    let (width, height, pad) = (376.0 * s, 690.0 * s, 18.0 * s);
    let place = Rect::new(w - width - pad, (h - height) / 2.0, width, height);
    let radius = 22.0 * s;
    list.rrect(place.x, place.y, place.w, place.h, radius, PANEL);
    list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, PANEL_BORDER);
    // A click on the picture must not activate a control underneath.
    hits.push(HitRegion::new(place, Action::Party(PhoneTarget::PhonePage(0))).rounded(radius));
    let inner = width - 2.0 * pad;
    let row = |y: f32, h: f32| Rect::new(place.x + pad, place.y + y * s, inner, h * s);
    let (title, body) = (FontSpec::body(22.0 * s), FontSpec::body(16.0 * s));
    starlight::button_content(
        text,
        gpu,
        list,
        tr(SING_WITH_PHONE),
        row(10.0, 36.0),
        title,
        TEXT,
        None,
    );
    let close = if pad::active() {
        pad::caption("Esc", tr("Close"))
    } else {
        pad::caption("F10", tr("Close"))
    };
    let mut canvas = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale: s,
        left: place.x + pad,
    };
    canvas.button(
        &close,
        [0.0, place.y / s + 635.0, inner / s, 40.0],
        Action::Phones,
        false,
    );
    // A previous address may still have live guests while a new one fails to open.
    let guests = match card {
        Card::Picture { guests, .. } | Card::Unreachable(guests) => guests,
    };
    guests.draw(&mut canvas, 0.0, place.y / s + 451.0, inner / s, None);
    let Card::Picture { dark, .. } = card else {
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
    draw_picture(dark, list, row(48.0, 269.0));
    starlight::paragraph(text, gpu, list, tr(SCAN), row(319.0, 78.0), body, TEXT);
    starlight::paragraph(
        text,
        gpu,
        list,
        tr("Enter your name on the phone and tap Sign in."),
        row(399.0, 45.0),
        body,
        TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_card_pages_the_live_guests_and_switches_to_the_setup_invitation() {
        use crate::open_mic::tests::{evening, join};
        let (mut app, _evening) = evening(&[]);
        app.game.state = AppState::MainMenu;
        assert!(app.phones_key(KEY));
        let away = join(&app, "Ada");
        for name in ["Britt", "Cleo", "Dee", "Ellis"] {
            join(&app, name);
        }
        assert!(app.phones_key(KeyCode::PageDown));
        let Some(Card::Picture { guests, .. }) = app.phone_desk.card() else {
            panic!()
        };
        assert_eq!(guests.names.len(), 5);
        assert_eq!(guests.page, 1);
        assert!(app.phone_desk.invitation().is_none());
        let attached = app.phone_desk.phones.take().unwrap();
        app.phone_desk.before.push(attached);
        let Some(Card::Unreachable(guests)) = app.phone_desk.card() else {
            panic!()
        };
        assert_eq!(guests.names.len(), 5);
        app.open_contest_setup(rsing_library::ContestKind::Teams);
        assert!(app.phone_desk.card().is_none());
        assert!(app.phones_key(KEY));
        assert!(app.phone_desk.invitation().is_some());
        app.phone_desk.room().unwrap().leave(away.0, away.1);
        assert!(app.phones_key(KeyCode::Enter));
        assert_eq!(
            app.setup_players().result(),
            ["Britt", "Cleo", "Dee", "Ellis"]
        );
    }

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
            inputs(&["", "Ada"]),
            [(0, "USB".into()), (1, phone.clone())]
        );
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
