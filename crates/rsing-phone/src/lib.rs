//! Phones as microphones, through their browsers and without an app.
//!
//! A phone opens a page of this computer, finds the pitch of its singer and sends it with
//! the time of the recording. [`Phones`] is that page for the game. Every phone becomes a
//! [`RemoteInput`](rsing_platform::mic::RemoteInput), which the game uses like any other
//! microphone. The program `rsing-phone` measures single phones without the game.

mod certificate;
mod covers;
mod http;
pub mod room;
pub mod server;
pub mod songs;
pub mod sounds;
pub mod stage;
pub mod wishes;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex, PoisonError};

use room::{Register, Room};
use server::Shared;

/// The usual port of the phones. Another program may have it already.
pub const PORT: u16 = 8443;
const MORE_PORTS: u16 = 10;

/// The address from which this computer reaches others. Choosing a target for UDP
/// sends nothing; the address belongs to a range for examples.
pub fn local_address() -> Option<IpAddr> {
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

/// Key and port of the picture. They stay, so that a printed picture works in every
/// session. Who deletes the file locks everybody out who has the old picture.
struct Door {
    key: String,
    port: u16,
}

impl Door {
    const FILE: &str = "door";

    fn read(folder: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(folder.join(Self::FILE)).ok()?;
        let (key, port) = text.trim().split_once(' ')?;
        let whole = key.len() == 16 && key.bytes().all(|byte| byte.is_ascii_hexdigit());
        let port = port.parse().ok()?;
        let key = key.to_string();
        whole.then_some(Door { key, port })
    }

    fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::write(
            folder.join(Self::FILE),
            format!("{} {}\n", self.key, self.port),
        )
    }
}

/// The phones that were microphones before.
const REGISTER: &str = "registered.json";

fn read_register(folder: &Path) -> Register {
    let text = std::fs::read_to_string(folder.join(REGISTER)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Whether phones are registered in `folder`. They look for their page, so somebody has to
/// open it for them.
pub fn expects_phones(folder: &Path) -> bool {
    !read_register(folder).is_empty()
}

/// The page for the phones at one address of this computer. It is there until the program
/// ends.
pub struct Phones {
    folder: PathBuf,
    /// What the file of the registered phones says.
    kept: Arc<Mutex<Register>>,
    shared: Arc<Shared>,
    host: SocketAddr,
    picture: Vec<Vec<bool>>,
}

impl Phones {
    /// Open the page at `address` on the port of the last time, or on the first free one
    /// from `port` on. `folder` keeps the certificate, the key and the port.
    pub fn open(folder: &Path, address: IpAddr, port: u16) -> Result<Self, String> {
        let register = read_register(folder);
        let room = Room::default();
        room.restore(register.clone());
        let kept = Arc::new(Mutex::new(register));
        Self::open_room(folder, address, port, Arc::new(room), kept)
    }

    /// The same room at another address, because the computer is in another network now.
    /// Guests, wishes and songs stay, and the page at the old address does, too.
    pub fn open_also(&self, address: IpAddr, port: u16) -> Result<Self, String> {
        let (room, kept) = (Arc::clone(&self.shared.room), Arc::clone(&self.kept));
        Self::open_room(&self.folder, address, port, room, kept)
    }

    fn open_room(
        folder: &Path,
        address: IpAddr,
        port: u16,
        room: Arc<Room>,
        kept: Arc<Mutex<Register>>,
    ) -> Result<Self, String> {
        let tls = certificate::server_config(folder, address)?;
        let known = Door::read(folder);
        let usual = port..=port.saturating_add(MORE_PORTS);
        let ports = known.iter().map(|door| door.port).chain(usual);
        let mut bound = ports.map(|port| TcpListener::bind((address, port)));
        let listener = bound.find_map(Result::ok);
        let listener = listener.ok_or_else(|| format!("no free port from {port} on"))?;
        let host = listener.local_addr().map_err(|e| e.to_string())?;
        let door = Door {
            key: known.map_or_else(random_key, |door| Ok(door.key))?,
            port: host.port(),
        };
        if let Err(error) = door.save(folder) {
            eprintln!("[phones] the picture works only until the end: {error}");
        }
        let key = door.key;
        let link = format!("https://{host}/#{key}");
        let picture = server::picture(&link)?;
        let shared = Arc::new(Shared {
            room,
            address: link,
            key,
            calibrate: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let served = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("rsing-phones".into())
            .spawn(move || server::serve(listener, Some(tls), served))
            .map_err(|e| e.to_string())?;
        Ok(Phones {
            folder: folder.to_path_buf(),
            kept,
            shared,
            host,
            picture,
        })
    }

    pub fn room(&self) -> &Room {
        &self.shared.room
    }

    /// Save the registered phones, if anything about them is new.
    pub fn keep(&self) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let new = self.room().register();
        if *kept == new {
            return;
        }
        let part = self.folder.join("registered.part");
        let text = serde_json::to_string(&new).unwrap_or_default();
        let saved = std::fs::write(&part, text)
            .and_then(|()| std::fs::rename(&part, self.folder.join(REGISTER)));
        if let Err(error) = saved {
            eprintln!("[phones] the phones are known only until the end: {error}");
        }
        *kept = new;
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// Where the page is. The computer may have moved to another network since.
    pub fn host(&self) -> SocketAddr {
        self.host
    }

    /// Whether this computer has lost the address of the page.
    pub fn gone(&self) -> bool {
        UdpSocket::bind((self.host.ip(), 0)).is_err()
    }

    /// A page to print and hang up. `lines` stand below the picture.
    pub fn poster(&self, title: &str, lines: &[&str]) -> Result<String, String> {
        let escaped = |text: &str| {
            let text = text.replace('&', "&amp;");
            text.replace('<', "&lt;").replace('>', "&gt;")
        };
        let picture = server::qr_code(&self.shared.address).map_err(|e| e.to_string())?;
        // The page needs the drawing alone, without the head of an SVG file.
        let picture = picture.find("<svg").map_or("", |at| &picture[at..]);
        let lines: String = lines
            .iter()
            .map(|line| format!("<p>{}</p>\n", escaped(line)))
            .collect();
        let title = escaped(title);
        Ok(format!(
            "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title>\n\
             <style>@page {{ margin: 15mm }} body {{ font: 16pt/1.4 system-ui, sans-serif; \
             text-align: center; color: #000; background: #fff; max-width: 170mm; margin: auto }} \
             h1 {{ font-size: 34pt; margin: 8mm 0 }} svg {{ width: 110mm; height: 110mm }}\
             </style></head>\n<body onload=\"print()\">\n<h1>{title}</h1>\n{picture}\n{lines}\
             </body></html>\n"
        ))
    }

    /// What the phones scan: the dark places, row by row.
    pub fn picture(&self) -> &[Vec<bool>] {
        &self.picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_differ() {
        let key = random_key().unwrap();
        assert_eq!(key.len(), 16);
        assert_ne!(key, random_key().unwrap());
    }

    #[test]
    fn opens_beside_another_program_and_shows_a_square_picture() {
        let folder = std::env::temp_dir().join(format!("rsing-phones-{}", std::process::id()));
        let address = Ipv4Addr::LOCALHOST.into();
        let taken = TcpListener::bind((address, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        let phones = Phones::open(&folder, address, port).unwrap();
        assert_ne!(phones.host().port(), port);
        let picture = phones.picture();
        assert!(picture.len() >= 21 && picture.iter().all(|row| row.len() == picture.len()));
        // The corner of every such picture.
        assert!(picture[0][..7].iter().all(|dark| *dark) && !picture[1][1]);
        assert_eq!(phones.room().connected(), 0);

        // The printed picture still works after a restart.
        let poster = phones.poster("A & B", &["1 < 2"]).unwrap();
        assert!(poster.contains("<svg") && !poster.contains("<?xml"));
        assert!(poster.contains("<h1>A &amp; B</h1>") && poster.contains("<p>1 &lt; 2</p>"));
        let door = Door::read(&folder).unwrap();
        assert_eq!(door.port, phones.host().port());
        assert_eq!(
            phones.shared().address,
            format!("https://127.0.0.1:{}/#{}", door.port, door.key)
        );
        std::fs::write(folder.join(Door::FILE), "nonsense 1").unwrap();
        assert!(Door::read(&folder).is_none());
        door.save(&folder).unwrap();
        // Its port is still taken here, so only the key is the old one.
        phones.keep();
        assert!(!expects_phones(&folder));
        let hello = room::Hello {
            id: "a",
            name: "Ada",
            ..Default::default()
        };
        let (place, connection) = phones.room().enter(hello).unwrap();
        phones.room().hear(place, connection, &[]);
        phones.keep();
        assert!(expects_phones(&folder));
        let again = Phones::open(&folder, address, port).unwrap();
        assert_eq!(again.shared().key, phones.shared().key);
        assert_eq!(again.room().register(), phones.room().register());
        // In another network it is the same evening, and the key is the same.
        let moved = phones.open_also(address, port).unwrap();
        assert_ne!(moved.host(), phones.host());
        assert_eq!(moved.shared().key, phones.shared().key);
        assert_eq!(moved.room().everybody().len(), 1);
        assert!(!phones.gone());
        std::fs::write(folder.join(REGISTER), "nonsense").unwrap();
        assert!(!expects_phones(&folder));
        let _ = std::fs::remove_dir_all(folder);
    }
}
