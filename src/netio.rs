//! Sockets: a URL, a plain TCP stream, and a plain HTTP GET.  The LAN relay
//! speaks no TLS, so there is none here.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::Duration;

/// A parsed `ws://` or `http://` URL.
#[derive(Debug, Clone, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Url, String> {
        let (scheme, rest) = text
            .split_once("://")
            .ok_or_else(|| format!("not a URL: {text}"))?;
        let scheme = scheme.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "ws" | "http" => 80,
            other => return Err(format!("unsupported scheme {other} (the LAN relay is plain ws/http)")),
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if authority.is_empty() {
            return Err(format!("no host in {text}"));
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
                (h.to_string(), p.parse().map_err(|_| format!("bad port in {text}"))?)
            }
            _ => (authority.to_string(), default_port),
        };
        Ok(Url { scheme, host, port, path: path.to_string() })
    }

    /// The `Host:` header value: the port only when it is not the default.
    pub fn authority(&self) -> String {
        if self.port == 80 { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }
}

/// A TCP stream.
pub enum Stream {
    Plain(TcpStream),
}

impl Stream {
    pub fn set_read_timeout(&self, timeout: Duration) -> io::Result<()> {
        match self {
            Stream::Plain(s) => s.set_read_timeout(Some(timeout)),
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Plain(s) => s.flush(),
        }
    }
}

/// How long one address gets. A node that is up answers in tens of
/// milliseconds, so this is only a ceiling for the ones that never answer.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Dials the first address of `addr` that answers: IPv4 first, and the
/// addresses of one family raced against each other.
///
/// The order is deliberate. Wine's stack has no IPv6, so an IPv6 address only
/// ever answers EADDRNOTAVAIL (os error 10049) and must not delay a working
/// IPv4 one; racing keeps one blackholed address from costing the whole
/// timeout before the next is tried.
fn dial(addr: &str) -> Result<TcpStream, String> {
    let addrs: Vec<SocketAddr> =
        addr.to_socket_addrs().map_err(|e| format!("{addr}: {e}"))?.collect();
    if addrs.is_empty() {
        return Err(format!("{addr}: no address"));
    }
    let mut last = String::from("no address answered");
    for ipv4 in [true, false] {
        let group: Vec<SocketAddr> =
            addrs.iter().copied().filter(|a| a.is_ipv4() == ipv4).collect();
        if group.is_empty() {
            continue;
        }
        let (answers, heard) = mpsc::channel();
        for sock in group {
            let answers = answers.clone();
            std::thread::spawn(move || {
                let _ = answers.send((sock, TcpStream::connect_timeout(&sock, CONNECT_TIMEOUT)));
            });
        }
        drop(answers);
        // The first success ends the round; the sockets still dialling are
        // dropped with their threads, and every failure is kept for the error.
        for (sock, answer) in heard {
            match answer {
                Ok(stream) => return Ok(stream),
                Err(e) => last = format!("{sock}: {e}"),
            }
        }
    }
    Err(format!("{addr}: {last}"))
}

/// Connects to `url`. The stream is left blocking with no read timeout;
/// callers set the one they want.
pub fn connect(url: &Url) -> Result<Stream, String> {
    let tcp = dial(&format!("{}:{}", url.host, url.port))?;
    let _ = tcp.set_nodelay(true);
    Ok(Stream::Plain(tcp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_carry_their_default_port() {
        let u = Url::parse("ws://relay.lan/ws").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.path.as_str()), ("relay.lan", 80, "/ws"));
        assert_eq!(u.authority(), "relay.lan");
        assert!(Url::parse("wss://relay.lan/ws").is_err());
    }

    #[test]
    fn a_named_port_and_path_survive() {
        let u = Url::parse("ws://127.0.0.1:5001/ws").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.path.as_str()), ("127.0.0.1", 5001, "/ws"));
        assert_eq!(u.authority(), "127.0.0.1:5001");
    }

    #[test]
    fn a_url_without_a_path_asks_for_the_root() {
        assert_eq!(Url::parse("http://example.test").unwrap().path, "/");
    }

    #[test]
    fn an_ipv4_listener_is_reached_though_ipv6_is_tried_first_by_the_system() {
        // `localhost` resolves to ::1 as well; only the 127.0.0.1 address is
        // listening, so this goes through the family fallback.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(connect(&Url::parse(&format!("http://localhost:{port}/")).unwrap()).is_ok());
    }


}
