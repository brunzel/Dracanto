//! Game controllers: which ones are there, and what is pressed on them.
//!
//! [`Pads`] is the logic and has no device: it turns the raw [`Signal`]s of all
//! controllers into presses, repeats and releases. [`Gamepads`] is the edge. A
//! thread of its own sleeps in the system until a controller moves, so neither
//! the search for controllers at the start nor their stream of small movements
//! reaches the thread that draws.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// A controller while the program runs. One that comes back may have its old
/// number or a new one.
pub type PadId = usize;

/// The buttons by their place. Xbox and PlayStation print different signs on
/// them. The left stick and the cross both give directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    /// A on Xbox, the cross sign on PlayStation.
    South,
    /// B, the circle.
    East,
    /// X, the square.
    West,
    /// Y, the triangle.
    North,
    /// LB, L1.
    LeftShoulder,
    /// RB, R1.
    RightShoulder,
    /// LT, L2.
    LeftTrigger,
    /// RT, R2.
    RightTrigger,
    /// Menu, Options.
    Start,
    /// View, Share, Create.
    View,
    /// Pressing the left stick.
    LeftStick,
    /// Pressing the right stick.
    RightStick,
}

impl Button {
    pub const ALL: [Self; 16] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::Start,
        Self::View,
        Self::LeftStick,
        Self::RightStick,
    ];

    /// Held ones act again, faster and faster. Whoever listens decides whether
    /// a repeat means anything.
    fn repeats(self) -> bool {
        use Button::*;
        matches!(
            self,
            Up | Down
                | Left
                | Right
                | West
                | LeftShoulder
                | RightShoulder
                | LeftTrigger
                | RightTrigger
        )
    }
}

/// Which signs are printed on the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadKind {
    Xbox,
    PlayStation,
    /// Any other: only the places of the buttons are known.
    #[default]
    Other,
}

impl PadKind {
    /// By the maker, or by the name if somebody else built it.
    pub fn of(vendor: Option<u16>, name: &str) -> Self {
        const MICROSOFT: u16 = 0x045e;
        const SONY: u16 = 0x054c;
        const NINTENDO: u16 = 0x057e;
        match vendor {
            Some(MICROSOFT) => return Self::Xbox,
            Some(SONY) => return Self::PlayStation,
            Some(NINTENDO) => return Self::Other,
            _ => {}
        }
        let name = name.to_lowercase();
        let named = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if named(&["xbox", "x-box", "xinput", "x360"]) {
            Self::Xbox
        } else if named(&["playstation", "dualshock", "dualsense", "ps3", "ps4", "ps5"]) {
            Self::PlayStation
        } else {
            Self::Other
        }
    }
}

/// What a controller reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    Connected(PadId, PadKind),
    Lost(PadId),
    Down(PadId, Button),
    Up(PadId, Button),
    /// How far a trigger is pulled, from 0 to 1.
    Trigger(PadId, Button, f32),
    /// The left stick, from -1 to 1. Up and right are positive.
    Stick(PadId, [f32; 2]),
}

/// What the players did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Press {
        pad: PadId,
        button: Button,
        /// The button is still held and acts again.
        repeat: bool,
    },
    Release {
        pad: PadId,
        button: Button,
    },
    Lost(PadId),
}

/// The first repeat of a held button, the time to the second one, and the
/// shortest time.
const FIRST_REPEAT: Duration = Duration::from_millis(400);
const SLOW_REPEAT: Duration = Duration::from_millis(170);
const FAST_REPEAT: Duration = Duration::from_millis(45);
/// Each repeat follows its predecessor sooner by this factor.
const SPEED_UP: f64 = 0.85;

/// A trigger counts as pressed above the first value and as released below the
/// second one, so it does not flutter in between.
const TRIGGER_DOWN: f32 = 0.5;
const TRIGGER_UP: f32 = 0.35;
/// The part of the dead zone below which a stick lets go.
const STICK_UP: f32 = 0.7;
/// A stick keeps its axis until the other one is this much farther out.
const STICK_TURN: f32 = 1.25;

/// Bounds of the sensitivity of the sticks, and the usual one.
pub const SENSITIVITY_MIN: u8 = 1;
pub const SENSITIVITY_MAX: u8 = 5;
const SENSITIVITY_USUAL: u8 = 3;

/// So far a stick has to be pushed.
fn dead_zone(sensitivity: u8) -> f32 {
    0.8 - 0.1 * f32::from(sensitivity.clamp(SENSITIVITY_MIN, SENSITIVITY_MAX))
}

/// Several parts of a controller can mean the same button.
#[derive(Clone, Copy)]
enum Source {
    Button = 1,
    Stick = 2,
}

#[derive(Default)]
struct Pad {
    kind: PadKind,
    /// The [`Source`]s that hold a button.
    held: [u8; Button::ALL.len()],
    /// The stick was seen near its center. A worn or strange one that rests at
    /// its edge would move the menu forever.
    centered: bool,
    direction: Option<Button>,
}

struct Repeat {
    pad: PadId,
    button: Button,
    next: Duration,
    interval: Duration,
}

/// All controllers. Times are those of any clock that never goes back.
pub struct Pads {
    pads: BTreeMap<PadId, Pad>,
    repeat: Option<Repeat>,
    sensitivity: u8,
    events: Vec<Event>,
}

impl Default for Pads {
    fn default() -> Self {
        Self {
            pads: BTreeMap::new(),
            repeat: None,
            sensitivity: SENSITIVITY_USUAL,
            events: Vec::new(),
        }
    }
}

impl Pads {
    /// From [`SENSITIVITY_MIN`], a far push, to [`SENSITIVITY_MAX`].
    pub fn set_sensitivity(&mut self, sensitivity: u8) {
        self.sensitivity = sensitivity;
    }

    /// The kind of a controller that is connected.
    pub fn kind(&self, pad: PadId) -> Option<PadKind> {
        self.pads.get(&pad).map(|pad| pad.kind)
    }

    pub fn signal(&mut self, signal: Signal, now: Duration) {
        match signal {
            Signal::Connected(id, kind) => {
                self.release_pad(id);
                let pad = Pad {
                    kind,
                    ..Default::default()
                };
                self.pads.insert(id, pad);
            }
            Signal::Lost(id) => {
                self.release_pad(id);
                if self.pads.remove(&id).is_some() {
                    self.events.push(Event::Lost(id));
                }
            }
            Signal::Down(id, button) => self.set(id, button, Source::Button, true, now),
            Signal::Up(id, button) => self.set(id, button, Source::Button, false, now),
            Signal::Trigger(id, button, value) => {
                if value >= TRIGGER_DOWN {
                    self.set(id, button, Source::Button, true, now);
                } else if value <= TRIGGER_UP {
                    self.set(id, button, Source::Button, false, now);
                }
            }
            Signal::Stick(id, at) => self.stick(id, at, now),
        }
    }

    fn set(&mut self, id: PadId, button: Button, source: Source, down: bool, now: Duration) {
        let Some(pad) = self.pads.get_mut(&id) else {
            return;
        };
        let held = &mut pad.held[button as usize];
        let before = *held;
        if down {
            *held |= source as u8;
        } else {
            *held &= !(source as u8);
        }
        match (before != 0, *held != 0) {
            (false, true) => {
                self.events.push(Event::Press {
                    pad: id,
                    button,
                    repeat: false,
                });
                // Whatever is pressed last is meant.
                self.repeat = button.repeats().then_some(Repeat {
                    pad: id,
                    button,
                    next: now + FIRST_REPEAT,
                    interval: SLOW_REPEAT,
                });
            }
            (true, false) => {
                self.events.push(Event::Release { pad: id, button });
                self.repeat
                    .take_if(|repeat| (repeat.pad, repeat.button) == (id, button));
            }
            _ => {}
        }
    }

    fn stick(&mut self, id: PadId, [x, y]: [f32; 2], now: Duration) {
        let zone = dead_zone(self.sensitivity);
        let Some(pad) = self.pads.get_mut(&id) else {
            return;
        };
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        pad.centered |= x.abs() < zone && y.abs() < zone;
        if !pad.centered {
            return;
        }
        let horizontal = matches!(pad.direction, Some(Button::Left | Button::Right));
        let vertical = matches!(pad.direction, Some(Button::Up | Button::Down));
        // The axis that is in use keeps a small lead.
        let lead = |used: bool| if used { STICK_TURN } else { 1.0 };
        let (value, directions) = if x.abs() * lead(horizontal) >= y.abs() * lead(vertical) {
            (x, [Button::Left, Button::Right])
        } else {
            (y, [Button::Down, Button::Up])
        };
        let direction = directions[usize::from(value > 0.0)];
        // Only the direction that is held lets go late.
        let held = pad.direction == Some(direction);
        let needed = if held { zone * STICK_UP } else { zone };
        let new = (value.abs() >= needed).then_some(direction);
        let old = std::mem::replace(&mut pad.direction, new);
        if new != old {
            if let Some(old) = old {
                self.set(id, old, Source::Stick, false, now);
            }
            if let Some(new) = new {
                self.set(id, new, Source::Stick, true, now);
            }
        }
    }

    /// Let a held button act again when its time has come. A late call, after
    /// a stall, does not make up for what was missed.
    pub fn tick(&mut self, now: Duration) {
        let Some(repeat) = &mut self.repeat else {
            return;
        };
        if now < repeat.next {
            return;
        }
        self.events.push(Event::Press {
            pad: repeat.pad,
            button: repeat.button,
            repeat: true,
        });
        let next = repeat.next + repeat.interval;
        repeat.next = if next > now {
            next
        } else {
            now + repeat.interval
        };
        repeat.interval = repeat.interval.mul_f64(SPEED_UP).max(FAST_REPEAT);
    }

    /// A held button stops acting until it is pressed again.
    pub fn stop_repeating(&mut self) {
        self.repeat = None;
    }

    /// Let go of everything, as when the window loses the focus. A stick that is
    /// still out counts only after it was back at its center.
    pub fn release_all(&mut self) {
        let ids: Vec<_> = self.pads.keys().copied().collect();
        for id in ids {
            self.release_pad(id);
        }
    }

    fn lose_all(&mut self, now: Duration) {
        while let Some((&id, _)) = self.pads.first_key_value() {
            self.signal(Signal::Lost(id), now);
        }
    }

    fn release_pad(&mut self, id: PadId) {
        let Some(pad) = self.pads.get_mut(&id) else {
            return;
        };
        let held = std::mem::take(&mut pad.held);
        // One that nobody touched is still known to be at its center.
        if pad.direction.take().is_some() {
            pad.centered = false;
        }
        self.repeat.take_if(|repeat| repeat.pad == id);
        for button in Button::ALL {
            if held[button as usize] != 0 {
                self.events.push(Event::Release { pad: id, button });
            }
        }
    }

    /// What has happened since the last call, in order.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
}

/// So many signals may wait. The game takes them in every frame; only a stall
/// can fill this.
const WAITING: usize = 512;

/// The controllers of this computer.
pub struct Gamepads {
    signals: Receiver<Signal>,
    /// Signals were lost, maybe the release of a button.
    overflow: Arc<AtomicBool>,
    pads: Pads,
    started: Instant,
}

impl Gamepads {
    /// Begin to listen. The thread lives as long as the program, because nothing
    /// can wake it up but a controller. `None` if the system has no thread left.
    pub fn listen() -> Option<Self> {
        let (sender, signals) = mpsc::sync_channel(WAITING);
        let overflow = Arc::new(AtomicBool::new(false));
        let outlet = Outlet {
            sender,
            overflow: overflow.clone(),
        };
        std::thread::Builder::new()
            .name("rsing-gamepad".into())
            .spawn(move || device::run(&outlet))
            .ok()?;
        Some(Self {
            signals,
            overflow,
            pads: Pads::default(),
            started: Instant::now(),
        })
    }

    pub fn set_sensitivity(&mut self, sensitivity: u8) {
        self.pads.set_sensitivity(sensitivity);
    }

    pub fn kind(&self, pad: PadId) -> Option<PadKind> {
        self.pads.kind(pad)
    }

    pub fn stop_repeating(&mut self) {
        self.pads.stop_repeating();
    }

    /// What has happened since the last call. While nobody is `listening`, as
    /// without the focus, all buttons are let go and only the loss of a
    /// controller is told. Never waits.
    pub fn poll(&mut self, listening: bool) -> Vec<Event> {
        let now = self.started.elapsed();
        // A controller that never rests must not keep the frame waiting.
        for _ in 0..2 * WAITING {
            match self.signals.try_recv() {
                Ok(signal) => {
                    let kept = matches!(signal, Signal::Connected(..) | Signal::Lost(_));
                    if listening || kept {
                        self.pads.signal(signal, now);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // The thread is gone, and its controllers with it.
                    self.pads.lose_all(now);
                    break;
                }
            }
        }
        if !listening || self.overflow.swap(false, Ordering::Relaxed) {
            self.pads.release_all();
        } else {
            self.pads.tick(now);
        }
        self.pads.take_events()
    }
}

struct Outlet {
    sender: SyncSender<Signal>,
    overflow: Arc<AtomicBool>,
}

impl Outlet {
    /// False when nobody will ever listen again.
    fn send(&self, signal: Signal) -> bool {
        // Controllers come and go rarely, and forgetting one would be wrong.
        if matches!(signal, Signal::Connected(..) | Signal::Lost(_)) {
            return self.sender.send(signal).is_ok();
        }
        match self.sender.try_send(signal) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.overflow.store(true, Ordering::Relaxed);
                true
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }
}

/// How long the thread rests when the system answers at once that there is nothing.
/// Linux does so after every report of a controller, and a worn stick reports all
/// the time. A button that is pressed during a rest waits for its end, so it stays
/// short.
#[derive(Default)]
struct Rest(Duration);

impl Rest {
    const LONGEST: Duration = Duration::from_millis(8);

    /// The rest after an answer that took this long to come.
    fn after(&mut self, waited: Duration) -> Option<Duration> {
        const AT_ONCE: Duration = Duration::from_millis(1);
        if waited >= AT_ONCE {
            return None;
        }
        self.0 = (self.0 * 2 + AT_ONCE).min(Self::LONGEST);
        Some(self.0)
    }
}

/// The buttons of a DualShock 4 or DualSense by their number in the report of
/// the device, beginning with 1.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn sony_button(number: u32) -> Option<Button> {
    Some(match number {
        1 => Button::West,
        2 => Button::South,
        3 => Button::East,
        4 => Button::North,
        5 => Button::LeftShoulder,
        6 => Button::RightShoulder,
        7 => Button::LeftTrigger,
        8 => Button::RightTrigger,
        9 => Button::View,
        10 => Button::Start,
        11 => Button::LeftStick,
        12 => Button::RightStick,
        _ => return None,
    })
}

/// DualShock 4 (both models and the USB adapter), DualSense and DualSense Edge.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn numbers_like_sony(vendor: Option<u16>, product: Option<u16>) -> bool {
    vendor == Some(0x054c) && matches!(product, Some(0x05c4 | 0x09cc | 0x0ba0 | 0x0ce6 | 0x0df2))
}

/// The only place that knows the library.
mod device {
    use super::{Button, Outlet, PadKind, Rest, Signal};
    use gilrs::{Axis, EventType, GamepadId, Gilrs, GilrsBuilder};
    use std::time::Instant;

    pub(super) fn run(outlet: &Outlet) {
        // Vibration would cost a second thread that wakes up all the time.
        let gilrs = GilrsBuilder::new().with_force_feedback(false).build();
        let mut gilrs = match gilrs {
            Ok(gilrs) => gilrs,
            Err(error) => {
                eprintln!("[rsing] no game controllers: {error}");
                return;
            }
        };
        // Windows and Linux do not announce those that are there already.
        let present: Vec<_> = gilrs.gamepads().map(|(id, _)| id).collect();
        if !present.into_iter().all(|id| connect(&gilrs, id, outlet)) {
            return;
        }
        let mut rest = Rest::default();
        loop {
            let asked = Instant::now();
            let Some(event) = gilrs.next_event_blocking(None) else {
                // Nothing for us, or the system has given up. The second case
                // comes back at once and must not keep a processor busy.
                if let Some(rest) = rest.after(asked.elapsed()) {
                    std::thread::sleep(rest);
                }
                continue;
            };
            rest = Rest::default();
            if !forward(&gilrs, event.id, event.event, outlet) {
                return;
            }
        }
    }

    fn connect(gilrs: &Gilrs, id: GamepadId, outlet: &Outlet) -> bool {
        let pad = gilrs.gamepad(id);
        let kind = PadKind::of(pad.vendor_id(), pad.os_name());
        eprintln!("[rsing] game controller: {} ({kind:?})", pad.os_name());
        outlet.send(Signal::Connected(id.into(), kind))
    }

    /// Returns false when nobody will ever listen again.
    fn forward(gilrs: &Gilrs, id: GamepadId, event: EventType, outlet: &Outlet) -> bool {
        let pad = usize::from(id);
        let signal = match event {
            EventType::Connected => return connect(gilrs, id, outlet),
            EventType::Disconnected => Some(Signal::Lost(pad)),
            EventType::ButtonPressed(button, code) => {
                place(gilrs, id, button, code).map(|button| Signal::Down(pad, button))
            }
            EventType::ButtonReleased(button, code) => {
                place(gilrs, id, button, code).map(|button| Signal::Up(pad, button))
            }
            // Triggers that are only buttons report 0 and 1.
            EventType::ButtonChanged(button, _, code)
                if unlisted(gilrs, id, button, code).is_some() =>
            {
                None
            }
            EventType::ButtonChanged(gilrs::Button::LeftTrigger2, value, _) => {
                Some(Signal::Trigger(pad, Button::LeftTrigger, value))
            }
            EventType::ButtonChanged(gilrs::Button::RightTrigger2, value, _) => {
                Some(Signal::Trigger(pad, Button::RightTrigger, value))
            }
            EventType::AxisChanged(Axis::LeftStickX, value, _) => {
                let y = gilrs.gamepad(id).value(Axis::LeftStickY);
                Some(Signal::Stick(pad, [value, y]))
            }
            EventType::AxisChanged(Axis::LeftStickY, value, _) => {
                let x = gilrs.gamepad(id).value(Axis::LeftStickX);
                Some(Signal::Stick(pad, [x, value]))
            }
            _ => None,
        };
        signal.is_none_or(|signal| outlet.send(signal))
    }

    /// Where the button is. `None` for those that mean nothing here, and for the
    /// triggers, which tell how far they are pulled.
    fn place(
        gilrs: &Gilrs,
        id: GamepadId,
        button: gilrs::Button,
        code: gilrs::ev::Code,
    ) -> Option<Button> {
        use gilrs::Button as Given;
        if let Some(own) = unlisted(gilrs, id, button, code) {
            return own;
        }
        Some(match button {
            Given::DPadUp => Button::Up,
            Given::DPadDown => Button::Down,
            Given::DPadLeft => Button::Left,
            Given::DPadRight => Button::Right,
            Given::South => Button::South,
            Given::East => Button::East,
            Given::West => Button::West,
            Given::North => Button::North,
            Given::LeftTrigger => Button::LeftShoulder,
            Given::RightTrigger => Button::RightShoulder,
            Given::Start => Button::Start,
            Given::Select => Button::View,
            Given::LeftThumb => Button::LeftStick,
            Given::RightThumb => Button::RightStick,
            _ => return None,
        })
    }

    /// The list of SDL knows a controller only together with its version, which
    /// can be another one with new firmware or over Bluetooth. macOS numbers the
    /// buttons of Sony's controllers as the device does. That is not the usual
    /// order, so the numbers are read here if the list has no name for them.
    /// `None` leaves the button to the list.
    #[cfg(target_os = "macos")]
    fn unlisted(
        gilrs: &Gilrs,
        id: GamepadId,
        button: gilrs::Button,
        code: gilrs::ev::Code,
    ) -> Option<Option<Button>> {
        const BUTTON_PAGE: u32 = 9;
        let pad = gilrs.gamepad(id);
        let code = code.into_u32();
        if code >> 16 != BUTTON_PAGE || !super::numbers_like_sony(pad.vendor_id(), pad.product_id())
        {
            return None;
        }
        let listed = pad.mapping_source() == gilrs::MappingSource::SdlMappings;
        if listed && button != gilrs::Button::Unknown {
            return None;
        }
        let place = super::sony_button(code & 0xffff);
        // A listed trigger tells how far it is pulled; this is its second report.
        let second = matches!(place, Some(Button::LeftTrigger | Button::RightTrigger));
        Some(place.filter(|_| !(listed && second)))
    }

    #[cfg(not(target_os = "macos"))]
    fn unlisted(
        _: &Gilrs,
        _: GamepadId,
        _: gilrs::Button,
        _: gilrs::ev::Code,
    ) -> Option<Option<Button>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn connected() -> Pads {
        let mut pads = Pads::default();
        pads.signal(Signal::Connected(0, PadKind::Xbox), ms(0));
        pads
    }

    fn press(button: Button) -> Event {
        Event::Press {
            pad: 0,
            button,
            repeat: false,
        }
    }

    fn release(button: Button) -> Event {
        Event::Release { pad: 0, button }
    }

    #[test]
    fn a_button_is_pressed_once_and_released_once() {
        let mut pads = connected();
        pads.signal(Signal::Down(0, Button::South), ms(0));
        pads.signal(Signal::Down(0, Button::South), ms(5));
        pads.signal(Signal::Up(0, Button::South), ms(50));
        pads.signal(Signal::Up(0, Button::South), ms(55));
        assert_eq!(
            pads.take_events(),
            [press(Button::South), release(Button::South)]
        );
        // Nobody knows this controller.
        pads.signal(Signal::Down(7, Button::South), ms(60));
        assert!(pads.take_events().is_empty());
    }

    #[test]
    fn a_held_direction_repeats_faster_and_faster() {
        let mut pads = connected();
        pads.signal(Signal::Down(0, Button::Down), ms(0));
        let mut times = Vec::new();
        for now in 0..5000 {
            pads.tick(ms(now));
            for event in pads.take_events() {
                if matches!(event, Event::Press { repeat: true, .. }) {
                    times.push(now);
                }
            }
        }
        assert_eq!(times[0], 400);
        let gaps: Vec<_> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps[0] >= 165, "{gaps:?}");
        assert!(gaps.windows(2).all(|pair| pair[1] <= pair[0] + 1));
        assert!((44..=46).contains(gaps.last().unwrap()), "{gaps:?}");

        pads.signal(Signal::Up(0, Button::Down), ms(5000));
        pads.take_events();
        pads.tick(ms(9000));
        assert!(pads.take_events().is_empty());
    }

    #[test]
    fn a_stall_and_other_buttons_do_not_pile_up_repeats() {
        let mut pads = connected();
        pads.signal(Signal::Down(0, Button::Right), ms(0));
        pads.take_events();
        pads.tick(ms(3000));
        assert_eq!(pads.take_events().len(), 1);
        pads.tick(ms(3001));
        assert!(pads.take_events().is_empty());
        // Choosing happens once, however long the button is held, and ends the
        // repeats of the direction below the other thumb.
        pads.signal(Signal::Down(0, Button::South), ms(3010));
        assert_eq!(pads.take_events(), [press(Button::South)]);
        pads.tick(ms(9000));
        assert!(pads.take_events().is_empty());
    }

    #[test]
    fn a_stick_has_a_dead_zone_and_lets_go_late() {
        let mut pads = connected();
        let zone = dead_zone(SENSITIVITY_USUAL);
        let mut at = |x, y| {
            pads.signal(Signal::Stick(0, [x, y]), ms(0));
            pads.take_events()
        };
        assert!(at(zone - 0.05, 0.0).is_empty());
        assert_eq!(at(zone + 0.01, 0.0), [press(Button::Right)]);
        assert!(at(zone - 0.05, 0.0).is_empty(), "flutters");
        // Nearly diagonal: the axis stays.
        assert!(at(0.6, 0.65).is_empty(), "turns too soon");
        assert_eq!(at(0.3, 0.9), [release(Button::Right), press(Button::Up)]);
        assert_eq!(at(0.0, -0.9), [release(Button::Up), press(Button::Down)]);
        assert_eq!(at(0.0, 0.0), [release(Button::Down)]);
        assert_eq!(at(-1.0, 0.0), [press(Button::Left)]);
        assert!(at(f32::NAN, 0.0).is_empty());
    }

    #[test]
    fn sensitivity_moves_the_dead_zone() {
        for (sensitivity, moves) in [(1, false), (3, true), (5, true)] {
            let mut pads = connected();
            pads.set_sensitivity(sensitivity);
            pads.signal(Signal::Stick(0, [0.0, 0.0]), ms(0));
            pads.signal(Signal::Stick(0, [0.0, 0.55]), ms(0));
            assert_eq!(!pads.take_events().is_empty(), moves, "{sensitivity}");
        }
        let zones: Vec<_> = (SENSITIVITY_MIN..=SENSITIVITY_MAX).map(dead_zone).collect();
        assert!(zones.windows(2).all(|pair| pair[1] < pair[0]));
        assert!(zones.iter().all(|zone| (0.25..0.75).contains(zone)));
    }

    #[test]
    fn a_stick_that_rests_at_its_edge_does_nothing() {
        let mut pads = connected();
        pads.signal(Signal::Stick(0, [-1.0, -1.0]), ms(0));
        pads.signal(Signal::Stick(0, [-0.98, -1.0]), ms(10));
        assert!(pads.take_events().is_empty());
        pads.signal(Signal::Stick(0, [0.0, 0.1]), ms(20));
        pads.signal(Signal::Stick(0, [-1.0, 0.1]), ms(30));
        assert_eq!(pads.take_events(), [press(Button::Left)]);
    }

    #[test]
    fn stick_and_cross_together_are_one_press() {
        let mut pads = connected();
        pads.signal(Signal::Stick(0, [0.0, 0.0]), ms(0));
        pads.signal(Signal::Down(0, Button::Up), ms(0));
        pads.signal(Signal::Stick(0, [0.0, 1.0]), ms(10));
        pads.signal(Signal::Up(0, Button::Up), ms(20));
        assert_eq!(pads.take_events(), [press(Button::Up)]);
        pads.signal(Signal::Stick(0, [0.0, 0.0]), ms(30));
        assert_eq!(pads.take_events(), [release(Button::Up)]);
    }

    #[test]
    fn triggers_are_buttons_that_do_not_flutter() {
        let mut pads = connected();
        for value in [0.1, 0.45, 0.52, 0.48, 0.51, 0.4, 0.3, 0.0] {
            pads.signal(Signal::Trigger(0, Button::LeftTrigger, value), ms(0));
        }
        let button = Button::LeftTrigger;
        assert_eq!(pads.take_events(), [press(button), release(button)]);
    }

    #[test]
    fn a_lost_controller_lets_go_and_comes_back_fresh() {
        let mut pads = connected();
        pads.signal(Signal::Connected(1, PadKind::PlayStation), ms(0));
        pads.signal(Signal::Down(0, Button::Left), ms(0));
        pads.take_events();
        pads.signal(Signal::Lost(0), ms(10));
        assert_eq!(pads.take_events(), [release(Button::Left), Event::Lost(0)]);
        assert_eq!(pads.kind(0), None);
        assert_eq!(pads.kind(1), Some(PadKind::PlayStation));
        pads.signal(Signal::Lost(0), ms(20));
        pads.tick(ms(5000));
        assert!(pads.take_events().is_empty());
        pads.signal(Signal::Connected(0, PadKind::Other), ms(5000));
        pads.signal(Signal::Down(0, Button::Left), ms(5000));
        assert_eq!(pads.take_events(), [press(Button::Left)]);
    }

    #[test]
    fn without_the_focus_everything_is_let_go() {
        let mut pads = connected();
        pads.signal(Signal::Stick(0, [0.0, 0.0]), ms(0));
        pads.signal(Signal::Stick(0, [1.0, 0.0]), ms(0));
        pads.signal(Signal::Down(0, Button::South), ms(0));
        pads.take_events();
        pads.release_all();
        assert_eq!(
            pads.take_events(),
            [release(Button::Right), release(Button::South)]
        );
        // The stick is still out, and only means something after its center.
        pads.signal(Signal::Stick(0, [0.9, 0.0]), ms(10));
        pads.tick(ms(5000));
        assert!(pads.take_events().is_empty());
    }

    #[test]
    fn signals_reach_the_game_and_an_overflow_lets_go() {
        let (sender, signals) = mpsc::sync_channel(4);
        let overflow = Arc::new(AtomicBool::new(false));
        let outlet = Outlet {
            sender,
            overflow: overflow.clone(),
        };
        let mut gamepads = Gamepads {
            signals,
            overflow,
            pads: Pads::default(),
            started: Instant::now(),
        };
        assert!(outlet.send(Signal::Connected(0, PadKind::Xbox)));
        assert!(outlet.send(Signal::Down(0, Button::South)));
        assert_eq!(gamepads.poll(true), [press(Button::South)]);
        // Nobody asks for a while, and the release gets lost.
        for _ in 0..5 {
            assert!(outlet.send(Signal::Stick(0, [0.0, 0.1])));
        }
        assert!(outlet.send(Signal::Up(0, Button::South)));
        assert_eq!(gamepads.poll(true), [release(Button::South)]);
        // Without the focus presses are dropped, but a loss is told.
        assert!(outlet.send(Signal::Down(0, Button::East)));
        assert!(gamepads.poll(false).is_empty());
        drop(outlet);
        assert_eq!(gamepads.poll(false), [Event::Lost(0)]);
    }

    #[test]
    fn a_stick_that_reports_all_the_time_never_delays_a_button_for_long() {
        let mut rest = Rest::default();
        assert_eq!(rest.after(ms(4)), None, "it has slept in the system");
        let rests: Vec<_> = (0..100).filter_map(|_| rest.after(ms(0))).collect();
        assert_eq!(
            rests.len(),
            100,
            "a system that has given up costs no processor"
        );
        assert!(rests.iter().all(|rest| (ms(1)..=ms(8)).contains(rest)));
        assert_eq!(*rests.last().unwrap(), Rest::LONGEST);
    }

    #[test]
    fn makers_and_names_tell_the_signs_on_the_buttons() {
        for (vendor, name, kind) in [
            (Some(0x054c), "Wireless Controller", PadKind::PlayStation),
            (Some(0x054c), "DualSense", PadKind::PlayStation),
            (Some(0x045e), "Controller", PadKind::Xbox),
            (Some(0x057e), "Pro Controller", PadKind::Other),
            (Some(0x2dc8), "8BitDo Xbox Edition", PadKind::Xbox),
            (None, "PS4 Controller", PadKind::PlayStation),
            (None, "Generic USB Joystick", PadKind::Other),
        ] {
            assert_eq!(PadKind::of(vendor, name), kind, "{name}");
        }
    }

    #[test]
    fn the_numbers_of_sony_give_every_button_but_the_cross_once() {
        let mut seen: Vec<_> = (0..40).filter_map(sony_button).collect();
        seen.sort();
        assert_eq!(seen, Button::ALL[4..]);
        assert!(numbers_like_sony(Some(0x054c), Some(0x0ce6)));
        // The controller of the PlayStation 3 has another order.
        assert!(!numbers_like_sony(Some(0x054c), Some(0x0268)));
    }

    #[test]
    fn buttons_are_their_own_index() {
        for (index, button) in Button::ALL.into_iter().enumerate() {
            assert_eq!(button as usize, index);
        }
    }
}
