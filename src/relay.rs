//! The relay: a small server that every player connects to. It knows rooms and people, but no games. What
//! players do in a game gets one order here and goes to everybody in the room, so all screens show the same.
//! It also hands out the website, so that others only need a browser.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, WebSocket, protocol::WebSocketConfig};

pub use crate::net::{PORT, VERSION};

include!(concat!(env!("OUT_DIR"), "/site.rs"));

/// What a phone or TV calls into the home network to find a relay, and the answer.
pub const CALL: &[u8] = b"HEXAPLAY?";
pub const ANSWER: &[u8] = b"HEXAPLAY!";

const ROOMS: usize = 500;
const PEOPLE: usize = 40;
const CONNECTIONS: usize = 400;
/// The longest game that is kept, in steps, and the longest step.
const STEPS: usize = 600_000;
const STEP: usize = 600;
/// Messages a second, on average, before the rest is left out.
const RATE: f64 = 60.0;
const SILENT: Duration = Duration::from_secs(35);
const EMPTY: Duration = Duration::from_secs(600);

// Rooms ----------------------------------------------------------------------------------

struct Member {
    id: u32,
    name: String,
    key: String,
    play: bool,
    conn: Option<u64>,
}
struct Room {
    members: Vec<Member>,
    leader: u32,
    next: u32,
    round: u32,
    start: Option<Value>,
    log: Vec<(u32, Value)>,
    empty: Option<Instant>,
}
/// Everything the relay knows, apart from the network.
#[derive(Default)]
pub struct Hub {
    rooms: BTreeMap<String, Room>,
    /// Which room and member a connection stands for.
    at: HashMap<u64, (String, u32)>,
    pub out: Vec<(u64, String)>,
    count: u64,
}

fn clean(name: &str) -> String {
    let n: String = name.chars().filter(|c| !c.is_control()).take(16).collect();
    if n.trim().is_empty() { "Player".into() } else { n.trim().into() }
}

impl Hub {
    fn say(&mut self, to: u64, v: Value) {
        self.out.push((to, v.to_string()));
    }
    fn all(&mut self, code: &str, v: Value) {
        let t = v.to_string();
        let to: Vec<u64> = self.rooms.get(code).iter().flat_map(|r| r.members.iter().filter_map(|m| m.conn)).collect();
        self.out.extend(to.into_iter().map(|c| (c, t.clone())));
    }
    /// Tells everybody who is in the room.
    fn tell(&mut self, code: &str) {
        let Some(r) = self.rooms.get(code) else { return };
        let people: Vec<Value> = r.members.iter().map(|m| json!({"id": m.id, "name": m.name, "play": m.play, "here": m.conn.is_some()})).collect();
        let all: Vec<(u64, Value)> = r.members.iter().filter_map(|m| Some((m.conn?, json!({"t": "room", "code": code, "you": m.id, "leader": r.leader, "members": people})))).collect();
        all.into_iter().for_each(|(c, v)| self.say(c, v));
    }
    fn code(&mut self) -> String {
        const LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
        loop {
            // Hard to guess, so that nobody walks into a room by accident.
            self.count += 1;
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(self.count);
            let mut n = h.finish() as usize;
            let c: String = (0..4).map(|_| { let l = LETTERS[n % 20]; n /= 20; l as char }).collect();
            if !self.rooms.contains_key(&c) {
                return c;
            }
        }
    }
    fn enter(&mut self, conn: u64, code: String, v: &Value) {
        self.gone(conn);
        let (name, key) = (clean(v["name"].as_str().unwrap_or("")), v["key"].as_str().unwrap_or("").chars().take(40).collect::<String>());
        let play = v["play"].as_bool().unwrap_or(true);
        let Some(r) = self.rooms.get_mut(&code) else {
            return self.say(conn, json!({"t": "no", "gone": true, "why": format!("There is no room {code}")}));
        };
        // Somebody who comes back gets their place again, also after a restart of the app.
        let old = r.members.iter().position(|m| !key.is_empty() && m.key == key).or_else(|| r.members.iter().position(|m| m.conn.is_none() && m.name == name));
        let id = match old {
            Some(i) => {
                let m = &mut r.members[i];
                m.key = key;
                if let Some(c) = m.conn.replace(conn) {
                    self.at.remove(&c);
                }
                m.id
            }
            None => {
                if r.members.len() >= PEOPLE {
                    // People who left for good make room.
                    match r.members.iter().position(|m| m.conn.is_none()) {
                        Some(i) => drop(r.members.remove(i)),
                        None => return self.say(conn, json!({"t": "no", "gone": true, "why": "This room is full"})),
                    }
                }
                let mut n = name.clone();
                let mut k = 2;
                while r.members.iter().any(|m| m.name == n) {
                    n = format!("{name} {k}");
                    k += 1;
                }
                r.next += 1;
                r.members.push(Member { id: r.next, name: n, key, play, conn: Some(conn) });
                r.next
            }
        };
        r.empty = None;
        if !r.members.iter().any(|m| m.id == r.leader && m.conn.is_some()) {
            r.leader = id;
        }
        let start = r.start.as_ref().map(|s| json!({"t": "start", "round": r.round, "v": s, "log": r.log}));
        self.at.insert(conn, (code.clone(), id));
        self.tell(&code);
        if let Some(s) = start {
            self.say(conn, s);
        }
    }
    /// A connection has ended, or leaves its room.
    pub fn gone(&mut self, conn: u64) {
        let Some((code, id)) = self.at.remove(&conn) else { return };
        let Some(r) = self.rooms.get_mut(&code) else { return };
        r.members.iter_mut().filter(|m| m.id == id).for_each(|m| m.conn = None);
        // Without a game, nobody needs an empty place.
        if r.start.is_none() {
            r.members.retain(|m| m.conn.is_some());
        }
        if r.leader == id && let Some(m) = r.members.iter().find(|m| m.conn.is_some()) {
            r.leader = m.id;
        }
        if r.members.iter().all(|m| m.conn.is_none()) {
            r.empty = Some(Instant::now());
        }
        self.tell(&code);
    }
    pub fn tidy(&mut self) {
        self.rooms.retain(|_, r| r.empty.is_none_or(|e| e.elapsed() < EMPTY));
    }
    pub fn heard(&mut self, conn: u64, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let t = v["t"].as_str().unwrap_or("");
        match t {
            "make" => {
                if self.rooms.len() >= ROOMS {
                    return self.say(conn, json!({"t": "no", "gone": true, "why": "This server has no room left"}));
                }
                let code = self.code();
                self.rooms.insert(code.clone(), Room { members: vec![], leader: 0, next: 0, round: 0, start: None, log: vec![], empty: None });
                return self.enter(conn, code, &v);
            }
            "join" => {
                let code = v["code"].as_str().unwrap_or("").chars().take(8).collect::<String>().to_uppercase();
                return self.enter(conn, code, &v);
            }
            "leave" => return self.gone(conn),
            _ => {}
        }
        let Some((code, id)) = self.at.get(&conn).cloned() else { return };
        let Some(r) = self.rooms.get_mut(&code) else { return };
        match t {
            "play" => {
                let on = v["on"].as_bool().unwrap_or(true);
                r.members.iter_mut().filter(|m| m.id == id).for_each(|m| m.play = on);
                self.tell(&code);
            }
            "start" if r.leader == id && text.len() < 14 * STEP => {
                r.round += 1;
                r.log.clear();
                r.start = Some(v["v"].clone());
                r.members.retain(|m| m.conn.is_some());
                let s = json!({"t": "start", "round": r.round, "v": v["v"], "log": []});
                self.tell(&code);
                self.all(&code, s);
            }
            "stop" if r.leader == id => {
                r.start = None;
                r.log.clear();
                r.members.retain(|m| m.conn.is_some());
                self.tell(&code);
                self.all(&code, json!({"t": "stop"}));
            }
            // The round keeps steps of the last game out of the next one.
            "do" if r.start.is_some() && v["round"] == r.round && text.len() < STEP && r.log.len() < STEPS => {
                r.log.push((id, v["v"].clone()));
                self.all(&code, json!({"t": "do", "who": id, "v": v["v"]}));
            }
            "say" if r.start.is_some() && v["round"] == r.round && text.len() < STEP => {
                self.all(&code, json!({"t": "say", "who": id, "v": v["v"]}));
            }
            _ => {}
        }
    }
}

// The network ----------------------------------------------------------------------------

type Socket = WebSocket<TcpStream>;

struct Conn {
    ws: Socket,
    seen: Instant,
    allowed: f64,
}

/// A running relay. It stops when this is dropped.
pub struct Relay {
    pub port: u16,
    stop: Arc<AtomicBool>,
    people: Arc<AtomicUsize>,
}
impl Relay {
    /// Port 0 takes any free one.
    pub fn start(port: u16) -> std::io::Result<Relay> {
        let l = TcpListener::bind(("0.0.0.0", port))?;
        let port = l.local_addr()?.port();
        l.set_nonblocking(true)?;
        let (stop, people) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let (tx, rx) = channel::<Socket>();
        let s = stop.clone();
        std::thread::spawn(move || {
            let busy = Arc::new(AtomicUsize::new(0));
            while !s.load(Relaxed) {
                match l.accept() {
                    Ok((c, _)) if busy.load(Relaxed) < 100 => {
                        let (tx, busy) = (tx.clone(), busy.clone());
                        busy.fetch_add(1, Relaxed);
                        std::thread::spawn(move || {
                            greet(c, port, &tx);
                            busy.fetch_sub(1, Relaxed);
                        });
                    }
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
        });
        // Answers devices that look for a relay in the home network.
        if let Ok(u) = UdpSocket::bind(("0.0.0.0", port)) {
            let s = stop.clone();
            let _ = u.set_read_timeout(Some(Duration::from_millis(500)));
            std::thread::spawn(move || {
                let mut b = [0; 64];
                while !s.load(Relaxed) {
                    match u.recv_from(&mut b) {
                        Ok((n, from)) if &b[..n] == CALL => drop(u.send_to(ANSWER, from)),
                        Ok(_) => {}
                        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        // Windows reports here that an earlier answer did not arrive.
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            });
        }
        let (s, n) = (stop.clone(), people.clone());
        std::thread::spawn(move || {
            let mut hub = Hub::default();
            let mut conns: BTreeMap<u64, Conn> = BTreeMap::new();
            let mut next = 0;
            let mut last = Instant::now();
            let mut tidy = Instant::now();
            while !s.load(Relaxed) {
                while let Ok(mut ws) = rx.try_recv() {
                    if conns.len() < CONNECTIONS && ws.get_ref().set_nonblocking(true).is_ok() {
                        let hi = json!({"t": "hi", "v": VERSION, "lan": lan().map(|ip| format!("{ip}:{port}"))});
                        let _ = ws.send(Message::text(hi.to_string()));
                        next += 1;
                        conns.insert(next, Conn { ws, seen: Instant::now(), allowed: RATE });
                    }
                }
                let passed = last.elapsed().as_secs_f64();
                last = Instant::now();
                let mut gone = vec![];
                for (id, c) in &mut conns {
                    c.allowed = (c.allowed + passed * RATE).min(3.0 * RATE);
                    for _ in 0..50 {
                        match c.ws.read() {
                            Ok(m) => {
                                c.seen = Instant::now();
                                c.allowed -= 1.0;
                                if let Message::Text(t) = &m && c.allowed > 0.0 {
                                    hub.heard(*id, t.as_str());
                                }
                            }
                            Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                            Err(_) => {
                                gone.push(*id);
                                break;
                            }
                        }
                    }
                    if c.seen.elapsed() > SILENT {
                        gone.push(*id);
                    }
                }
                for id in gone {
                    conns.remove(&id);
                    hub.gone(id);
                }
                for (to, t) in std::mem::take(&mut hub.out) {
                    let Some(c) = conns.get_mut(&to) else { continue };
                    match c.ws.write(Message::text(t)) {
                        Ok(()) => {}
                        Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
                        // Too slow or gone. It can come back and gets everything again.
                        Err(_) => c.seen = Instant::now().checked_sub(SILENT * 2).unwrap_or(c.seen),
                    }
                }
                for c in conns.values_mut() {
                    let _ = c.ws.flush();
                }
                if tidy.elapsed() > Duration::from_secs(20) {
                    tidy = Instant::now();
                    hub.tidy();
                }
                n.store(conns.len(), Relaxed);
                std::thread::sleep(Duration::from_millis(if conns.is_empty() { 40 } else { 4 }));
            }
        });
        Ok(Relay { port, stop, people })
    }
    pub fn people(&self) -> usize {
        self.people.load(Relaxed)
    }
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// This computer's address in the home network.
pub fn lan() -> Option<IpAddr> {
    let u = UdpSocket::bind("0.0.0.0:0").ok()?;
    // Sends nothing: it only asks which way such a message would go.
    u.connect("192.0.2.1:9").ok()?;
    u.local_addr().ok().map(|a| a.ip()).filter(|i| !i.is_unspecified())
}
/// Looks for a relay in the home network for a moment.
pub fn find(port: u16) -> Option<String> {
    let u = UdpSocket::bind("0.0.0.0:0").ok()?;
    u.set_broadcast(true).ok()?;
    u.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
    let mut b = [0; 64];
    for _ in 0..3 {
        let _ = u.send_to(CALL, ("255.255.255.255", port));
        let _ = u.send_to(CALL, ("127.0.0.1", port));
        if let Ok((n, from)) = u.recv_from(&mut b) && &b[..n] == ANSWER {
            return Some(format!("{}:{port}", from.ip()));
        }
    }
    None
}

/// Finds out whether a new connection is a player or a browser that wants the website.
fn greet(mut c: TcpStream, port: u16, tx: &Sender<Socket>) {
    // Accepted connections inherit this from the listener on Windows.
    let _ = c.set_nonblocking(false);
    let _ = c.set_nodelay(true);
    let _ = c.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = c.set_write_timeout(Some(Duration::from_secs(20)));
    let end = Instant::now() + Duration::from_secs(5);
    let mut b = [0; 8192];
    let head = loop {
        let Ok(n) = c.peek(&mut b) else { return };
        if n == 0 || n == b.len() || Instant::now() > end {
            return;
        }
        if let Some(i) = b[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = String::from_utf8_lossy(&b[..head]).to_string();
    if text.to_ascii_lowercase().contains("upgrade: websocket") {
        let set = WebSocketConfig::default().max_message_size(Some(16 << 10)).max_frame_size(Some(16 << 10)).max_write_buffer_size(16 << 20);
        if let Ok(ws) = tungstenite::accept_with_config(c, Some(set)) {
            let _ = tx.send(ws);
        }
        return;
    }
    if c.read_exact(&mut b[..head]).is_err() {
        return;
    }
    let mut first = text.split_whitespace();
    let (how, path) = (first.next().unwrap_or(""), first.next().unwrap_or("/"));
    let name = path.split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
    let name = if name.is_empty() { "index.html" } else { name };
    let none = format!("<!doctype html><title>HexaPlay</title><p>This is a HexaPlay server. Connect to port {port} with the HexaPlay app.");
    let (code, body, file) = match SITE.iter().find(|f| f.0 == name) {
        _ if how != "GET" && how != "HEAD" => ("405 Method Not Allowed", &b""[..], "x.txt"),
        Some(f) => ("200 OK", f.1, name),
        None if name == "index.html" => ("200 OK", none.as_bytes(), name),
        None => ("404 Not Found", &b"Not found"[..], "x.txt"),
    };
    let kind = match file.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "png" => "image/png",
        "webmanifest" => "application/manifest+json",
        _ => "text/plain; charset=utf-8",
    };
    let top = format!("HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len());
    if c.write_all(top.as_bytes()).is_ok() && (how == "HEAD" || c.write_all(body).is_ok()) {
        // Waits for the other side to finish, or it could lose the last part.
        let _ = c.shutdown(std::net::Shutdown::Write);
        while c.read(&mut b).is_ok_and(|n| n > 0) && Instant::now() < end + Duration::from_secs(30) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(h: &mut Hub, to: u64) -> Vec<Value> {
        let (a, b): (Vec<_>, Vec<_>) = std::mem::take(&mut h.out).into_iter().partition(|m| m.0 == to);
        h.out = b;
        a.iter().map(|m| serde_json::from_str(&m.1).unwrap()).collect()
    }
    fn say(h: &mut Hub, from: u64, v: Value) {
        h.heard(from, &v.to_string());
    }

    #[test]
    fn a_room_from_start_to_end() {
        let mut h = Hub::default();
        say(&mut h, 1, json!({"t": "make", "name": "Ann", "key": "a"}));
        let room = got(&mut h, 1).pop().unwrap();
        let code = room["code"].as_str().unwrap().to_string();
        say(&mut h, 2, json!({"t": "join", "name": "Ann", "key": "b", "code": code.to_lowercase()}));
        let room = got(&mut h, 2).pop().unwrap();
        assert_eq!((&room["members"][1]["name"], &room["leader"]), (&json!("Ann 2"), &json!(1)));
        // Only the leader starts.
        say(&mut h, 2, json!({"t": "start", "v": {"game": "x"}}));
        assert!(got(&mut h, 2).is_empty());
        say(&mut h, 1, json!({"t": "start", "v": {"game": "x"}}));
        say(&mut h, 2, json!({"t": "do", "round": 1, "v": 5}));
        say(&mut h, 1, json!({"t": "do", "round": 1, "v": 6}));
        say(&mut h, 1, json!({"t": "do", "round": 0, "v": 7}));
        let order = |all: Vec<Value>| all.into_iter().filter(|m| m["t"] == "do").map(|m| m["v"].clone()).collect::<Vec<_>>();
        assert_eq!(order(got(&mut h, 1)), [json!(5), json!(6)]);
        assert_eq!(order(got(&mut h, 2)), [json!(5), json!(6)]);
        // The leader drops out; the other one takes over. Back again, the whole game is there.
        h.gone(1);
        let room = got(&mut h, 2).pop().unwrap();
        assert_eq!((&room["leader"], &room["members"][0]["here"]), (&json!(2), &json!(false)));
        say(&mut h, 3, json!({"t": "join", "name": "Ann", "key": "new", "code": code}));
        let all = got(&mut h, 3);
        assert_eq!(all[0]["you"], 1);
        assert_eq!(all[1]["log"], json!([[2, 5], [1, 6]]));
        say(&mut h, 9, json!({"t": "join", "name": "Bob", "code": "????"}));
        assert_eq!(got(&mut h, 9)[0]["t"], "no");
        for junk in ["", "[]", "{\"t\":5}", "{\"t\":\"do\"}", "{\"t\":\"join\"}"] {
            h.heard(9, junk);
        }
    }

    #[test]
    fn a_full_room() {
        let mut h = Hub::default();
        say(&mut h, 1, json!({"t": "make", "name": "P1", "key": "1"}));
        let code = got(&mut h, 1).pop().unwrap()["code"].clone();
        for i in 2..=PEOPLE as u64 {
            say(&mut h, i, json!({"t": "join", "name": format!("P{i}"), "key": i.to_string(), "code": code}));
        }
        assert_eq!(got(&mut h, 1).pop().unwrap()["members"].as_array().unwrap().len(), PEOPLE);
        say(&mut h, 99, json!({"t": "join", "name": "Late", "key": "z", "code": code}));
        assert_eq!(got(&mut h, 99)[0]["t"], "no");
        // Who starts a game for 32 says a lot at once, and all get it.
        let names: Vec<String> = (0..32).map(|i| format!("{i:->24}")).collect();
        say(&mut h, 1, json!({"t": "start", "v": {"game": "x", "names": names, "seats": (1..33).collect::<Vec<_>>(), "robots": 0}}));
        assert!((1..=PEOPLE as u64).all(|i| got(&mut h, i).iter().any(|m| m["t"] == "start")));
    }
    #[test]
    fn hands_out_the_website_and_can_be_found() {
        let r = Relay::start(0).unwrap();
        let ask = |path: &str| {
            let mut c = TcpStream::connect(("127.0.0.1", r.port)).unwrap();
            write!(c, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut all = vec![];
            c.read_to_end(&mut all).unwrap();
            String::from_utf8_lossy(&all).to_string()
        };
        assert!(ask("/?ABCD").contains("<title>HexaPlay"));
        assert!(ask("/../Cargo.toml").starts_with("HTTP/1.1 404"));
        assert!(find(r.port).is_some());
        // Everything the page loads is there, also from folders.
        if SITE.iter().any(|f| f.0 == "hexaplay.js") {
            assert!(SITE.iter().any(|f| f.0.starts_with("snippets/")) && ask("/hexaplay.js").starts_with("HTTP/1.1 200"));
        }
    }
}
