//! The player's side of the connection to a relay.

use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use serde::Deserialize;
use serde_json::{Value, json};

pub const PORT: u16 = 47800;
/// Relay and players must speak the same language. Raise it when messages or games change.
pub const VERSION: u32 = 10;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Member {
    pub id: u32,
    pub name: String,
    pub play: bool,
    pub here: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Room {
    pub code: String,
    pub you: u32,
    pub leader: u32,
    pub members: Vec<Member>,
}
impl Room {
    pub fn leads(&self) -> bool {
        self.you == self.leader
    }
    pub fn me(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.id == self.you)
    }
}
/// What happened since the last look.
pub enum News {
    /// A game begins, or goes on after coming back: what it is, and all steps so far.
    Start(Value, Vec<(u32, Value)>),
    Stop,
    Do(u32, Value),
    Say(u32, Value),
}

pub struct Net {
    link: Option<(WsSender, WsReceiver)>,
    /// The relay has answered.
    pub open: bool,
    /// The address typed or found, and where others reach the same relay.
    pub addr: String,
    lan: Option<String>,
    pub room: Option<Room>,
    round: u32,
    key: String,
    /// The room to go back to after a break.
    back: Option<Value>,
    retry: Option<f64>,
    tries: u32,
    beat: f64,
    begun: f64,
    pub error: Option<String>,
}

/// The address for the connection. Computers at home have no certificate, servers with a name do.
pub fn address(t: &str) -> Option<String> {
    let t = t.trim().trim_end_matches('/');
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    let (scheme, host) = match t.split_once("://") {
        Some(("http" | "ws", h)) => ("ws", h),
        Some(("https" | "wss", h)) => ("wss", h),
        Some(_) => return None,
        None => {
            let name = t.split(':').next().unwrap_or("");
            let home = t.contains(':') || !name.contains('.') || name.split('.').all(|p| p.parse::<u8>().is_ok()) || name.ends_with(".local");
            (if home { "ws" } else { "wss" }, t)
        }
    };
    let host = host.split(['/', '?']).next().filter(|h| !h.is_empty())?;
    let bare = scheme == "ws" && !host.contains(':') && !t.contains("://");
    Some(if bare { format!("ws://{host}:{PORT}") } else { format!("{scheme}://{host}") })
}

impl Net {
    pub fn new(key: String) -> Net {
        Net { link: None, open: false, addr: String::new(), lan: None, room: None, round: 0, key, back: None, retry: None, tries: 0, beat: 0.0, begun: 0.0, error: None }
    }
    pub fn busy(&self) -> bool {
        self.link.is_some() && !self.open
    }
    /// Lost for a moment, and trying again.
    pub fn lost(&self) -> bool {
        self.back.is_some() && !self.open
    }
    pub fn connect(&mut self, addr: &str, now: f64, wake: impl Fn() + Send + Sync + 'static) {
        self.link = None;
        (self.open, self.error, self.retry, self.begun) = (false, None, None, now);
        self.addr = addr.trim().to_string();
        let Some(url) = address(addr) else {
            self.error = Some("This is not an address. It looks like 192.168.1.20".into());
            return;
        };
        match ewebsock::connect_with_wakeup(url, Options::default(), wake) {
            Ok(l) => self.link = Some(l),
            Err(_) => self.error = Some("Could not connect".into()),
        }
    }
    pub fn close(&mut self) {
        let key = std::mem::take(&mut self.key);
        *self = Net::new(key);
    }
    /// The address for browsers on other devices, with the room.
    pub fn share(&self) -> Option<String> {
        let mut a = address(&self.addr)?;
        if (a.contains("//127.") || a.contains("//localhost")) && let Some(l) = &self.lan {
            a = format!("ws://{l}");
        }
        Some(a.replacen("ws", "http", 1))
    }
    fn send(&mut self, v: Value) {
        if let Some((tx, _)) = &mut self.link {
            tx.send(WsMessage::Text(v.to_string()));
        }
    }
    pub fn make(&mut self, name: &str, play: bool) {
        self.send(json!({"t": "make", "name": name, "key": self.key, "play": play}));
        self.back = Some(json!({"t": "join", "name": name, "key": self.key, "play": play}));
    }
    pub fn join(&mut self, code: &str, name: &str, play: bool) {
        let v = json!({"t": "join", "name": name, "key": self.key, "play": play, "code": code.trim()});
        self.back = Some(v.clone());
        self.send(v);
    }
    pub fn leave(&mut self) {
        self.send(json!({"t": "leave"}));
        (self.room, self.back) = (None, None);
    }
    pub fn play(&mut self, on: bool) {
        self.send(json!({"t": "play", "on": on}));
    }
    pub fn start(&mut self, v: Value) {
        self.send(json!({"t": "start", "v": v}));
    }
    pub fn stop(&mut self) {
        self.send(json!({"t": "stop"}));
    }
    pub fn act(&mut self, v: Value) {
        self.send(json!({"t": "do", "round": self.round, "v": v}));
    }
    pub fn say(&mut self, v: Value) {
        self.send(json!({"t": "say", "round": self.round, "v": v}));
    }

    /// Reads what came in. Connects again by itself after a break.
    pub fn poll(&mut self, now: f64, wake: impl Fn() + Send + Sync + 'static) -> Vec<News> {
        let mut news = vec![];
        let mut broken = self.busy() && now - self.begun > 8.0;
        while let Some(e) = self.link.as_ref().filter(|_| !broken).and_then(|l| l.1.try_recv()) {
            match e {
                WsEvent::Message(WsMessage::Text(t)) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        self.heard(v, &mut news);
                    }
                }
                WsEvent::Error(_) | WsEvent::Closed => broken = true,
                _ => {}
            }
        }
        if broken {
            self.link = None;
            let was = std::mem::take(&mut self.open);
            self.tries = if was { 0 } else { self.tries + 1 };
            if self.back.as_ref().is_some_and(|b| b["code"].is_string()) && self.tries < 20 {
                self.retry = Some(now + 1.5);
            } else {
                (self.room, self.back) = (None, None);
                self.error = Some(if was { "The connection to the server was lost" } else { "The server does not answer. Is it running, and is this device in the same network?" }.into());
            }
        }
        if self.retry.is_some_and(|r| now >= r) {
            let addr = self.addr.clone();
            self.connect(&addr, now, wake);
        }
        if self.open && now - self.beat > 8.0 {
            self.beat = now;
            self.send(json!({"t": "here"}));
        }
        news
    }
    fn heard(&mut self, v: Value, news: &mut Vec<News>) {
        let who = v["who"].as_u64().unwrap_or(0) as u32;
        match v["t"].as_str().unwrap_or("") {
            "hi" => {
                if v["v"] != VERSION {
                    self.close();
                    self.error = Some("The server has another version of HexaPlay. Use the newest one on all devices.".into());
                    return;
                }
                self.lan = v["lan"].as_str().map(String::from);
                (self.open, self.tries) = (true, 0);
                if let Some(b) = self.back.clone() {
                    self.send(b);
                }
            }
            "room" => {
                if let Ok(r) = serde_json::from_value::<Room>(v) {
                    if let Some(b) = &mut self.back {
                        b["code"] = json!(r.code);
                    }
                    self.error = None;
                    self.room = Some(r);
                }
            }
            "no" => {
                self.error = v["why"].as_str().map(String::from);
                if v["gone"] == true {
                    if self.room.take().is_some() {
                        news.push(News::Stop);
                    }
                    self.back = None;
                }
            }
            "start" => {
                self.round = v["round"].as_u64().unwrap_or(0) as u32;
                news.push(News::Start(v["v"].clone(), serde_json::from_value(v["log"].clone()).unwrap_or_default()));
            }
            "stop" => news.push(News::Stop),
            "do" => news.push(News::Do(who, v["v"].clone())),
            "say" => news.push(News::Say(who, v["v"].clone())),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn addresses() {
        let a = |t| address(t).unwrap_or_default();
        assert_eq!(a(" 192.168.1.20 "), "ws://192.168.1.20:47800");
        assert_eq!(a("192.168.1.20:5000"), "ws://192.168.1.20:5000");
        assert_eq!(a("my-pc"), "ws://my-pc:47800");
        assert_eq!(a("play.example.com"), "wss://play.example.com");
        assert_eq!(a("https://a.example.com/?ABCD"), "wss://a.example.com");
        assert_eq!(a("http://10.0.0.2:47800/"), "ws://10.0.0.2:47800");
        assert_eq!(a("ftp://x") + &a("a b") + &a(""), "");
    }
}
