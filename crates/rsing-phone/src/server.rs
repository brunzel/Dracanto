//! The two pages: one for the phones over HTTPS, one for the computer itself.

use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Message, WebSocket};

use crate::http::{read_request, respond, Request};
use crate::room::{FromPhone, Hello, Room};
use crate::songs;

const PHONE_PAGE: &str = include_str!("../web/phone.html");
const HOST_PAGE: &str = include_str!("../web/host.html");
const WORKLET: &str = include_str!("../web/worklet.js");
/// Those of the game.
const FONTS: [&[u8]; 3] = [
    include_bytes!("../../rsing-render/assets/fonts/DracantoSans-400.ttf"),
    include_bytes!("../../rsing-render/assets/fonts/DracantoSans-700.ttf"),
    include_bytes!("../../rsing-render/assets/fonts/Fraunces-600.ttf"),
];
const WASM: &[u8] = include_bytes!("../web/phone.wasm");

/// A phone asks for the time twice a second, so silence means that it is gone.
const PATIENCE: Duration = Duration::from_secs(10);
const MAX_CONNECTIONS: usize = 256;
const MAX_MESSAGE: usize = 32 * 1024;
/// How much of the voice the page at the computer shows.
const CURVE_MS: f64 = 6000.0;

pub struct Shared {
    pub room: Arc<Room>,
    /// Part of the address in the picture. Only who sees the screen can join.
    pub key: String,
    pub address: String,
    /// The page at the computer asks for a calibration.
    pub calibrate: AtomicBool,
    pub connections: AtomicUsize,
}

/// Serve everybody who connects, each on a thread of their own. With `tls` for the
/// phones, without it for this computer, where the page also controls the program.
pub fn serve(listener: TcpListener, tls: Option<Arc<ServerConfig>>, shared: Arc<Shared>) {
    for stream in listener.incoming().flatten() {
        let (tls, shared) = (tls.clone(), Arc::clone(&shared));
        if shared.connections.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            shared.connections.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        std::thread::spawn(move || {
            // Phones come and go; an interrupted connection is nothing special.
            let _ = accept(stream, tls, &shared);
            shared.connections.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

fn accept(stream: TcpStream, tls: Option<Arc<ServerConfig>>, shared: &Shared) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    match tls {
        Some(config) => {
            let connection = ServerConnection::new(config).map_err(io::Error::other)?;
            let mut stream = StreamOwned::new(connection, stream);
            handle(&mut stream, false, shared)?;
            stream.conn.send_close_notify();
            stream.flush()
        }
        None => {
            let mut stream = stream;
            handle(&mut stream, true, shared)
        }
    }
}

fn handle(stream: &mut (impl Read + Write), local: bool, shared: &Shared) -> io::Result<()> {
    const HTML: &str = "text/html; charset=utf-8";
    let request = read_request(stream)?;
    let ok = "200 OK";
    match (request.method.as_str(), request.path.as_str()) {
        // The computer has the page of the phones too, for tests without a phone.
        ("GET", "/") if local => respond(stream, ok, HTML, HOST_PAGE.as_bytes()),
        ("GET", "/" | "/phone") => {
            // The colors are there before the phone has signed in.
            let page = PHONE_PAGE.replace("/*theme*/", &shared.room.theme());
            respond(stream, ok, HTML, page.as_bytes())
        }
        ("GET", "/text.ttf") => respond(stream, ok, "font/ttf", FONTS[0]),
        ("GET", "/strong.ttf") => respond(stream, ok, "font/ttf", FONTS[1]),
        ("GET", "/title.ttf") => respond(stream, ok, "font/ttf", FONTS[2]),
        ("GET", "/worklet.js") => respond(stream, ok, "text/javascript", WORKLET.as_bytes()),
        ("GET", "/phone.wasm") => respond(stream, ok, "application/wasm", WASM),
        ("GET", "/mic") => listen(stream, request, shared),
        ("GET", "/songs" | "/search" | "/lyrics" | "/cover" | "/audio" | "/video")
            if parameter(&request.query, "key").as_ref() != Some(&shared.key) =>
        {
            respond(stream, "403 Forbidden", "text/plain", b"")
        }
        ("GET", "/songs") => {
            let songs = shared.room.songs();
            respond(stream, ok, "application/json", songs.list())
        }
        ("GET", "/search") => {
            let words = parameter(&request.query, "words").unwrap_or_default();
            let found = serde_json::to_vec(&shared.room.songs().search(&words))?;
            respond(stream, ok, "application/json", &found)
        }
        ("GET", "/lyrics") => {
            let song = parameter(&request.query, "song").unwrap_or_default();
            let lines = serde_json::to_vec(&shared.room.songs().lyrics(&song))?;
            respond(stream, ok, "application/json", &lines)
        }
        ("GET", "/cover") => {
            let song = parameter(&request.query, "song").unwrap_or_default();
            match shared.room.songs().cover(&song, shared.room.sings()) {
                Some(picture) => respond(stream, ok, "image/jpeg", &picture),
                None => respond(stream, "404 Not Found", "text/plain", b"not found"),
            }
        }
        ("GET", kind @ ("/audio" | "/video")) => {
            let song = parameter(&request.query, "song").unwrap_or_default();
            let songs = shared.room.songs();
            let (path, small) = match kind {
                "/audio" => {
                    let path = songs.audio(&song);
                    let small = path.as_ref().and_then(|path| shared.room.sounds.get(path));
                    (path, small)
                }
                _ => (songs.video(&song), None),
            };
            let (range, sings) = (request.header("range"), || shared.room.sings());
            match (small, path) {
                (Some(small), _) => songs::send_copy(stream, &small, range, sings),
                (None, Some(path)) => songs::send(stream, path, range, sings),
                (None, None) => respond(stream, "404 Not Found", "text/plain", b"not found"),
            }
        }
        ("GET", "/state") if local => {
            let state = serde_json::to_vec(&shared.room.state(CURVE_MS))?;
            respond(stream, ok, "application/json", &state)
        }
        ("GET", "/join") if local => {
            let picture = qr_code(&shared.address).map_err(io::Error::other)?;
            let join = serde_json::json!({ "address": shared.address, "picture": picture });
            respond(stream, ok, "application/json", join.to_string().as_bytes())
        }
        // Another website can send a request here, but not with a header of its own.
        ("POST", "/calibrate") if local && request.header("x-dracanto").is_some() => {
            shared.calibrate.store(true, Ordering::Relaxed);
            respond(stream, ok, "text/plain", b"")
        }
        _ => respond(stream, "404 Not Found", "text/plain", b"not found"),
    }
}

/// Browsers escape some signs, such as the colon in the id of a song.
fn parameter(query: &str, name: &str) -> Option<String> {
    let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
    let (_, value) = pairs.find(|(key, _)| *key == name)?;
    let mut parts = value.split('%');
    let mut plain = parts.next()?.as_bytes().to_vec();
    for part in parts {
        plain.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        plain.extend(&part.as_bytes()[2..]);
    }
    String::from_utf8(plain).ok()
}

/// The dark places of the picture that leads to `address`, row by row.
pub fn picture(address: &str) -> Result<Vec<Vec<bool>>, String> {
    let code = qrcode::QrCode::new(address).map_err(|e| e.to_string())?;
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark);
    let dark: Vec<_> = dark.collect();
    Ok(dark.chunks(code.width()).map(<[bool]>::to_vec).collect())
}

pub(crate) fn qr_code(address: &str) -> Result<String, qrcode::types::QrError> {
    let code = qrcode::QrCode::new(address)?;
    Ok(code.render::<qrcode::render::svg::Color>().build())
}

/// The lasting connection of a phone.
fn listen(stream: &mut (impl Read + Write), request: Request, shared: &Shared) -> io::Result<()> {
    let Some(key) = request.header("sec-websocket-key") else {
        return respond(stream, "400 Bad Request", "text/plain", b"");
    };
    if request.query != format!("key={}", shared.key) {
        return respond(stream, "403 Forbidden", "text/plain", b"");
    }
    write!(
        stream,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\r\n",
        derive_accept_key(key.as_bytes())
    )?;
    stream.flush()?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let mut socket =
        WebSocket::from_partially_read(stream, request.rest, Role::Server, Some(config));
    let mut place = None;
    let end = talk(&mut socket, &shared.room, &mut place);
    if let Some((place, connection)) = place {
        shared.room.leave(place, connection);
    }
    let _ = socket.close(None);
    let _ = socket.flush();
    end
}

fn talk<S: Read + Write>(
    socket: &mut WebSocket<S>,
    room: &Room,
    place: &mut Option<(usize, u64)>,
) -> io::Result<()> {
    let mut cursor = None;
    loop {
        let text = match socket.read().map_err(io::Error::other)? {
            Message::Text(text) => text,
            Message::Close(_) => return Ok(()),
            _ => continue,
        };
        let stays = match (serde_json::from_str(&text)?, *place) {
            (
                FromPhone::Hello {
                    id,
                    name,
                    device,
                    kind,
                    model,
                },
                // A phone that turns the microphone on says more about itself.
                _,
            ) => {
                cursor = None;
                *place = room.enter(Hello {
                    id: &id,
                    name: &name,
                    device: &device,
                    kind: &kind,
                    model: &model,
                });
                if place.is_none() {
                    let full = Message::text(r#"{"full":true}"#);
                    socket.send(full).map_err(io::Error::other)?;
                }
                place.is_some()
            }
            (FromPhone::Person { name }, Some((place, connection))) => {
                room.choose(place, connection, name)
            }
            (FromPhone::Wish { song }, Some((place, connection))) => {
                room.wish(place, connection, &song)
            }
            (FromPhone::Withdraw { song }, Some((place, connection))) => {
                room.withdraw(place, connection, &song)
            }
            (FromPhone::Alone { song, alone }, Some((place, connection))) => {
                room.alone(place, connection, &song, alone)
            }
            (FromPhone::Organize { order }, Some((place, connection))) => {
                room.organize(place, connection, order)
            }
            (FromPhone::Microphone { choice }, Some((place, connection))) => {
                room.take_microphone(place, connection, choice)
            }
            (FromPhone::Rest, Some((place, connection))) => room.rest(place, connection),
            (
                FromPhone::Voice {
                    readings,
                    echo,
                    epoch,
                    delay_ms,
                },
                Some((place, connection)),
            ) => {
                let active = room.hear(place, connection, &readings);
                if active && echo {
                    if let Some(bytes) =
                        room.reference_reply(place, connection, &mut cursor, epoch, delay_ms)
                    {
                        socket
                            .send(Message::binary(bytes))
                            .map_err(io::Error::other)?;
                    }
                }
                active
            }
            (
                FromPhone::Ping {
                    seen,
                    sent,
                    round_trip,
                },
                Some((place, connection)),
            ) => match room.answer(place, connection, sent, round_trip, seen) {
                Some(pong) => {
                    let pong = Message::text(serde_json::to_string(&pong)?);
                    socket.send(pong).map_err(io::Error::other)?;
                    true
                }
                None => false,
            },
            _ => false,
        };
        if !stays {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::Pong;

    fn start() -> (String, Arc<Shared>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let shared = Arc::new(Shared {
            room: Arc::default(),
            key: "secret".into(),
            address: "https://192.0.2.1:8443/#secret".into(),
            calibrate: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let served = Arc::clone(&shared);
        std::thread::spawn(move || serve(listener, None, served));
        (address, shared)
    }

    fn ask(address: &str, head: &str) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        write!(stream, "{head}\r\n\r\n").unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        String::from_utf8_lossy(&answer).into_owned()
    }

    fn join(address: &str, key: &str) -> Option<WebSocket<TcpStream>> {
        let stream = TcpStream::connect(address).unwrap();
        let url = format!("ws://{address}/mic?key={key}");
        tungstenite::client(url, stream)
            .ok()
            .map(|(socket, _)| socket)
    }

    #[test]
    fn a_phone_joins_with_the_key_and_reports_its_voice() {
        let (address, shared) = start();
        assert!(join(&address, "wrong").is_none());
        let mut phone = join(&address, "secret").unwrap();
        for message in [
            r#"{"type":"hello","id":"a","name":"Ada","device":"test"}"#,
            r#"{"type":"voice","readings":[[1.5,9.0,-20.0],[12.0,null,-80.0]]}"#,
            r#"{"type":"ping","sent":7.25,"round_trip":null}"#,
        ] {
            phone.send(Message::text(message)).unwrap();
        }
        let pong: Pong = serde_json::from_str(phone.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!((pong.sent, pong.place), (7.25, 0));
        assert!((0.0..=shared.room.now_ms()).contains(&pong.host));
        let state = ask(&address, "GET /state HTTP/1.1");
        assert!(state.contains(r#""name":"Ada""#), "{state}");
        assert!(state.contains(r#""connected":true"#), "{state}");
    }

    #[test]
    fn echo_capable_phone_receives_stereo_and_returns_delay_with_voice() {
        let (address, shared) = start();
        let mut phone = join(&address, "secret").unwrap();
        phone
            .get_mut()
            .set_read_timeout(Some(std::time::Duration::from_secs(3)))
            .unwrap();
        let song = rsing_audio::PlaybackReference {
            epoch: 3,
            first: 480,
            frames: vec![[7, -5]; 8],
        };
        shared
            .room
            .publish_reference(&song, 30.5, std::iter::once("Ada"));
        for message in [
            r#"{"type":"hello","id":"a","name":"Ada","device":"test"}"#,
            r#"{"type":"voice","echo":true,"epoch":0,"delay_ms":null,"readings":[[1.5,9.0,-20.0]]}"#,
        ] {
            phone.send(Message::text(message)).unwrap();
        }
        let Message::Binary(bytes) = phone.read().unwrap() else {
            panic!("expected stereo");
        };
        assert_eq!(bytes.len(), 16 + 4 * 8);
        assert_eq!(&bytes[..4], &3u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &480u32.to_le_bytes());
        assert_eq!(&bytes[16..20], &[7, 0, 251, 255]);
        for message in [
            r#"{"type":"voice","echo":true,"epoch":3,"delay_ms":128.5,"readings":[[12.0,null,-80.0]]}"#,
            r#"{"type":"ping","sent":7.25,"round_trip":null}"#,
        ] {
            phone.send(Message::text(message)).unwrap();
        }
        assert!(phone.read().unwrap().is_text());
        assert_eq!(shared.room.automatic_delay("Ada"), Some(128.5));
    }

    #[test]
    fn songs_are_only_for_who_has_the_key() {
        let (address, shared) = start();
        let path = std::env::temp_dir().join(format!("rsing-heard-{}.mp3", std::process::id()));
        std::fs::write(&path, b"sound").unwrap();
        let chart = path.with_extension("txt");
        let notes = "#TITLE:One\n#ARTIST:Two\n#BPM:60\n: 0 2 0 Moon\nE\n";
        std::fs::write(&chart, notes).unwrap();
        shared.room.set_songs(songs::Songs::new(
            vec![songs::Song {
                id: "v1:ab12".into(),
                title: "One".into(),
                artist: "Two".into(),
                medley: true,
                preview: Some(3.0),
                audio: Some(path.clone()),
                video: Some(path.with_extension("webm")),
                chart: chart.clone(),
                lyrics: rsing_library::search::SearchText::new("a blue moon above".into()),
                ..Default::default()
            }],
            songs::Shelves::default(),
        ));
        let get = |path: &str| ask(&address, &format!("GET {path} HTTP/1.1"));
        for closed in [
            "/songs",
            "/songs?key=wrong",
            "/audio?song=v1:ab12",
            "/video?song=v1:ab12",
            "/cover?song=v1:ab12",
            "/search?words=moon",
            "/lyrics?song=v1:ab12",
        ] {
            assert!(get(closed).starts_with("HTTP/1.1 403"), "{closed}");
        }
        assert!(get("/songs?key=secret").contains(r#"[["v1:ab12","One","Two",false,3.0,true"#));
        let video = get("/video?key=secret&song=v1:ab12");
        assert!(video.starts_with("HTTP/1.1 404"), "the file is gone");
        assert!(get("/cover?key=secret&song=v1:ab12").starts_with("HTTP/1.1 404"));
        for id in ["v1:ab12", "v1%3Aab12", "v1%3aab12"] {
            let answer = get(&format!("/audio?key=secret&song={id}"));
            assert!(answer.ends_with("\r\n\r\nsound"), "{id}");
        }
        for wrong in ["v1%3", "v1%", "%zzab12", "v1%ffab12"] {
            let answer = get(&format!("/audio?key=secret&song={wrong}"));
            assert!(answer.starts_with("HTTP/1.1 404"), "{wrong}");
        }
        assert!(get("/audio?key=secret&song=../x").starts_with("HTTP/1.1 404"));
        let found = r#"{"count":1,"songs":[["v1:ab12","... a blue moon above ..."]]}"#;
        assert!(get("/search?key=secret&words=Blue%20Moon").ends_with(found));
        assert!(get("/search?key=secret").ends_with(r#"{"count":0,"songs":[]}"#));
        let lines = r#"[{"start_ms":0.0,"text":"Moon","notes":[[0.0,500.0,0,":","Moon"]]}]"#;
        assert!(get("/lyrics?key=secret&song=v1%3Aab12").ends_with(lines));
        assert!(get("/lyrics?key=secret&song=../x").ends_with("\r\n\r\n[]"));
        for file in [path, chart] {
            let _ = std::fs::remove_file(file);
        }
    }

    #[test]
    fn the_page_has_the_colors_of_the_game_before_anybody_signs_in() {
        let (address, shared) = start();
        shared.room.set_theme(":root{--bg:#123456}");
        let page = ask(&address, "GET /phone HTTP/1.1");
        assert!(page.contains("<style id=\"theme\">:root{--bg:#123456}</style>"));
        for font in ["text", "strong", "title"] {
            let answer = ask(&address, &format!("GET /{font}.ttf HTTP/1.1"));
            assert!(answer.contains("font/ttf"), "{font}");
        }
    }

    #[test]
    fn nonsense_ends_the_connection_and_not_the_server() {
        let (address, _) = start();
        let mut phone = join(&address, "secret").unwrap();
        phone.send(Message::text("nonsense")).unwrap();
        assert!(matches!(phone.read(), Err(_) | Ok(Message::Close(_))));
        assert!(ask(&address, "GET / HTTP/1.1").starts_with("HTTP/1.1 200"));
        assert!(ask(&address, "GET /../secret HTTP/1.1").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn other_websites_cannot_start_the_tones() {
        let (address, shared) = start();
        assert!(ask(&address, "POST /calibrate HTTP/1.1").starts_with("HTTP/1.1 404"));
        assert!(!shared.calibrate.load(Ordering::Relaxed));
        let own = ask(&address, "POST /calibrate HTTP/1.1\r\nX-Dracanto: 1");
        assert!(own.starts_with("HTTP/1.1 200"));
        assert!(shared.calibrate.load(Ordering::Relaxed));
    }

    #[test]
    fn the_join_picture_is_for_this_computer_only() {
        let (address, shared) = start();
        assert!(ask(&address, "GET /join HTTP/1.1").contains("<svg"));
        let mut answer = Vec::new();
        let mut request = io::Cursor::new(b"GET /join HTTP/1.1\r\n\r\n".to_vec());
        struct Both<'a>(&'a mut io::Cursor<Vec<u8>>, &'a mut Vec<u8>);
        impl Read for Both<'_> {
            fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
                self.0.read(data)
            }
        }
        impl Write for Both<'_> {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.1.write(data)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        handle(&mut Both(&mut request, &mut answer), false, &shared).unwrap();
        assert!(answer.starts_with(b"HTTP/1.1 404"));
    }
}
