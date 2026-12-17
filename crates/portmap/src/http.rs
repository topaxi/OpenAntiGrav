//! The little of HTTP a router's UPnP server is spoken to in: one request a connection, with
//! one deadline and one size limit over the whole answer.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The most an answer may be, headers included. A gateway's device description is a few KiB.
const LIMIT: usize = 128 << 10;

/// How long one request may take, connecting included. **Chosen.**
const DEADLINE: Duration = Duration::from_millis(1500);

/// Sends `method path` with `headers` (each ending in `\r\n`) and `body` to `server`: the
/// status and the body of the answer. `None` for anything that is not a whole answer within
/// the limits.
pub(crate) fn request(
    server: SocketAddr,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> Option<(u16, String)> {
    let until = Instant::now() + DEADLINE;
    let left =
        || Some(until.saturating_duration_since(Instant::now())).filter(|left| !left.is_zero());
    let mut stream = TcpStream::connect_timeout(&server, left()?).ok()?;
    stream.set_write_timeout(Some(left()?)).ok()?;
    // HTTP/1.0, so the answer is not chunked.
    let message = format!(
        "{method} {path} HTTP/1.0\r\nHost: {server}\r\nConnection: close\r\n\
         Content-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    );
    stream.write_all(message.as_bytes()).ok()?;
    let mut answer = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        stream.set_read_timeout(Some(left()?)).ok()?;
        let length = stream.read(&mut buffer).ok()?;
        if length == 0 {
            return parse(&answer, true);
        }
        answer.extend_from_slice(&buffer[..length]);
        if answer.len() > LIMIT {
            return None;
        }
        // A server that keeps the connection open has said how long its body is.
        if let Some(whole) = parse(&answer, false) {
            return Some(whole);
        }
    }
}

/// The status and body of `answer`, once it is whole: by its `Content-Length`, or else by the
/// connection having `closed`.
fn parse(answer: &[u8], closed: bool) -> Option<(u16, String)> {
    let head_end = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&answer[..head_end]).ok()?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let length = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())?
    });
    let mut body = &answer[head_end + 4..];
    match length {
        Some(length) if body.len() >= length => body = &body[..length],
        None if closed => {}
        _ => return None,
    }
    Some((status, String::from_utf8_lossy(body).into_owned()))
}
