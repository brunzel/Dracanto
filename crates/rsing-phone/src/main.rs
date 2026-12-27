//! Prototype: phones as microphones, through their browsers and without an app.
//!
//! It answers one question on real phones: how late and how reliably does a voice
//! arrive? The game itself does not use it yet.

mod certificate;
mod http;
mod room;
mod server;

use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rsing_audio::{AudioPlayer, DecodedAudio};
use rsing_scoring::delay_tones::{self, Outcome};

use server::Shared;

const HELP: &str = "\
Phones as microphones, a prototype. Open the page for this computer and scan its
picture with a phone in the same Wi-Fi.

  --address IP     address of this computer in the local network
  --port N         port for the phones (8443); the page of this computer has the next one
  --volume N       volume of the measuring tones in percent (60)
  --data FOLDER    folder for the certificate";

struct Options {
    address: Option<IpAddr>,
    port: u16,
    volume: u8,
}

fn options(mut arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        address: None,
        port: 8443,
        volume: 60,
    };
    while let Some(name) = arguments.next() {
        if name == "--help" {
            return Err(HELP.into());
        }
        let value = arguments.next().unwrap_or_default();
        let wrong = || format!("{name} {value}: not understood\n\n{HELP}");
        match name.as_str() {
            "--address" => options.address = Some(value.parse().map_err(|_| wrong())?),
            "--port" => options.port = value.parse().map_err(|_| wrong())?,
            "--volume" => options.volume = value.parse().map_err(|_| wrong())?,
            "--data" if !value.is_empty() => rsing_platform::config::set_data_dir(value.into()),
            _ => return Err(wrong()),
        }
    }
    if options.port == 0 || options.port == u16::MAX || options.volume > 100 {
        return Err(HELP.into());
    }
    Ok(options)
}

/// The address from which this computer reaches others. Choosing a target for UDP
/// sends nothing; the address belongs to a range for examples.
fn local_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_loopback() && !address.is_unspecified()).then_some(address)
}

/// Nobody can guess it, and it is short enough for a picture that scans well.
fn random_key() -> Result<String, String> {
    let mut bytes = [0; 8];
    let provider = certificate::provider();
    let filled = provider.secure_random.fill(&mut bytes);
    filled.map_err(|_| "no random numbers".to_string())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn run() -> Result<(), String> {
    let options = options(std::env::args().skip(1))?;
    let address = options
        .address
        .or_else(local_address)
        .ok_or("this computer is in no network; --address sets the address")?;
    let folder = rsing_platform::config::user_config_dir().join("phones");
    let tls = certificate::server_config(&folder, address)?;
    let bind = |address: IpAddr, port: u16| {
        TcpListener::bind((address, port)).map_err(|e| format!("port {port}: {e}"))
    };
    let phones = bind(address, options.port)?;
    let local = bind(Ipv4Addr::LOCALHOST.into(), options.port + 1)?;
    let key = random_key()?;
    let host = std::net::SocketAddr::new(address, options.port);
    let shared = Arc::new(Shared {
        room: room::Room::default(),
        address: format!("https://{host}/#{key}"),
        key,
        calibrate: AtomicBool::new(false),
        connections: AtomicUsize::new(0),
    });
    println!("Phones:        {}", shared.address);
    println!("This computer: http://localhost:{}/", options.port + 1);

    let served = Arc::clone(&shared);
    std::thread::spawn(move || server::serve(phones, Some(tls), served));
    let served = Arc::clone(&shared);
    std::thread::spawn(move || server::serve(local, None, served));
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if shared.calibrate.swap(false, Ordering::Relaxed) {
            calibrate(&shared.room, f32::from(options.volume) / 100.0);
            // Whoever pressed the button twice does not want to hear it twice.
            shared.calibrate.store(false, Ordering::Relaxed);
        }
    }
}

/// Play the tones and judge what the phones have heard.
fn calibrate(room: &room::Room, volume: f32) {
    let mut player = AudioPlayer::new(None);
    player.load_decoded(Arc::new(DecodedAudio {
        samples: delay_tones::track(48_000),
        channels: 2,
        sample_rate: 48_000,
    }));
    player.set_volume(volume);
    player.start();
    // The song clock advances in steps of a device buffer. The scoring reads it at any
    // moment, so the middle of many looks is what a delay has to refer to.
    let mut starts = Vec::new();
    let deadline = room.now_ms() + delay_tones::duration_ms() + 3000.0;
    while !player.reached_eof() && room.now_ms() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        let position = player.position_ms();
        if position > 0.0 && !player.reached_eof() {
            starts.push(room.now_ms() - position);
            if starts.len() % 50 == 0 {
                room.set_calibration(Some(delay_tones::median(starts.iter().copied())));
            }
        }
    }
    room.set_calibration(None);
    player.stop(None);
    if starts.is_empty() {
        println!("The loudspeakers of this computer do not play.");
        return;
    }
    let began_ms = delay_tones::median(starts);
    for (name, device, outcome) in room.evaluate(began_ms) {
        let result = match outcome {
            Some(Outcome::Measured {
                delay_ms,
                spread_ms,
                arrival_ms,
                slowest_ms,
                tones,
            }) => format!(
                "delay {delay_ms:.0} ms (± {spread_ms:.0}), arrival {arrival_ms:.0} ms, \
                 slowest {slowest_ms:.0} ms, {tones} tones"
            ),
            Some(Outcome::TooQuiet { tones }) => format!("heard only {tones} tones"),
            Some(Outcome::Unsteady { spread_ms }) => format!("unsteady (± {spread_ms:.0} ms)"),
            None => "paused, nothing recorded".into(),
        };
        println!("{name}: {result}\n  {device}");
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_options() {
        let read = |text: &str| options(text.split_whitespace().map(String::from));
        let chosen = read("--address 10.0.0.7 --port 9000 --volume 0")
            .ok()
            .unwrap();
        assert_eq!(chosen.address, Some("10.0.0.7".parse().unwrap()));
        assert_eq!((chosen.port, chosen.volume), (9000, 0));
        for wrong in [
            "--port",
            "--port 0",
            "--volume 101",
            "--colour red",
            "--help",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn keys_differ() {
        let key = random_key().unwrap();
        assert_eq!(key.len(), 16);
        assert_ne!(key, random_key().unwrap());
    }
}
