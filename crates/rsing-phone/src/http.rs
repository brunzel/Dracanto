//! As much HTTP as two small pages need: one request per connection.

use std::io::{self, Read, Write};

/// Longer than any request of a browser to these pages.
const MAX_HEAD: usize = 16 * 1024;

pub struct Request {
    pub method: String,
    /// Without the part behind `?`.
    pub path: String,
    pub query: String,
    headers: Vec<(String, String)>,
    /// What was read behind the head.
    pub rest: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// Read the head of a request. The names of the headers become lower case.
pub fn read_request(stream: &mut impl Read) -> io::Result<Request> {
    let bad = |what| io::Error::new(io::ErrorKind::InvalidData, what);
    let mut data = Vec::new();
    let mut part = [0; 2048];
    let end = loop {
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if data.len() > MAX_HEAD {
            return Err(bad("the request is too long"));
        }
        match stream.read(&mut part)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            count => data.extend_from_slice(&part[..count]),
        }
    };
    let rest = data.split_off(end + 4);
    let head = std::str::from_utf8(&data).map_err(|_| bad("the request is no text"))?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target)) = (first.next(), first.next()) else {
        return Err(bad("the request has no address"));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        headers,
        rest,
    })
}

pub fn respond(stream: &mut impl Write, status: &str, kind: &str, body: &[u8]) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_request_that_arrives_in_pieces() {
        let first: &[u8] = b"GET /mic?key=abc HTTP/1.1\r\nHo";
        let second: &[u8] = b"st: a\r\nUpgrade:  websocket\r\n\r\nrest";
        let request = read_request(&mut first.chain(second)).unwrap();
        assert_eq!(
            (request.method.as_str(), request.path.as_str()),
            ("GET", "/mic")
        );
        assert_eq!(request.query, "key=abc");
        assert_eq!(request.header("upgrade"), Some("websocket"));
        assert_eq!(request.header("cookie"), None);
        assert_eq!(request.rest, b"rest");
    }

    #[test]
    fn refuses_endless_and_broken_requests() {
        assert!(read_request(&mut io::repeat(b'a')).is_err());
        assert!(read_request(&mut &b"GET / HTTP/1.1\r\n"[..]).is_err());
        assert!(read_request(&mut &b"GET\r\n\r\n"[..]).is_err());
    }
}
