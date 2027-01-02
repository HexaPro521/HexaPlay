//! The window: finding a server, the room, and the frame around a game.

use crate::arena::world::Level;
use crate::art::Art;
use crate::hands::{self, Hands};
use crate::drift::{self, make::{Maker, Out}, tracks::{LEVELS, Level as Way, OwnMap, Pack}};
use crate::games::{self, Cx, Info, Table, bold};
use crate::net::{Net, News};
use crate::rng::Rng;
use crate::rules::small::Dir;
use crate::sound::{Ear, Sfx, Sound};
use crate::theme;
use eframe::egui::{self, Align2, Button, Color32, Event, FontId, Frame, Id, Key, Margin, Modal, Modifiers, Order, Panel, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, vec2};
use hexa_ui::{PLAY, Palette};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub name: String,
    pub server: String,
    pub light: bool,
    pub quiet: bool,
    pub no_music: bool,
    /// Most players in a game, and robots in the 3D games: without a number, as many as a game needs.
    pub most: Option<usize>,
    pub robots: Option<usize>,
    pub level: Level,
    /// The last drift race.
    pub race: drift::Pick,
    /// The own maps for it.
    pub maps: Vec<OwnMap>,
    pub hands: Hands,
}
/// What this device is.
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub tv: bool,
    /// The page came from a relay: its address, and the room in the link.
    pub server: Option<String>,
    pub room: Option<String>,
    /// Look for a server in the home network.
    pub search: bool,
    /// A page from a secure website may only talk to secure servers.
    pub secure: bool,
    /// It can be the server itself. Programs always can, in the browser only the Android app.
    pub serve: bool,
    /// It has a speaker that may be used.
    pub sound: bool,
}

/// How a game was started. The relay only passes it on.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Start {
    game: String,
    seats: Vec<u32>,
    names: Vec<String>,
    seed: u64,
    #[serde(default)]
    robots: Option<usize>,
    #[serde(default)]
    level: Level,
    #[serde(default)]
    race: Option<drift::Pick>,
    #[serde(default)]
    map: Option<Pack>,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    /// The name of the map in the map builder.
    Map,
    Name,
    Server,
    Code,
}

pub struct App {
    pub save: Save,
    pub net: Net,
    pub device: Device,
    write: Option<Box<dyn Fn(&str)>>,
    art: Art,
    /// For the 3D games. The window gives it.
    pub view: Option<crate::arena::render::Renderer>,
    /// Whether the list shows the games without 3D.
    flat: bool,
    rng: Rng,
    code: String,
    game: Option<(Start, Box<dyn Table>)>,
    over_at: Option<f64>,
    steps: usize,
    /// What the arrows have just moved to: a list scrolls there.
    reached: Option<Id>,
    menu: bool,
    sound: Sound,
    ear: Ear,
    /// The window for the number of players and robots.
    counts: bool,
    /// The window for the drift race, with the track it shows.
    racing: bool,
    way: Option<(usize, Way, drift::Line, Option<&'static str>)>,
    /// The map builder.
    maker: Option<Maker>,
    /// A picture of that race for the list.
    photo: egui::TextureHandle,
    /// The field that the letters on the screen write into, for remote controls.
    typing: Option<Field>,
    search: Search,
    qr: Option<(String, qrcodegen::QrCode)>,
    can_back: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub relay: Option<crate::relay::Relay>,
    /// The Android app around this page runs the server.
    #[cfg(target_arch = "wasm32")]
    hosts: bool,
    problem: Option<String>,
}

#[derive(Default)]
struct Search {
    until: f64,
    #[cfg(not(target_arch = "wasm32"))]
    found: Option<std::sync::mpsc::Receiver<Option<String>>>,
}

impl App {
    pub fn new(ctx: &egui::Context, saved: Option<&str>, write: Option<Box<dyn Fn(&str)>>, mut rng: Rng, device: Device) -> App {
        ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(ctx, &PLAY);
        let mut save: Save = saved.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
        save.maps.retain(OwnMap::whole);
        if save.name.trim().is_empty() {
            save.name = if device.tv { "TV".into() } else { format!("Player {}", 10 + rng.below(90)) };
        }
        let key = format!("{:x}{:x}", rng.next(), rng.next());
        let speaker = device.sound;
        App {
            save,
            net: Net::new(key),
            code: device.room.clone().unwrap_or_default(),
            device,
            write,
            art: Art::new(ctx),
            view: None,
            flat: false,
            rng,
            game: None,
            over_at: None,
            steps: 0,
            reached: None,
            menu: false,
            sound: Sound::new(speaker),
            ear: Ear::default(),
            counts: false,
            racing: false,
            way: None,
            maker: None,
            photo: ctx.load_texture("driftrace", egui::ColorImage::from_rgb([252, 150], include_bytes!("../assets/driftrace.rgb")), egui::TextureOptions::LINEAR),
            typing: None,
            search: Search { until: -1.0, ..Default::default() },
            qr: None,
            can_back: false,
            #[cfg(not(target_arch = "wasm32"))]
            relay: None,
            #[cfg(target_arch = "wasm32")]
            hosts: false,
            problem: None,
        }
    }
    /// With what the window draws with.
    pub fn on(mut self, cc: &eframe::CreationContext) -> App {
        self.view = cc.wgpu_render_state.as_ref().map(crate::arena::render::Renderer::new);
        self
    }
    fn sounds(&mut self, ui: &mut Ui) {
        let (mut fx, mut music) = (!self.save.quiet, !self.save.no_music);
        let a = ui.checkbox(&mut fx, "Sounds").changed();
        if ui.checkbox(&mut music, "Music").changed() || a {
            (self.save.quiet, self.save.no_music) = (!fx, !music);
            self.store();
        }
    }
    fn store(&self) {
        if let Some(w) = &self.write {
            w(&serde_json::to_string(&self.save).unwrap_or_default());
        }
    }
    pub fn connect(&mut self, ctx: &egui::Context, addr: &str) {
        let (c, now) = (ctx.clone(), ctx.input(|i| i.time));
        self.problem = None;
        self.search.until = -1.0;
        if self.device.secure && crate::net::address(addr).is_some_and(|a| a.starts_with("ws:")) {
            let to = crate::net::address(addr).unwrap_or_default().replacen("ws", "http", 1);
            self.problem = Some(format!("This website may not talk to a server at home. Open {to} in the browser instead."));
            return;
        }
        self.net.connect(addr, now, move || c.request_repaint());
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn serve(&mut self, ctx: &egui::Context, port: u16) {
        match crate::relay::Relay::start(port) {
            Ok(r) => {
                let to = format!("127.0.0.1:{}", r.port);
                self.relay = Some(r);
                self.connect(ctx, &to);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => self.connect(ctx, &format!("127.0.0.1:{port}")),
            Err(e) => self.problem = Some(format!("The server could not start: {e}")),
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn serve(&mut self, ctx: &egui::Context, port: u16) {
        match crate::web::relay_start(port).as_str() {
            "" => {
                self.hosts = true;
                self.connect(ctx, &format!("127.0.0.1:{port}"));
            }
            "busy" => self.connect(ctx, &format!("127.0.0.1:{port}")),
            e => self.problem = Some(format!("The server could not start: {e}")),
        }
    }
    /// Where others reach the server on this device, and how many devices are connected to it.
    fn hosting(&self) -> Option<(String, usize)> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.relay.as_ref().map(|r| (crate::relay::lan().map_or(String::new(), |ip| format!("http://{ip}:{}", r.port)), r.people()));
        #[cfg(target_arch = "wasm32")]
        {
            // The notification of the app can stop it too.
            let n = if self.hosts { usize::try_from(crate::web::relay_people()).ok()? } else { return None };
            let ip = crate::web::relay_home();
            Some((if ip.is_empty() { ip } else { format!("http://{ip}:{}", crate::net::PORT) }, n))
        }
    }

    /// Looks for a server at home, and connects to the first that answers.
    fn look(&mut self, ctx: &egui::Context, now: f64) {
        if self.search.until < 0.0 || self.net.open || self.net.busy() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let found = {
            let s = &mut self.search;
            let rx = s.found.get_or_insert_with(|| {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || tx.send(crate::relay::find(crate::net::PORT)));
                rx
            });
            match rx.try_recv() {
                Ok(f) => {
                    s.found = None;
                    f
                }
                _ => None,
            }
        };
        #[cfg(target_arch = "wasm32")]
        let found = crate::web::find(crate::net::PORT);
        if let Some(f) = found {
            self.save.server = f.clone();
            self.connect(ctx, &f);
        } else if now > self.search.until {
            self.search.until = -1.0;
        } else {
            ctx.request_repaint_after_secs(0.25);
        }
    }
    fn news(&mut self, all: Vec<News>, now: f64) {
        for n in all {
            match n {
                News::Start(v, log) => {
                    (self.over_at, self.menu, self.counts, self.racing, self.game, self.steps) = (None, false, false, false, None, 0);
                    let Ok(s) = serde_json::from_value::<Start>(v) else { continue };
                    if s.names.len() != s.seats.len() {
                        continue;
                    }
                    let n = s.seats.len();
                    let Some(mut t) = games::make(&s.game, n, s.robots, s.level, s.seed) else { continue };
                    if let Some(p) = s.race.filter(|_| s.game == drift::ID) {
                        t = drift::make(p, s.map.as_ref(), n, s.robots, s.level, s.seed);
                    }
                    log.iter().for_each(|(who, v)| t.apply(s.seats.iter().position(|i| i == who), v, -9.0));
                    self.game = Some((s, t));
                }
                News::Stop => (self.game, self.menu) = (None, false),
                News::Do(who, v) => {
                    self.steps += 1;
                    if let Some((s, t)) = &mut self.game {
                        t.apply(s.seats.iter().position(|i| *i == who), &v, now);
                    }
                }
                News::Say(who, v) => {
                    if let Some((s, t)) = &mut self.game
                        && let Some(i) = s.seats.iter().position(|i| *i == who)
                    {
                        t.heard(i, &v);
                    }
                }
            }
        }
    }
    /// The points in the game on the screen, for tests.
    pub fn playing_points(&self) -> Option<Vec<i32>> {
        self.game.as_ref().and_then(|g| g.1.points())
    }
    pub fn save_level(&self) -> String {
        format!("{:?}", self.save.level)
    }
    /// How many steps this device has seen, for tests.
    pub fn steps(&self) -> usize {
        self.steps
    }
    /// The first car of a drift race, for tests.
    pub fn turned(&self) -> Option<(f32, f32)> {
        self.game.as_ref().and_then(|g| g.1.turned())
    }
    /// The state of the game, for tests.
    pub fn sum(&self) -> u64 {
        self.game.as_ref().map_or(0, |g| g.1.sum())
    }
    pub fn game_over(&self) -> bool {
        self.game.as_ref().is_some_and(|g| g.1.over())
    }
    /// Who would play. More people than places: those are drawn by lot.
    fn begin(&mut self, g: &Info) {
        let Some(r) = &self.net.room else { return };
        let mut who: Vec<_> = r.members.iter().filter(|m| m.play && m.here).cloned().collect();
        let most = self.most().clamp(g.least, g.most);
        if g.most == 2 || who.len() > most {
            self.rng.shuffle(&mut who);
        }
        who.truncate(most);
        // The board games have no robots.
        let robots = self.save.robots.filter(|_| g.most == theme::MOST).map(|r| r.min(theme::MOST - who.len()));
        if who.len() >= g.least {
            let s = Start { game: g.id.into(), seats: who.iter().map(|m| m.id).collect(), names: who.into_iter().map(|m| m.name).collect(), seed: self.rng.next() >> 12, robots, level: self.save.level, race: (g.id == drift::ID).then_some(self.save.race), map: self.save.race.track.checked_sub(LEVELS.len()).filter(|_| g.id == drift::ID).and_then(|i| self.save.maps.get(i)).map(Pack::of) };
            self.net.start(json!(s));
        }
    }
    fn most(&self) -> usize {
        self.save.most.unwrap_or(theme::MOST).clamp(1, theme::MOST)
    }
    /// How many players and robots the next 3D game has.
    fn count(&self) -> (usize, usize) {
        let here = self.net.room.as_ref().map_or(0, |r| r.members.iter().filter(|m| m.play && m.here).count());
        let people = here.min(self.most());
        let robots = self.save.robots.unwrap_or(crate::arena::world::W::robots(people)).min(theme::MOST - people);
        // Nobody can win alone.
        (people, robots.max(2usize.saturating_sub(people)))
    }
    fn counting(&mut self, ui: &mut Ui, p: &Palette) {
        let (people, robots) = self.count();
        let m = Modal::new(Id::unique("counts")).show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            ui.label(RichText::new("Players and robots").font(bold(20.0)));
            // Four buttons around a number; what they add, or nothing.
            let steps = |ui: &mut Ui, what: &str, now: String| {
                let mut add = 0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (n, t) in [(-5, "−5"), (-1, "−1"), (0, ""), (1, "+1"), (5, "+5")] {
                        if n == 0 {
                            ui.add_sized([76.0, 42.0], egui::Label::new(RichText::new(&now).font(bold(20.0)).color(p.accent)));
                            continue;
                        }
                        let b = ui.add_sized([48.0, 42.0], Button::new(t));
                        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{what} {t}")));
                        if b.clicked() {
                            add = n;
                        }
                    }
                });
                add
            };
            ui.label(format!("Players, at the most ({people} ready)"));
            let add = steps(ui, "Players", self.most().to_string());
            if add != 0 {
                self.save.most = Some((self.most() as i32 + add).clamp(1, theme::MOST as i32) as usize);
            }
            ui.label("Robots in the 3D games");
            let add = steps(ui, "Robots", self.save.robots.map_or("auto".into(), |r| r.to_string()));
            if add != 0 {
                // From one or two, a step of five goes to five.
                let to = robots as i32 + add;
                let to = if add.abs() == 5 { (to as f32 / 5.0).round() as i32 * 5 } else { to };
                self.save.robots = Some(to.clamp(0, (theme::MOST - people) as i32) as usize);
            }
            ui.label("How good the robots are");
            for three in Level::ALL.chunks(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for l in three {
                        let b = ui.add_sized([96.0, 40.0], Button::selectable(self.save.level == *l, format!("{l:?}")).frame_when_inactive(true));
                        if b.clicked() {
                            self.save.level = *l;
                        }
                    }
                });
            }
            let (people, robots) = self.count();
            ui.label(RichText::new(format!("The next 3D game: {people} + {robots} = {} of {}", people + robots, theme::MOST)).color(p.dim));
            let mut done = false;
            ui.horizontal(|ui| {
                if ui.add_sized([146.0, 42.0], Button::new("Automatic")).on_hover_text("Everybody plays, and robots fill up to four").clicked() {
                    (self.save.most, self.save.robots) = (None, None);
                }
                let r = hexa_ui::primary_sized(ui, &PLAY, "Done", vec2(146.0, 42.0));
                self.first(&r);
                done = r.clicked();
            });
            done
        });
        if m.inner || m.should_close() {
            self.counts = false;
            self.store();
            ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
        }
    }
    /// Which track, how many laps and what else, before a drift race.
    fn race(&mut self, ui: &mut Ui, p: &Palette) {
        use drift::rules::LAPS;
        let n = LEVELS.len() + self.save.maps.len();
        self.save.race.track = self.save.race.track.min(n - 1);
        let high = ui.ctx().content_rect().height();
        let m = Modal::new(Id::unique("race")).show(ui.ctx(), |ui| {
            ui.set_width(316.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let mut go = None;
            let s = self.save.race;
            ui.label(RichText::new("Drift race").font(bold(20.0)));
            let way = self.way.take().filter(|w| w.0 == s.track).unwrap_or_else(|| {
                let l = drift::way(s.track, &self.save.maps);
                let bad = s.track.checked_sub(LEVELS.len()).and_then(|i| self.save.maps.get(i)).and_then(|m| m.trouble(&drift::rules::Track::new(&l)).1);
                (s.track, l.clone(), drift::line(&l), bad)
            });
            let size = if high < 600.0 { 84.0 } else { 150.0 };
            let (r, _) = ui.allocate_exact_size(vec2(316.0, size), Sense::hover());
            ui.painter().rect_filled(r, 10.0, drift::color_of(way.1.biome).lerp_to_gamma(Color32::BLACK, 0.35));
            let line = way.2.0.iter().map(|q| r.center() + *q * (size - 22.0)).collect();
            ui.painter().add(egui::Shape::closed_line(line, Stroke::new(4.0, Color32::WHITE)));
            ui.label(RichText::new(format!("{}. {}", s.track + 1, way.1.name)).font(bold(17.0)).color(p.accent));
            let fine = way.3.is_none();
            ui.label(RichText::new(way.3.map_or_else(|| drift::about(&way.1, way.2.1), |t| t.into())).color(if fine { p.dim } else { p.error }));
            self.way = Some(way);
            let s = &mut self.save.race;
            ui.horizontal(|ui| {
                if ui.add_sized([100.0, 40.0], Button::new("Previous")).clicked() {
                    s.track = (s.track + n - 1) % n;
                }
                if ui.add_sized([100.0, 40.0], Button::new("Next")).clicked() {
                    s.track = (s.track + 1) % n;
                }
                if ui.add_sized([100.0, 40.0], Button::new("Any track")).clicked() {
                    s.track = (s.track + 1 + self.rng.below(LEVELS.len() - 1)) % LEVELS.len();
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized([100.0, 40.0], egui::Label::new(RichText::new(format!("{} lap{}", s.laps, if s.laps == 1 { "" } else { "s" })).font(bold(16.0))));
                if ui.add_sized([100.0, 40.0], Button::new("Fewer laps")).clicked() {
                    s.laps = (s.laps - 1).max(1);
                }
                if ui.add_sized([100.0, 40.0], Button::new("More laps")).clicked() {
                    s.laps = (s.laps + 1).min(LAPS);
                }
            });
            let crash = s.crash;
            let all: [(&str, &mut bool); 8] = [("Drifting", &mut s.drift), ("Boost strips", &mut s.pads), ("Obstacles", &mut s.things), ("Crashes", &mut s.crash), ("Crash = out", &mut s.once), ("Only slide", &mut s.slide), ("Rain", &mut s.rain), ("Other way", &mut s.back)];
            ui.spacing_mut().item_spacing.y = 6.0;
            egui::Grid::new("race options").spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                for (i, (name, on)) in all.into_iter().enumerate() {
                    // Two of them say what a crash does.
                    let can = crash || !(4..6).contains(&i);
                    let b = Button::selectable(*on && can, name).frame_when_inactive(true);
                    if ui.add_enabled_ui(can, |ui| ui.add_sized([100.0, 36.0], b)).inner.clicked() {
                        *on = !*on;
                    }
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                let maps = &mut self.save.maps;
                if ui.add_enabled_ui(maps.len() < 50, |ui| ui.add_sized([154.0, 36.0], Button::new("New map"))).inner.clicked() {
                    let id = maps.iter().map(|m| m.id).max().unwrap_or(0) + 1;
                    maps.push(OwnMap { id, name: format!("My track {id}"), ..OwnMap::default() });
                    self.save.race.track = n;
                    self.maker = Some(Maker::new(id));
                }
                let own = self.save.race.track.checked_sub(LEVELS.len()).and_then(|i| self.save.maps.get(i)).map(|m| m.id);
                if ui.add_enabled_ui(own.is_some(), |ui| ui.add_sized([154.0, 36.0], Button::new("Change map"))).inner.clicked() && let Some(id) = own {
                    self.maker = Some(Maker::new(id));
                }
            });
            ui.horizontal(|ui| {
                let r = ui.add_enabled_ui(fine, |ui| hexa_ui::primary_sized(ui, &PLAY, "Start", vec2(208.0, 42.0))).inner;
                self.first(&r);
                if r.clicked() && fine {
                    go = Some(true);
                }
                if ui.add_sized([100.0, 42.0], Button::new("Back")).clicked() {
                    go = Some(false);
                }
            });
            go
        });
        let go = if m.should_close() || self.maker.is_some() { Some(false) } else { m.inner };
        if self.maker.is_some() {
            self.way = None;
        }
        if let Some(go) = go {
            self.racing = false;
            self.store();
            ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            if go && let Some(g) = games::info(drift::ID) {
                self.begin(g);
            }
        }
    }
    /// The map builder, in place of the room.
    fn making(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(mut maker) = self.maker.take() else { return };
        let mut maps = std::mem::take(&mut self.save.maps);
        let out = maker.show(ui, p, &mut maps, self.device.tv, &|r| self.first(r));
        self.save.maps = maps;
        let left = std::mem::take(&mut maker.esc);
        match out {
            Out::Drive | Out::Leave => {}
            _ if left => {}
            Out::Name => {
                (self.typing, self.maker) = (Some(Field::Map), Some(maker));
                return;
            }
            Out::Stay => {
                self.maker = Some(maker);
                return;
            }
        }
        let all = LEVELS.len() + self.save.maps.len();
        self.save.race.track = self.save.maps.iter().position(|m| m.id == maker.id).map_or(self.save.race.track.min(all - 1), |i| LEVELS.len() + i);
        self.way = None;
        self.store();
        ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
        if out != Out::Drive {
            self.racing = true;
        } else if let Some(g) = games::info(drift::ID) {
            self.begin(g);
        }
    }
    /// With a remote control, or once an arrow key is used, something has to be chosen first.
    fn first(&self, r: &Response) {
        let arrow = r.ctx.input(|i| [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight].iter().any(|k| i.key_pressed(*k)));
        // Under a popup nothing gets chosen, or the arrows would never reach the popup.
        let under = (self.menu || self.counts || self.racing || r.ctx.memory(|m| m.top_modal_layer().is_some())) && r.layer_id.order == Order::Background;
        if (self.device.tv || arrow) && !under && unchosen(r) {
            r.request_focus();
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let chosen = ctx.memory(|m| m.focused());
        if ctx.cumulative_pass_nr() < 2 && !self.net.open && !self.net.busy() && self.search.until < 0.0 {
            if let Some(s) = self.device.server.clone() {
                self.connect(&ctx, &s);
            } else if self.device.search {
                self.search.until = now + 4.0;
            }
        }
        let moving = !crate::motion::reduced();
        if (ctx.global_style().animation_time > 0.0) != moving {
            hexa_ui::motion(&ctx, moving);
        }
        ctx.set_theme(if self.save.light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
        if self.device.tv || ctx.input(|i| i.any_touches()) || hexa_ui::narrow(&ctx) {
            hexa_ui::touch(&ctx, true);
        }
        let c = ctx.clone();
        let was = self.net.open;
        let news = self.net.poll(now, move || c.request_repaint());
        self.news(news, now);
        if self.net.open && !was {
            self.save.server = if self.net.addr.starts_with("127.") { String::new() } else { self.net.addr.clone() };
            self.store();
            // A link with a room in it leads straight there.
            if self.net.room.is_none() && self.device.room.take().is_some() {
                self.net.join(&self.code, &self.save.name, !self.device.tv);
            }
        }
        if self.net.room.is_none() {
            self.game = None;
        }
        if self.game.is_none() {
            hands::want(false);
        }
        self.look(&ctx, now);
        if self.net.open || self.net.busy() || self.net.lost() {
            ctx.request_repaint_after_secs(1.0);
        }

        let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if !cfg!(target_arch = "wasm32") && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        let modal = ctx.memory(|m| m.top_modal_layer().is_some());
        if !modal && self.net.room.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            match &mut self.maker {
                Some(m) => m.esc = true,
                None => self.menu = true,
            }
        }
        // Who no longer leads the room, or plays, keeps the map for later.
        if self.maker.is_some() && (self.game.is_some() || !self.net.room.as_ref().is_some_and(|r| r.leads())) {
            self.maker = None;
            self.store();
        }
        let back = self.net.room.is_some() || modal || self.typing.is_some();
        if back != self.can_back {
            self.can_back = back;
            #[cfg(target_arch = "wasm32")]
            crate::web::can_back(back);
        }

        let p = Palette::new(&PLAY, ctx.global_style().visuals.dark_mode);
        if !full {
            hexa_ui::strip(ui, &PLAY);
        }
        let more = if self.device.tv { 14 } else { 0 };
        let frame = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x + more, y + more)).fill(p.bg);
        if self.net.room.is_none() {
            egui::CentralPanel::default().frame(frame(16, 12)).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.home(ui, &p)));
        } else if self.maker.is_some() {
            egui::CentralPanel::default().frame(frame(16, 10)).show(ui, |ui| self.making(ui, &p));
        } else if self.game.is_none() {
            egui::CentralPanel::default().frame(frame(16, 12)).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.room(ui, &p)));
        } else {
            self.table(ui, &p, now, moving);
        }
        if self.menu {
            self.menu(ui);
        }
        self.counts &= self.game.is_none() && self.net.room.as_ref().is_some_and(|r| r.leads());
        if self.counts {
            self.counting(ui, &p);
        }
        self.racing &= self.game.is_none() && self.net.room.as_ref().is_some_and(|r| r.leads());
        if self.racing {
            self.race(ui, &p);
        }
        if self.typing.is_some() {
            self.letters(ui, &p);
        }
        self.reached = if self.maker.as_ref().is_some_and(|m| m.holds) { None } else { steer(&ctx, chosen) };
        // What was heard in the game, and a click for every button.
        let mut ear = std::mem::take(&mut self.ear);
        if ctx.output(|o| o.events.iter().any(|e| matches!(e, egui::output::OutputEvent::Clicked(_)))) {
            ear.play(Sfx::Click, 0.8, 1.0);
        }
        (self.sound.fx, self.sound.music) = (!self.save.quiet, !self.save.no_music);
        self.sound.hear(ear);
        // Seen from a sofa, it has to be plain what is chosen.
        if self.device.tv && let Some(f) = ctx.memory(|m| m.focused()) && let Some(r) = ctx.read_response(f) {
            ctx.debug_painter().rect_stroke(r.rect.expand(3.0), 8.0, Stroke::new(3.0, p.accent), StrokeKind::Outside);
        }
    }

    // Before a room ----------------------------------------------------------------------

    fn input(&mut self, ui: &mut Ui, f: Field, hint: &str, width: f32) -> Response {
        let tv = self.device.tv;
        let raised = Palette::new(&PLAY, ui.visuals().dark_mode).raised;
        let t = match f {
            Field::Name => &mut self.save.name,
            Field::Server => &mut self.save.server,
            Field::Code => &mut self.code,
            // The map builder has its own.
            Field::Map => return ui.label(""),
        };
        if tv {
            let r = ui.add_sized([width, 40.0], if t.is_empty() { Button::new(RichText::new("Press to type").weak()) } else { Button::new(t.as_str()) });
            if r.clicked() {
                self.typing = Some(f);
                ui.memory_mut(|m| m.surrender_focus(r.id));
            }
            return r;
        }
        let r = ui.add_sized([width, 32.0], TextEdit::singleline(t).hint_text(hint).char_limit(if f == Field::Server { 120 } else { 16 }).align(egui::Align2::LEFT_CENTER).background_color(raised));
        r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, hint));
        if f == Field::Code && r.changed() {
            self.code = self.code.trim().to_uppercase();
        }
        if r.lost_focus() {
            self.store();
        }
        r
    }
    fn home(&mut self, ui: &mut Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        let w = ui.available_width().min(460.0);
        let left = (ui.available_width() - w) / 2.0;
        ui.horizontal_top(|ui| {
            ui.add_space(left);
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(if hexa_ui::narrow(&ctx) || self.device.tv { 6.0 } else { 40.0 });
                ui.label(RichText::new("HexaPlay").font(bold(30.0)));
                ui.label(RichText::new("Games together, each on their own screen").color(p.dim));
                ui.add_space(16.0);
                ui.label("Your name");
                self.input(ui, Field::Name, "Your name", w);
                ui.add_space(16.0);
                // Each has names of its own, or a chosen button would stay chosen as another one.
                let open = self.net.open;
                ui.push_id(open, |ui| if open { self.lobby(ui, w) } else { self.server(ui, p, w) });
                if let Some(e) = self.problem.as_ref().or(self.net.error.as_ref()) {
                    ui.add_space(12.0);
                    ui.label(RichText::new(e).color(ui.visuals().warn_fg_color));
                }
                self.serving(ui, p);
                ui.add_space(16.0);
                if ui.checkbox(&mut self.save.light, "Light colours").changed() {
                    self.store();
                }
                if self.device.sound {
                    self.sounds(ui);
                }
            });
        });
    }
    fn serving(&self, ui: &mut Ui, p: &Palette) {
        if let Some((to, people)) = self.hosting() {
            ui.add_space(16.0);
            ui.label(RichText::new(format!("This device is the server, for {} at the moment. Keep HexaPlay open.", match people { 1 => "one device".into(), n => format!("{n} devices") })).color(p.dim));
            if to.is_empty() {
                ui.label("It is not in a network, so nobody else can connect. Join a Wi-Fi, or turn on this phone's hotspot.");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Others in your network open");
                ui.label(RichText::new(to).font(bold(15.0)).color(p.accent));
                ui.label("in a browser, or start HexaPlay.");
            });
        }
    }
    fn lobby(&mut self, ui: &mut Ui, w: f32) {
        let make = ui.vertical_centered(|ui| hexa_ui::primary_sized(ui, &PLAY, "New room", vec2(w, 46.0))).inner;
        self.first(&make);
        if make.clicked() {
            self.net.make(&self.save.name, !self.device.tv);
        }
        ui.add_space(12.0);
        ui.label("Or join one with its four letters");
        ui.horizontal(|ui| {
            let r = self.input(ui, Field::Code, "Room", w - 108.0);
            let go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if (ui.add_sized([100.0, if self.device.tv { 40.0 } else { 32.0 }], Button::new("Join")).clicked() || go) && !self.code.is_empty() {
                self.net.join(&self.code, &self.save.name, !self.device.tv);
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.weak(format!("Connected to {}", self.net.addr));
            if ui.button("Disconnect").clicked() {
                self.net.close();
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.relay = None;
                }
                #[cfg(target_arch = "wasm32")]
                if std::mem::take(&mut self.hosts) {
                    crate::web::relay_stop();
                }
            }
        });
    }
    fn server(&mut self, ui: &mut Ui, p: &Palette, w: f32) {
        let ctx = ui.ctx().clone();
        if self.device.serve {
            let r = ui.vertical_centered(|ui| hexa_ui::primary_sized(ui, &PLAY, "Be the server", vec2(w, 46.0))).inner;
            self.first(&r);
            if r.clicked() {
                self.serve(&ctx, crate::net::PORT);
            }
            ui.label(RichText::new(if cfg!(windows) {
                "One device is the server, the others connect to it. Windows may ask whether to allow this: choose private networks."
            } else {
                "One device is the server, the others connect to it: a computer, a phone or a TV."
            }).small().color(p.dim));
            ui.add_space(16.0);
        } else {
            ui.label(RichText::new("One device runs the HexaPlay app and chooses \"Be the server\". Its address is shown there.").color(p.dim));
            ui.add_space(8.0);
        }
        ui.label("Address of the server");
        ui.horizontal(|ui| {
            let r = self.input(ui, Field::Server, "192.168.1.20", w - 108.0);
            let go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let b = ui.add_sized([100.0, if self.device.tv { 40.0 } else { 32.0 }], Button::new("Connect"));
            self.first(&b);
            if (b.clicked() || go) && !self.save.server.trim().is_empty() {
                let to = self.save.server.clone();
                self.connect(&ctx, &to);
            }
        });
        // Below the buttons, so that they do not move when it goes away.
        if self.net.busy() || self.search.until > 0.0 {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if self.net.busy() { "Connecting…" } else { "Looking for a server in your network…" });
            });
        }
        if self.device.search && self.search.until < 0.0 && !self.net.busy() && ui.button("Search the network again").clicked() {
            self.search.until = ctx.input(|i| i.time) + 4.0;
        }
    }
    /// Letters to choose with the arrows of a remote control.
    fn letters(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(f) = self.typing else { return };
        let id = self.maker.as_ref().map(|m| m.id);
        let keys = if f == Field::Server { "1234567890.:-/abcdefghijklmnopqrstuvwxyz" } else if f == Field::Code { "ABCDEFGHIJKLMNOPQRSTUVWXYZ" } else { "ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789" };
        let mut done = false;
        let m = Modal::new(Id::unique("letters")).show(ui.ctx(), |ui| {
            let t = match f {
                Field::Name => &mut self.save.name,
                Field::Server => &mut self.save.server,
                Field::Code => &mut self.code,
                Field::Map => match self.save.maps.iter_mut().find(|m| Some(m.id) == id) {
                    Some(m) => &mut m.name,
                    None => return done = true,
                },
            };
            ui.label(RichText::new(if t.is_empty() { " " } else { t.as_str() }).font(bold(22.0)).color(p.accent));
            for (r, row) in keys.chars().collect::<Vec<_>>().chunks(10).enumerate() {
                ui.horizontal(|ui| {
                    for (i, c) in row.iter().enumerate() {
                        let b = ui.add_sized([38.0, 38.0], Button::new(if *c == ' ' { "_".into() } else { c.to_string() }));
                        if r + i == 0 && unchosen(&b) {
                            b.request_focus();
                        }
                        if b.clicked() && t.chars().count() < if f == Field::Server { 120 } else { 16 } {
                            t.push(*c);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.add_sized([120.0, 38.0], Button::new("Delete")).clicked() {
                    t.pop();
                }
                done = ui.add_sized([120.0, 38.0], Button::new("Done")).clicked();
            });
        });
        if done || m.should_close() {
            self.typing = None;
            ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            self.store();
        }
    }

    // The room ---------------------------------------------------------------------------

    fn room(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(room) = self.net.room.clone() else { return };
        let all = ui.available_width();
        let wide = all > 720.0;
        let share = self.net.share();
        let link = share.as_ref().map(|s| format!("{s}/?{}", room.code));
        let side = |app: &mut App, ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Room").color(p.dim));
                    ui.label(RichText::new(&room.code).font(bold(44.0)).color(p.accent));
                });
                if !wide {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui.button("Leave").clicked() {
                            app.net.leave();
                        }
                    });
                }
            });
            if let Some(s) = &share {
                ui.label(RichText::new(format!("Join with HexaPlay, or open {s} in a browser")).color(p.dim));
            }
            if wide && let Some(l) = &link {
                app.code_picture(ui, l);
            }
            ui.add_space(10.0);
            for m in &room.members {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 20.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 5.0, if m.here { p.accent } else { p.dim.gamma_multiply(0.4) });
                    ui.label(RichText::new(&m.name).font(if m.id == room.you { bold(15.0) } else { FontId::proportional(15.0) }));
                    let what = match (m.here, m.play, m.id == room.leader) { (false, ..) => "away", (_, false, true) => "watches, chooses the game", (_, false, _) => "watches", (.., true) => "chooses the game", _ => "" };
                    ui.weak(what);
                });
            }
            let mut plays = room.me().is_none_or(|m| m.play);
            let check = ui.checkbox(&mut plays, "I play").on_hover_text("Without this, this screen only shows the game");
            if !room.members.iter().any(|m| m.play && m.here) {
                app.first(&check);
            }
            if app.reached == Some(check.id) {
                check.scroll_to_me(Some(egui::Align::Center));
            }
            if check.changed() {
                app.net.play(plays);
            }
            if wide {
                let r = ui.button("Leave the room");
                if app.reached == Some(r.id) {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
                if r.clicked() {
                    app.net.leave();
                }
            }
        };
        let tiles = |app: &mut App, ui: &mut Ui| {
            let ready = room.members.iter().filter(|m| m.play && m.here).count();
            let lead = room.members.iter().find(|m| m.id == room.leader).map_or("", |m| &m.name);
            ui.label(RichText::new(if room.leads() { "Choose a game".into() } else { format!("{lead} chooses a game") }).font(bold(20.0)));
            ui.label(RichText::new(match ready { 0 => "Nobody plays yet".into(), 1 => "One player so far. Robots join in the 3D games.".into(), n => format!("{n} players") }).color(p.dim));
            ui.add_space(8.0);
            hexa_ui::swipe(ui, "kinds", |ui| {
                let high = if app.device.tv { 44.0 } else { 36.0 };
                let on = room.leads() && ready > 0;
                ui.add_enabled_ui(on, |ui| {
                    for g in &games::PARTIES {
                        let r = if g.id == "party5" { hexa_ui::primary_sized(ui, &PLAY, g.name, vec2(172.0, high)) } else { ui.add_sized([172.0, high], Button::new(g.name)) };
                        if on && g.id == "party5" {
                            app.first(&r);
                        }
                        if r.on_hover_text("Different 3D games in a row, with a ranking").clicked() {
                            app.begin(g);
                        }
                    }
                    if ui.add_sized([110.0, high], Button::new("By lot")).on_hover_text("One 3D game").clicked() {
                        let k = app.rng.below(games::all().len() - games::FLAT.len());
                        if games::all()[k].id == drift::ID {
                            app.save.race.track = app.rng.below(LEVELS.len());
                        }
                        app.begin(&games::all()[k]);
                    }
                });
            });
            ui.add_space(6.0);
            if room.leads() {
                let (a, b) = app.count();
                let t = format!("{a} player{} + {b} robot{}: change", if a == 1 { "" } else { "s" }, if b == 1 { "" } else { "s" });
                let t = t.replace(": change", &format!(" ({}): change", format!("{:?}", app.save.level).to_lowercase()));
                let r = ui.add_sized([300.0, 34.0], Button::new(t)).on_hover_text("How many play in the 3D games, up to 32");
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Players and robots"));
                if r.clicked() {
                    app.counts = true;
                }
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                let n = games::FLAT.len();
                for (flat, name) in [(false, format!("3D games ({})", games::all().len() - n)), (true, format!("Board and puzzle ({n})"))] {
                    let b = Button::new(RichText::new(name).font(if app.flat == flat { bold(14.0) } else { FontId::proportional(14.0) })).selected(app.flat == flat);
                    if ui.add_sized([150.0, 34.0], b).clicked() {
                        app.flat = flat;
                    }
                }
            });
            ui.add_space(6.0);
            let split = games::all().len() - games::FLAT.len();
            let shown = if app.flat { &games::all()[split..] } else { &games::all()[..split] };
            let mut drawn = false;
            let cols = if ui.available_width() > 640.0 { 3 } else { 2 };
            let w = (ui.available_width() - 10.0 * (cols - 1) as f32) / cols as f32;
            egui::Grid::new(("games", app.flat)).spacing(vec2(10.0, 10.0)).show(ui, |ui| {
                for (i, g) in shown.iter().enumerate() {
                    let on = room.leads() && ready >= g.least;
                    let r = tile(ui, p, &app.art, g, vec2(w, 168.0), on, if g.id == drift::ID { Some(Some(app.photo.id())) } else { app.view.as_ref().filter(|_| !app.flat).map(|v| v.have(1 + i)) });
                    // Pictures are made when they are first seen, one at a time.
                    if !app.flat && !drawn && ui.is_rect_visible(r.rect) && let Some(v) = &mut app.view && v.have(1 + i).is_none() && let Some(m) = crate::arena::find(g.id) {
                        drawn = true;
                        crate::arena::thumb(v, 1 + i, m);
                        ui.ctx().request_repaint();
                    }
                    if app.reached == Some(r.id) || r.gained_focus() {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    if on && r.clicked() {
                        ui.memory_mut(|m| m.surrender_focus(r.id));
                        if g.id == drift::ID { app.racing = true } else { app.begin(g) }
                    }
                    if i % cols == cols - 1 {
                        ui.end_row();
                    }
                }
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    side(self, ui);
                });
                ui.add_space(20.0);
                ui.vertical(|ui| tiles(self, ui));
            });
        } else {
            side(self, ui);
            ui.add_space(14.0);
            tiles(self, ui);
        }
    }
    /// The link as a picture for the camera of a phone.
    fn code_picture(&mut self, ui: &mut Ui, link: &str) {
        if self.qr.as_ref().is_none_or(|q| q.0 != link) {
            self.qr = qrcodegen::QrCode::encode_text(link, qrcodegen::QrCodeEcc::Medium).ok().map(|q| (link.into(), q));
        }
        let Some((_, q)) = &self.qr else { return };
        let n = q.size() + 6;
        let c = (170.0 / n as f32 * ui.pixels_per_point()).floor().max(1.0) / ui.pixels_per_point();
        let (r, resp) = ui.allocate_exact_size(vec2(c, c) * n as f32, Sense::hover());
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Code for the camera: {link}")));
        ui.painter().rect_filled(r, 6.0, Color32::WHITE);
        for y in 0..q.size() {
            for x in 0..q.size() {
                if q.get_module(x, y) {
                    ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(x as f32 + 3.0, y as f32 + 3.0) * c, vec2(c, c)), 0.0, Color32::BLACK);
                }
            }
        }
        ui.label(RichText::new("Point the camera of a phone here").small());
    }

    // The game ---------------------------------------------------------------------------

    fn table(&mut self, ui: &mut Ui, p: &Palette, now: f64, moving: bool) {
        let (Some(room), Some((start, mut table))) = (self.net.room.clone(), self.game.take()) else { return };
        let info = games::info(&start.game);
        let seat = start.seats.iter().position(|s| *s == room.you);
        let here: Vec<bool> = start.seats.iter().map(|s| room.members.iter().any(|m| m.id == *s && m.here)).collect();
        let over = table.over();
        if over {
            self.over_at.get_or_insert(now);
        }
        let small = hexa_ui::narrow(ui.ctx());
        let mut again = false;
        let mut other = false;
        Panel::top("top").frame(Frame::new().inner_margin(Margin::symmetric(12, 8)).fill(p.panel)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if !self.device.tv && ui.button("Menu").on_hover_text("Esc").clicked() {
                    self.menu = true;
                }
                if !small {
                    ui.heading(info.map_or("", |i| i.name));
                    ui.add_space(8.0);
                }
                hexa_ui::swipe(ui, "seats", |ui| {
                    let points = table.points();
                    for (i, n) in start.names.iter().enumerate() {
                        let t = match &points { Some(v) => format!("{n}  {}", v[i]), None => n.clone() };
                        let font = if Some(i) == seat { bold(14.0) } else { FontId::proportional(14.0) };
                        let g = ui.painter().layout_no_wrap(t, font, if here[i] { p.text } else { p.dim.gamma_multiply(0.6) });
                        let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 28.0), Sense::hover());
                        ui.painter().rect_filled(r, 14.0, p.raised);
                        if table.turn() == Some(i) {
                            ui.painter().rect_stroke(r, 14.0, Stroke::new(2.0, theme::SEATS[i]), StrokeKind::Inside);
                        }
                        let chess = start.game == "chess";
                        let dot = if chess { [theme::PIECE_LIGHT, theme::PIECE_DARK][i] } else { theme::SEATS[i] };
                        ui.painter().circle(r.left_center() + vec2(15.0, 0.0), 6.0, dot, Stroke::new(if chess { 1.0 } else { 0.0 }, p.dim));
                        ui.painter().galley(Pos2::new(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, p.text);
                    }
                });
            });
        });
        let (act, say, ear, hands) = egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin::symmetric(12, 6)).fill(p.bg))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let line = if self.net.lost() { "The connection is gone. Trying again…".into() } else { table.line(&start.names, seat) };
                    ui.label(RichText::new(line).font(if over { bold(20.0) } else { FontId::proportional(15.0) }));
                });
                if over {
                    let w = if room.leads() { 268.0 } else { 0.0 };
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                        if room.leads() {
                            let a = hexa_ui::primary_sized(ui, &PLAY, "Play again", vec2(130.0, 36.0));
                            // Not at once: somebody may still be pressing keys of the game.
                            if self.over_at.is_some_and(|t| now - t > 1.2) {
                                self.first(&a);
                                again = a.clicked();
                            } else {
                                ui.ctx().request_repaint_after_secs(0.2);
                            }
                            other = ui.add_sized([130.0, 36.0], Button::new("Other game")).clicked();
                        }
                    });
                    if !room.leads() {
                        let lead = room.members.iter().find(|m| m.id == room.leader).map_or("", |m| &m.name);
                        ui.vertical_centered(|ui| ui.weak(format!("{lead} chooses what comes next")));
                    }
                } else if !small && let Some(i) = info {
                    ui.vertical_centered(|ui| ui.label(RichText::new(if seat.is_some() { i.how } else { "You are watching" }).small().color(p.dim)));
                }
                ui.add_space(4.0);
                let can = !self.menu && !self.net.lost();
                let mut cx = Cx { p: *p, art: &self.art, view: self.view.as_mut(), now, moving, tv: self.device.tv, seat: seat.filter(|_| can), names: &start.names, here: &here, leads: room.leads() && self.net.open, act: vec![], say: vec![], hands: self.save.hands, ear: Default::default() };
                table.show(ui, &mut cx);
                (cx.act, cx.say, cx.ear, cx.hands)
            })
            .inner;
        self.ear = ear;
        if hands != self.save.hands {
            self.save.hands = hands;
            self.store();
        }
        hands::want(hands.tilt && !over && seat.is_some() && start.game == drift::ID);
        // The board games: every move, and the end.
        if info.is_some_and(|i| i.most != theme::MOST) {
            if over && self.over_at == Some(now) {
                let lost = seat.is_some_and(|i| !table.line(&start.names, Some(i)).contains("You win"));
                self.ear.play(if lost { Sfx::End } else { Sfx::Win }, 0.8, 1.0);
            } else if !act.is_empty() {
                self.ear.play(Sfx::Click, 0.8, 0.8);
            }
        }
        act.into_iter().for_each(|v: Value| self.net.act(v));
        say.into_iter().for_each(|v| self.net.say(v));
        self.game = Some((start, table));
        if other {
            self.net.stop();
        }
        if again && let Some(i) = info {
            ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            self.begin(i);
        }
    }
    fn menu(&mut self, ui: &mut Ui) {
        let leads = self.net.room.as_ref().is_some_and(|r| r.leads());
        let game = self.game.is_some();
        let m = Modal::new(Id::unique("menu")).show(ui.ctx(), |ui| {
            ui.set_width(220.0);
            let size = [220.0, 42.0];
            let on = ui.add_sized(size, Button::new(if game { "Go on" } else { "Stay" }));
            self.first(&on);
            let mut close = on.clicked();
            if game && leads && ui.add_sized(size, Button::new("Other game")).clicked() {
                self.net.stop();
                close = true;
            }
            if ui.add_sized(size, Button::new("Leave the room")).clicked() {
                self.net.leave();
                close = true;
            }
            if self.game.as_ref().is_some_and(|g| g.0.game == drift::ID) && !self.device.tv && hands::offered(ui.ctx().input(|i| i.has_touch_screen())) {
                ui.checkbox(&mut self.save.hands.tilt, "Turn the phone to steer");
                ui.checkbox(&mut self.save.hands.gas, "Gas button");
            }
            if self.device.sound {
                self.sounds(ui);
            }
            close
        });
        if m.inner || m.should_close() {
            self.menu = false;
            ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
        }
    }
}

/// Whether the first choice of a window should be taken: nothing is chosen, or only something under the window.
pub fn unchosen(r: &Response) -> bool {
    let Some(f) = r.ctx.memory(|m| m.focused()) else { return true };
    let under = r.ctx.read_response(f).is_some_and(|o| o.layer_id != r.layer_id && o.layer_id.order == Order::Background);
    under && r.layer_id.order != Order::Background
}
/// The next one in a direction.
pub fn toward<T>(from: Rect, d: Dir, all: impl Iterator<Item = (T, Rect)>) -> Option<T> {
    // Turned so that "down" is where to go: how far, and how far to the side.
    let turned = |r: Rect| match d {
        Dir::Down => (r.y_range(), r.x_range()),
        Dir::Up => (egui::Rangef::new(-r.max.y, -r.min.y), r.x_range()),
        Dir::Right => (r.x_range(), r.y_range()),
        Dir::Left => (egui::Rangef::new(-r.max.x, -r.min.x), r.y_range()),
    };
    let (go, side) = turned(from);
    let level = matches!(d, Dir::Left | Dir::Right);
    let next = all.filter_map(|(t, r)| {
        let (g, s) = turned(r);
        if g.min < go.center() || g.center() <= go.center() {
            return None;
        }
        let far = (g.min - go.max).max(0.0);
        let off = (s.min - side.max).max(side.min - s.max).max(0.0);
        // Left and right stay in their row, more or less.
        (!level || off <= 40.0 + far).then_some((far + off * 2.0 + (s.center() - side.center()).abs() * 0.05, t))
    });
    next.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
}
/// Moves to the next button with the arrow keys. egui does that by itself, but it also goes to buttons under a popup,
/// sees nothing that lies too far to the side, and takes one step when two keys come at once.
fn steer(ctx: &egui::Context, before: Option<Id>) -> Option<Id> {
    if ctx.text_edit_focused() {
        return None;
    }
    let keys: Vec<Key> = ctx.input(|i| i.events.iter().filter_map(|e| match e { Event::Key { key, pressed: true, modifiers, .. } if !modifiers.any() => Some(*key), _ => None }).collect());
    let keys: Vec<Key> = keys.into_iter().filter(|k| matches!(k, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown)).collect();
    if keys.is_empty() {
        return None;
    }
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    // Chosen just now, because of this very key.
    let from = ctx.memory(|m| m.focused()).filter(|f| before == Some(*f))?;
    let layer = ctx.read_response(from)?.layer_id;
    let all: Vec<(Id, Rect)> = ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).filter(|w| w.enabled && w.sense.is_focusable() && w.sense.senses_click()).map(|w| (w.id, w.rect)).collect());
    let mut at = from;
    for k in keys {
        let Some(r) = all.iter().find(|w| w.0 == at).map(|w| w.1) else { break };
        let d = match k { Key::ArrowLeft => Dir::Left, Key::ArrowRight => Dir::Right, Key::ArrowUp => Dir::Up, _ => Dir::Down };
        at = toward(r, d, all.iter().copied().filter(|w| w.0 != at)).unwrap_or(at);
    }
    if at != from {
        ctx.memory_mut(|m| m.request_focus(at));
        ctx.request_repaint();
    }
    (at != from).then_some(at)
}

/// A game in the list, with a small picture.
fn tile(ui: &mut Ui, p: &Palette, art: &Art, g: &Info, size: egui::Vec2, on: bool, three: Option<Option<egui::TextureId>>) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, g.name));
    let paint = ui.painter();
    let lit = on && (resp.hovered() || resp.has_focus());
    paint.rect_filled(r, 10.0, if lit { p.hover } else { p.raised });
    if resp.has_focus() {
        paint.rect_stroke(r, 10.0, Stroke::new(3.0, p.accent), StrokeKind::Inside);
    }
    let fade = if on { 1.0 } else { 0.4 };
    let q = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 46.0), vec2(64.0, 64.0));
    let seat = |i: usize| theme::SEATS[i].gamma_multiply(fade);
    let cell = |x: f32, y: f32, n: f32| Rect::from_min_size(q.min + vec2(x, y) * (64.0 / n), vec2(64.0, 64.0) / n).shrink(1.5);
    if let Some(id) = three {
        // The picture goes from side to side.
        let q = Rect::from_min_size(r.min, vec2(r.width(), 92.0));
        if let Some(id) = id {
            let round = egui::CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
            let k = (q.width() / q.height() / (336.0 / 200.0)).min(1.0);
            let h = (336.0 / 200.0 / (q.width() / q.height())).min(1.0);
            let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), vec2(k, h));
            egui::Image::from_texture((id, q.size())).uv(uv).corner_radius(round).tint(Color32::WHITE.gamma_multiply(fade)).paint_at(ui, q);
        }
        if resp.has_focus() {
            paint.rect_stroke(r, 10.0, Stroke::new(3.0, p.accent), StrokeKind::Inside);
        }
    } else {
    match g.id {
        "snakes" => {
            for (i, y) in [(0, 0.3), (1, 0.7)] {
                let at = |x: f32, y2: f32| q.min + vec2(x, y2) * 64.0;
                let s = Stroke::new(9.0, seat(i));
                let far = if i == 0 { 0.85 } else { 0.15 };
                paint.line_segment([at(1.0 - far, y), at(far, y)], s);
                paint.circle_filled(at(far, y), 8.0, seat(i));
                paint.circle_filled(at(1.0 - far, y), 4.5, seat(i));
            }
        }
        "blocks" => [(0, 3, 0), (1, 3, 0), (1, 2, 0), (2, 3, 1), (3, 3, 1), (3, 2, 1), (3, 1, 1), (0, 1, 2), (0, 2, 3)].iter().for_each(|(x, y, c)| {
            paint.rect_filled(cell(*x as f32, *y as f32, 4.0), 3.0, seat(*c));
        }),
        "mines" => art.sign(paint, crate::art::MINE, q, p.text.gamma_multiply(fade)),
        "sudoku" => {
            for i in 0..9 {
                let c = cell((i % 3) as f32, (i / 3) as f32, 3.0);
                paint.rect_filled(c, 3.0, p.panel);
                if i % 2 == 0 {
                    paint.text(c.center(), Align2::CENTER_CENTER, [5, 0, 8, 0, 1, 0, 9, 0, 3][i], bold(15.0), seat(i / 2 % 4));
                }
            }
        }
        "chess" => {
            art.plain(paint, 4, q.translate(vec2(-15.0, 0.0)), seat(4));
            art.plain(paint, 1, q.translate(vec2(17.0, 4.0)), seat(5));
        }
        "four" => (0..9).for_each(|i| {
            paint.circle_filled(cell((i % 3) as f32, (i / 3) as f32, 3.0).center(), 9.0, if i % 4 == 0 { seat(0) } else if i % 2 == 0 || i == 7 { seat(1) } else { p.panel });
        }),
        id => crate::party::sign(paint, id, q, p, fade),
    }
    }
    let text = |y: f32, t: String, f: FontId, c: Color32| {
        let g = ui.painter().layout(t, f, c, r.width() - 14.0);
        ui.painter().galley(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + y), g, c);
    };
    text(if three.is_some() { 96.0 } else { 86.0 }, g.name.into(), bold(15.0), p.text.gamma_multiply(fade));
    text(if three.is_some() { 117.0 } else { 108.0 }, g.about.into(), FontId::proportional(12.5), p.dim.gamma_multiply(fade));
    text(146.0, if g.most == 2 { "2 players".into() } else { format!("{} to {} players", g.least, g.most) }, FontId::proportional(11.5), p.dim.gamma_multiply(fade));
    resp
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.store();
    }
}
