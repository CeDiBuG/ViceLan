//! The relay of a local network: the node the mod talks to, so a lobby lives on
//! one PC of the LAN and nothing leaves the house.
//!
//! One port serves everything the mod asks for:
//!
//! * `GET /nodes.json`            the node list (one node: this one)
//! * `GET /v1/online/lobbies`     the public lobbies
//! * `GET /ws` (upgrade)          the WebSocket: hello, create_lobby, join,
//!                                relay, ping -- the envelopes of [`crate::proto`]
//!
//! It runs inside the game (Addons > Kerosene Multi > Multiplayer > Host a
//! LAN server) or on its own as the `lanrelay` binary.  The node's address in
//! the list is the `Host:` the client used to reach it, so there is no IP to
//! configure.  No TLS and no accounts: it is meant for a trusted LAN.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const NODE_ID: &str = "lan-1";
const MAX_FRAME: usize = 1 << 20;
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Where the relay writes what happened.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

type Out = Arc<Mutex<TcpStream>>;

struct Player {
    uid: String,
    name: String,
    out: Out,
}

struct Lobby {
    id: String,
    /// Empty for a public lobby.
    code: String,
    public: bool,
    max: usize,
    players: Vec<Player>,
}

#[derive(Default)]
struct Hub {
    lobbies: HashMap<String, Lobby>,
}

/// The relay's state and its log.
pub struct Server {
    hub: Mutex<Hub>,
    log: Log,
}

impl Server {
    fn lock(&self) -> Result<MutexGuard<'_, Hub>, PoisonError<MutexGuard<'_, Hub>>> {
        self.hub.lock()
    }

    fn say(&self, line: &str) {
        (self.log)(line);
    }
}

type Shared = Arc<Server>;

/// Listens on `0.0.0.0:port` until `stop` is set.  Blocks the calling thread.
pub fn serve(port: u16, stop: Arc<AtomicBool>, log: Log) -> Result<(), String> {
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("cannot listen on port {port}: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    (log)(&format!("lanrelay: listening on 0.0.0.0:{port}"));
    let hub: Shared = Arc::new(Server { hub: Mutex::new(Hub::default()), log });
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let hub = Arc::clone(&hub);
                let _ = std::thread::Builder::new().name("lan-conn".into()).spawn(move || {
                    let peer = stream.peer_addr().map(|a| a.to_string()).unwrap_or_default();
                    if let Err(why) = serve_one(stream, &hub, &peer) {
                        if !why.is_empty() {
                            hub.say(&format!("lanrelay: {peer}: {why}"));
                        }
                    }
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
    // Stopped: everybody in a lobby is let go, so their games notice at once.
    if let Ok(hub) = hub.lock() {
        for lobby in hub.lobbies.values() {
            for player in &lobby.players {
                if let Ok(stream) = player.out.lock() {
                    let _ = stream.shutdown(Shutdown::Both);
                }
            }
        }
    }
    hub.say("lanrelay: stopped");
    Ok(())
}

/// The address the OS would use to leave for the network.  A UDP "connect"
/// sends nothing; it only makes the OS pick a source address.
pub fn local_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.255.255:9").ok().or_else(|| socket.connect("10.255.255.255:9").ok())?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn random() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0x2545_f491_4f6c_dd1d);
    let n = COUNTER.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut x = n ^ t.rotate_left(17) ^ (&n as *const u64 as u64);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

fn new_code(hub: &Hub) -> String {
    loop {
        let mut x = random();
        let code: String = (0..6)
            .map(|_| {
                let c = CODE_ALPHABET[(x % CODE_ALPHABET.len() as u64) as usize] as char;
                x /= CODE_ALPHABET.len() as u64;
                c
            })
            .collect();
        if !hub.lobbies.values().any(|l| l.code == code) {
            return code;
        }
    }
}

// ---- HTTP -------------------------------------------------------------------

fn serve_one(mut stream: TcpStream, hub: &Shared, peer: &str) -> Result<(), String> {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let end = loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break end;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err(String::new()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(format!("reading the request: {e}")),
        }
        if buf.len() > 16 << 10 {
            return Err("request too large".into());
        }
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let rest = buf.split_off(end + 4);
    let mut lines = head.lines();
    let request = lines.next().unwrap_or_default();
    let target = request.split_whitespace().nth(1).unwrap_or("/").to_string();
    let (mut host, mut key, mut upgrade) = (String::new(), String::new(), false);
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => host = value.to_string(),
            "sec-websocket-key" => key = value.to_string(),
            "upgrade" => upgrade = value.eq_ignore_ascii_case("websocket"),
            _ => {}
        }
    }
    let path = target.split('?').next().unwrap_or("/");

    if upgrade && !key.is_empty() {
        let mut sha = Sha1::new();
        sha.update(key.as_bytes());
        sha.update(GUID.as_bytes());
        let accept = BASE64.encode(sha.finalize());
        let reply = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        stream.write_all(reply.as_bytes()).map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(None);
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        return websocket(stream, rest, hub, peer);
    }

    let body = match path {
        "/nodes.json" => {
            let host = if host.is_empty() { "127.0.0.1:7777".to_string() } else { host };
            let players: usize = hub.lock().unwrap_or_else(PoisonError::into_inner).lobbies.values().map(|l| l.players.len()).sum();
            json!({
                "success": true,
                "data": {
                    "generated_at": now_secs(),
                    "ttl": 30,
                    "nodes": [{
                        "id": NODE_ID,
                        "name": "LAN relay",
                        "url": format!("ws://{host}"),
                        "region": "lan",
                        "max_players": 64,
                        "current_players": players,
                        "version": 1,
                        "ttl": 30
                    }]
                }
            })
        }
        "/v1/online/lobbies" => {
            let game = target
                .split_once("game_id=")
                .map(|(_, g)| g.split('&').next().unwrap_or("").to_string())
                .unwrap_or_default();
            let hub = hub.lock().unwrap_or_else(PoisonError::into_inner);
            let list: Vec<Value> = hub
                .lobbies
                .values()
                .filter(|l| l.public)
                .map(|l| {
                    json!({
                        "lobby_id": l.id,
                        "node_id": NODE_ID,
                        "game_id": game,
                        "class": "lan",
                        "status": if l.players.len() >= l.max { "full" } else { "waiting" },
                        "players": l.players.len(),
                        "max_players": l.max,
                        "full": l.players.len() >= l.max,
                        "region": "lan",
                        "version": 1
                    })
                })
                .collect();
            json!({ "success": true, "data": { "game_id": game, "node_id": NODE_ID,
                    "generated_at": now_secs(), "ttl": 30, "lobbies": list } })
        }
        _ => {
            let text = "not found";
            let reply = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
            let _ = stream.write_all(reply.as_bytes());
            return Err(String::new());
        }
    };
    let text = body.to_string();
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    stream.write_all(reply.as_bytes()).map_err(|e| e.to_string())?;
    Err(String::new())
}

// ---- WebSocket ---------------------------------------------------------------

fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(10 + payload.len());
    out.push(0x80 | opcode);
    let len = payload.len();
    if len < 126 {
        out.push(len as u8);
    } else if len <= u16::MAX as usize {
        out.push(126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(payload);
    out
}

fn send(out: &Out, opcode: u8, payload: &[u8]) -> bool {
    let bytes = frame(opcode, payload);
    let Ok(mut stream) = out.lock() else { return false };
    stream.write_all(&bytes).and_then(|()| stream.flush()).is_ok()
}

fn envelope(op: &str, payload: Value) -> String {
    json!({ "v": 1, "op": op, "payload": payload }).to_string()
}

fn say(out: &Out, op: &str, payload: Value) {
    send(out, 0x1, envelope(op, payload).as_bytes());
}

fn fail(out: &Out, code: &str, message: &str) {
    say(out, "error", json!({ "code": code, "message": message }));
}

/// One masked client frame off `buf`: `(fin, opcode, payload)`.
fn take_frame(buf: &mut Vec<u8>) -> Result<Option<(bool, u8, Vec<u8>)>, String> {
    if buf.len() < 2 {
        return Ok(None);
    }
    let fin = buf[0] & 0x80 != 0;
    let opcode = buf[0] & 0x0F;
    let masked = buf[1] & 0x80 != 0;
    let mut len = (buf[1] & 0x7F) as usize;
    let mut at = 2;
    if len == 126 {
        if buf.len() < at + 2 {
            return Ok(None);
        }
        len = u16::from_be_bytes([buf[at], buf[at + 1]]) as usize;
        at += 2;
    } else if len == 127 {
        if buf.len() < at + 8 {
            return Ok(None);
        }
        len = u64::from_be_bytes(buf[at..at + 8].try_into().unwrap()) as usize;
        at += 8;
    }
    if len > MAX_FRAME {
        return Err("frame too large".into());
    }
    let mask = if masked {
        if buf.len() < at + 4 {
            return Ok(None);
        }
        let m = [buf[at], buf[at + 1], buf[at + 2], buf[at + 3]];
        at += 4;
        Some(m)
    } else {
        None
    };
    if buf.len() < at + len {
        return Ok(None);
    }
    let mut payload = buf[at..at + len].to_vec();
    if let Some(mask) = mask {
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[i & 3];
        }
    }
    buf.drain(..at + len);
    Ok(Some((fin, opcode, payload)))
}

/// Who this socket is, once it has entered a lobby.
struct Session {
    uid: String,
    name: String,
    lobby: Option<String>,
}

fn websocket(stream: TcpStream, mut buf: Vec<u8>, hub: &Shared, peer: &str) -> Result<(), String> {
    let mut reader = stream.try_clone().map_err(|e| e.to_string())?;
    let out: Out = Arc::new(Mutex::new(stream));
    let mut session = Session { uid: format!("lan_{:08x}", random() as u32), name: String::new(), lobby: None };
    let mut message: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let result = 'conn: loop {
        loop {
            let (fin, opcode, payload) = match take_frame(&mut buf) {
                Ok(Some(f)) => f,
                Ok(None) => break,
                Err(e) => break 'conn Err(e),
            };
            match opcode {
                0x8 => {
                    send(&out, 0x8, &[]);
                    break 'conn Ok(());
                }
                0x9 => {
                    send(&out, 0xA, &payload);
                }
                0xA => {}
                0x1 | 0x0 => {
                    if opcode == 0x1 {
                        message.clear();
                    }
                    message.extend_from_slice(&payload);
                    if fin {
                        let text = String::from_utf8_lossy(&message).into_owned();
                        message.clear();
                        handle(&text, &out, hub, &mut session, peer);
                    }
                }
                _ => {}
            }
        }
        match reader.read(&mut chunk) {
            Ok(0) => break Ok(()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => break Err(format!("{e}")),
        }
    };
    leave(hub, &mut session);
    result.map_err(|e| if e.is_empty() { String::new() } else { e })
}

fn handle(text: &str, out: &Out, hub: &Shared, session: &mut Session, peer: &str) {
    let Ok(message) = serde_json::from_str::<Value>(text) else { return };
    let op = message.get("op").and_then(Value::as_str).unwrap_or("");
    let payload = message.get("payload").cloned().unwrap_or(Value::Null);
    match op {
        "hello" => say(out, "hello_ack", json!({ "node_id": NODE_ID, "player_uid": session.uid })),
        "ping" => say(out, "pong", json!({ "ts": payload.get("ts").cloned().unwrap_or(Value::Null) })),
        "create_lobby" | "join" => {
            leave(hub, session);
            enter(out, hub, session, op == "create_lobby", &payload, peer);
        }
        "relay" => {
            let Some(id) = session.lobby.clone() else { return };
            let data = payload.get("data").cloned().unwrap_or(Value::Null);
            let targets: Vec<Out> = {
                let hub = hub.lock().unwrap_or_else(PoisonError::into_inner);
                hub.lobbies
                    .get(&id)
                    .map(|l| l.players.iter().filter(|p| p.uid != session.uid).map(|p| Arc::clone(&p.out)).collect())
                    .unwrap_or_default()
            };
            let text = envelope("data_relay", json!({ "from": session.uid, "data": data }));
            for target in targets {
                send(&target, 0x1, text.as_bytes());
            }
        }
        _ => {}
    }
}

fn player_json(p: &Player) -> Value {
    json!({ "player_uid": p.uid, "username": p.name })
}

fn enter(out: &Out, server: &Shared, session: &mut Session, create: bool, payload: &Value, peer: &str) {
    let wanted = payload.get("username").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let mut hub = server.lock().unwrap_or_else(PoisonError::into_inner);

    let id = if create {
        let public = payload.get("public").and_then(Value::as_bool).unwrap_or(false);
        let max = payload.get("max_players").and_then(Value::as_u64).unwrap_or(8).clamp(1, 64) as usize;
        let tag = format!("{:04x}", random() as u16);
        let (id, code) = if public {
            (format!("public::{tag}"), String::new())
        } else {
            let code = new_code(&hub);
            (format!("private::{}", code.to_ascii_lowercase()), code)
        };
        hub.lobbies.insert(id.clone(), Lobby { id: id.clone(), code, public, max, players: Vec::new() });
        id
    } else {
        let found = if let Some(code) = payload.get("code").and_then(Value::as_str).filter(|c| !c.is_empty()) {
            let code = code.trim().to_ascii_uppercase();
            hub.lobbies.values().find(|l| l.code == code).map(|l| l.id.clone())
        } else if let Some(room) = payload.get("room_id").and_then(Value::as_str) {
            hub.lobbies.contains_key(room).then(|| room.to_string())
        } else {
            None
        };
        match found {
            Some(id) => id,
            None => return fail(out, "lobby_not_found", "no such lobby on this relay"),
        }
    };

    let lobby = hub.lobbies.get_mut(&id).expect("the lobby was just found or made");
    if lobby.players.len() >= lobby.max {
        return fail(out, "lobby_full", "the lobby is full");
    }
    // Names are how the mod tells players apart: keep them unique.
    let base = if wanted.is_empty() { format!("player-{}", &session.uid[session.uid.len() - 4..]) } else { wanted };
    let mut name = base.clone();
    let mut n = 2;
    while lobby.players.iter().any(|p| p.name == name) {
        name = format!("{base}_{n}");
        n += 1;
    }
    let me = Player { uid: session.uid.clone(), name: name.clone(), out: Arc::clone(out) };
    let joined = player_json(&me);
    let others: Vec<Out> = lobby.players.iter().map(|p| Arc::clone(&p.out)).collect();
    lobby.players.push(me);
    session.name = name.clone();
    session.lobby = Some(id.clone());

    let info = json!({
        "lobby_id": lobby.id,
        "code": lobby.code,
        "player_uid": session.uid,
        "players": lobby.players.iter().map(player_json).collect::<Vec<_>>(),
    });
    let count = lobby.players.len();
    let (code, public) = (lobby.code.clone(), lobby.public);
    drop(hub);

    say(out, if create { "lobby_created" } else { "lobby_info" }, info);
    for other in others {
        say(&other, "player_joined", json!({ "player": joined }));
    }
    server.say(&format!(
        "lanrelay: {name} ({peer}) {} {} lobby {} ({count} players)",
        if create { "created the" } else { "joined the" },
        if public { "public" } else { "private" },
        if public { id } else { code },
    ));
}

fn leave(hub: &Shared, session: &mut Session) {
    let Some(id) = session.lobby.take() else { return };
    let (others, gone) = {
        let mut hub = hub.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(lobby) = hub.lobbies.get_mut(&id) else { return };
        let gone = lobby.players.iter().find(|p| p.uid == session.uid).map(player_json);
        lobby.players.retain(|p| p.uid != session.uid);
        let others: Vec<Out> = lobby.players.iter().map(|p| Arc::clone(&p.out)).collect();
        if lobby.players.is_empty() {
            hub.lobbies.remove(&id);
        }
        (others, gone)
    };
    if let Some(gone) = gone {
        hub.say(&format!("lanrelay: {} left {id}", session.name));
        for other in others {
            say(&other, "player_left", json!({ "player": gone }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netio::Url;
    use crate::proto::{self, Message};
    use crate::ws::{Event, Ws};

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn next(ws: &mut Ws, op: &str) -> Message {
        for _ in 0..200 {
            if let Some(Event::Text(text)) = ws.next(Duration::from_millis(50)).unwrap() {
                let m = Message::parse(&text).unwrap();
                if m.op == op {
                    return m;
                }
            }
        }
        panic!("no {op}");
    }

    #[test]
    fn two_clients_make_and_join_a_lobby_and_hear_each_other() {
        let port = free_port();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let log: Log = Arc::new(|_| {});
        let server = std::thread::spawn(move || serve(port, flag, log));
        std::thread::sleep(Duration::from_millis(300));

        let nodes = crate::net::fetch_nodes(&format!("http://127.0.0.1:{port}/nodes.json")).unwrap();
        assert_eq!(nodes.len(), 1);
        let url = Url::parse(&nodes[0].ws_url()).unwrap();

        let mut host = Ws::connect(&url).unwrap();
        host.send_text(&proto::envelope("hello", json!({"game_id": "america"}))).unwrap();
        assert_eq!(next(&mut host, "hello_ack").text("node_id"), nodes[0].id);
        host.send_text(&proto::envelope("create_lobby", json!({"username": "host"}))).unwrap();
        let made = next(&mut host, "lobby_created");
        let code = made.text("code");
        assert_eq!(code.len(), 6);
        let lobby = made.text("lobby_id");

        let mut guest = Ws::connect(&url).unwrap();
        guest.send_text(&proto::envelope("join", json!({"code": code, "username": "guest"}))).unwrap();
        assert_eq!(next(&mut guest, "lobby_info").text("lobby_id"), lobby);
        assert_eq!(next(&mut host, "player_joined").payload["player"]["username"], "guest");

        guest
            .send_text(&proto::envelope("relay", json!({"lobby_id": lobby, "data": {"t": "s", "n": "guest"}})))
            .unwrap();
        let heard = next(&mut host, "data_relay");
        assert_eq!(heard.payload["data"]["n"], "guest");

        let lobbies = crate::net::fetch_lobbies(&format!("http://127.0.0.1:{port}/v1/online/lobbies?game_id=america"))
            .unwrap();
        assert!(lobbies.is_empty(), "a private lobby is not listed");

        guest.send_text(&proto::envelope("join", json!({"code": "ZZZZZZ"}))).unwrap();
        let none = next(&mut guest, "error");
        assert_eq!(none.error().map(|e| e.0), Some("lobby_not_found"));

        stop.store(true, Ordering::Relaxed);
        server.join().unwrap().unwrap();
    }
}
