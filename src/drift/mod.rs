//! Drift race from HexaGames, for up to 32 on one track. `rules.rs` and `tracks.rs` must do the same on every device;
//! `view.rs`, `tools.rs` and `art.rs` draw it as one sorted list of triangles, without shaders.

pub mod art;
pub mod make;
pub mod rules;
pub mod tools;
pub mod tracks;
pub mod view;

use crate::arena::{self, put, world::{Level, W}};
use crate::games::{Cx, Table, bold};
use crate::hands::{self, Pads};
use crate::rng::Rng;
use crate::sound::{Ear, Sfx};
use crate::theme::{self, GOLD, MOST, SEATS, WHITE};
use eframe::egui::{Align2, Button, Color32, Event as In, Key, Painter, Pos2, Rect, Role, Sense, Shape, Stroke, TouchId, TouchPhase, Ui, Vec2, WidgetInfo, pos2, vec2};
use rules::{CHARGE, Car, Drive, Event, MAKES, Race, STEP, Setup, angle, right};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tools::{Rgb, V};
use tracks::{BIOMES, LEVELS, Level as Way, OwnMap, Pack};
use view::{Bit, Puff, SIGHT, Skid, View, height};

pub const ID: &str = "driftrace";
/// Seconds for each beat of the leader: two steps of the rules.
const DT: f64 = 1.0 / 30.0;

/// What the leader chooses before a race.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pick {
    /// The own maps come after those of the game.
    pub track: usize,
    pub laps: u32,
    pub drift: bool,
    pub pads: bool,
    pub things: bool,
    pub crash: bool,
    /// Who crashes is out.
    pub once: bool,
    /// Crashed cars slide and do not turn over.
    pub slide: bool,
    pub rain: bool,
    pub back: bool,
}
impl Default for Pick {
    fn default() -> Pick {
        Pick { track: 0, laps: 3, drift: true, pads: true, things: false, crash: true, once: false, slide: false, rain: false, back: false }
    }
}
/// A track as a line, one high and wide at most, with its middle at zero, and how long it is.
pub type Line = (Vec<Vec2>, f32);
/// A track of the game, or one of the own maps.
pub fn way(track: usize, maps: &[OwnMap]) -> Way {
    if track < LEVELS.len() { LEVELS[track].clone() } else { maps.get(track - LEVELS.len()).map_or_else(|| LEVELS[0].clone(), |m| m.level()) }
}
pub fn line(l: &Way) -> Line {
    let t = rules::Track::new(l);
    let all: Vec<Pos2> = t.at.iter().step_by(4).map(|p| pos2(p[0], -p[1])).collect();
    let b = Rect::from_points(&all);
    (all.iter().map(|p| (*p - b.center()) / b.width().max(b.height())).collect(), t.long())
}
/// What kind of track it is, and how long.
pub fn about(l: &Way, long: f32) -> String {
    format!("{}, {}", BIOMES[l.biome], length(long))
}
pub fn length(m: f32) -> String {
    if m < 1000.0 { format!("{m:.0} m") } else { format!("{:.1} km", m / 1000.0) }
}
pub fn clock(t: f32) -> String {
    let t = (t.max(0.0) * 100.0) as u32;
    format!("{}:{:02}.{:02}", t / 6000, t / 100 % 60, t % 100)
}
fn place(n: usize) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

#[derive(Default)]
struct Keys {
    fingers: BTreeMap<u64, Pos2>,
    touch: bool,
    last: i64,
    sent: f64,
}
/// What is only to be seen and heard. The rules know nothing of it.
struct Look {
    view: Option<View>,
    /// Where the eye looks to, now and a step before.
    yaw: f32,
    was_yaw: f32,
    wide: f32,
    shake: f32,
    word: Option<(String, f32)>,
    skids: Vec<Skid>,
    sliding: Option<[[f32; 2]; 2]>,
    puffs: Vec<Puff>,
    bits: Vec<Bit>,
    screech: f32,
    ear: Ear,
    rng: Rng,
    last: f64,
    /// For a screen that watches: since when it follows this car.
    since: f64,
    /// How long the last pictures took, and how many there were.
    pace: (f32, u32),
}
pub struct Drift {
    race: Race,
    was: Vec<Car>,
    at: f64,
    beat: Option<f64>,
    hands: Keys,
    look: Look,
}

pub fn make(pick: Pick, own: Option<&Pack>, people: usize, robots: Option<usize>, level: Level, seed: u64) -> Box<dyn Table> {
    let track = pick.track.min(LEVELS.len() - 1);
    let hard = match level { Level::Easy => 0, Level::Normal => 1, Level::Hard => 2, Level::Mixed => 3, Level::Extreme => 4, Level::Insane => 5 };
    let bots = robots.unwrap_or(W::robots(people)).max((people < 2) as usize).min(MOST - people.min(MOST));
    let setup = Setup { hard, laps: pick.laps, people, bots, drift: pick.drift, things: pick.things, pads: pick.pads, crash: pick.crash, once: pick.once, slide: pick.slide, rain: pick.rain, back: pick.back, seed };
    let race = Race::new(track, own.and_then(Pack::level).unwrap_or_else(|| LEVELS[track].clone()), setup);
    let yaw = race.cars[0].yaw;
    let look = Look { view: None, yaw, was_yaw: yaw, wide: 0.0, shake: 0.0, word: None, skids: vec![], sliding: None, puffs: vec![], bits: vec![], screech: 0.0, ear: Ear::default(), rng: Rng::new(5), last: 0.0, since: -9.0, pace: (0.0, 0) };
    Box::new(Drift { was: race.cars.clone(), race, at: -9.0, beat: None, hands: Keys { last: IDLE, ..Keys::default() }, look })
}

/// So many steps the wheel has to each side, for who steers by turning the phone.
const TURNS: i64 = 8;
const WHEEL: i64 = TURNS * 2 + 1;
/// Nothing is held, and the gas is on by itself.
const IDLE: i64 = TURNS + 4 * WHEEL;
/// The wheel, brake, drift and gas in one number.
fn code(d: &Drive) -> i64 {
    (d.steer * TURNS as f32).round() as i64 + TURNS + WHEEL * (d.brake as i64 + 2 * d.drift as i64 + 4 * d.gas as i64)
}
fn keys(k: i64) -> Drive {
    let (wheel, held) = (k % WHEEL - TURNS, k / WHEEL);
    Drive { gas: held & 4 > 0, brake: held & 1 > 0, steer: wheel as f32 / TURNS as f32, drift: held & 2 > 0 }
}
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn turn(a: f32, b: f32, k: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * k
}
/// A car between two steps.
fn between(a: &Car, b: &Car, k: f32) -> Car {
    let two = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0], k), mix(a[1], b[1], k)];
    let mut c = b.clone();
    (c.at, c.go) = (two(a.at, b.at), two(a.go, b.go));
    (c.yaw, c.steer, c.up) = (turn(a.yaw, b.yaw, k), mix(a.steer, b.steer, k), mix(a.up, b.up, k));
    (c.wheel, c.tumble) = (mix(a.wheel, b.wheel, k), mix(a.tumble, b.tumble, k));
    c
}

impl Look {
    fn after(&mut self, r: &Race, said: &[(usize, Event)]) {
        let (me, l) = (r.me, &r.map);
        let c = &r.cars[me];
        let near = |i: usize| (r.cars[i].at[0] - c.at[0]).hypot(r.cars[i].at[1] - c.at[1]);
        let Look { rng, skids, puffs, bits, .. } = self;
        let mut n = || rng.below(1000) as f32 / 1000.0;
        // Smoke and lines from the back wheels, of all cars nearby.
        for (i, c) in r.cars.iter().enumerate().filter(|(i, c)| !c.gone() && near(*i) < 70.0) {
            let (f, q) = (c.front(), right(c.front()));
            let wheels = [-0.84f32, 0.84].map(|s| [c.at[0] - f[0] * 1.34 + q[0] * s, c.at[1] - f[1] * 1.34 + q[1] * s]);
            let road = c.side.abs() < l.half + 0.8 && c.up < 0.1;
            let slides = c.drift != 0.0 || c.slides();
            if i == me {
                match self.sliding {
                    Some(old) if slides && road => {
                        if (old[0][0] - wheels[0][0]).hypot(old[0][1] - wheels[0][1]) > 0.9 {
                            (0..2).for_each(|i| skids.push(Skid { from: old[i], to: wheels[i] }));
                            self.sliding = Some(wheels);
                        }
                    }
                    _ => self.sliding = (slides && road).then_some(wheels),
                }
            }
            if c.up < 0.1 && (slides || !road && c.speed() > 6.0) && puffs.len() < 90 && n() < 0.33 {
                let w = wheels[(n() < 0.5) as usize];
                // The smoke tells how much boost the drift has earned.
                let own = if !road { [0.0; 3] } else { [[0.86, 0.87, 0.9], [0.45, 0.72, 1.0], [1.0, 0.62, 0.2]][c.earned()] };
                puffs.push(Puff { at: V(w[0], height(l, w[0], w[1]) + 0.25, w[1]), age: n() * 0.2, big: 0.9 + n() * 0.7, own });
            }
            if (c.wreck > 0.0 || c.dents.iter().sum::<f32>() > 1.7) && puffs.len() < 90 && n() < if c.wreck > 0.0 { 0.2 } else { 0.07 } {
                let at = [c.at[0] + f[0] * 1.5, c.at[1] + f[1] * 1.5];
                puffs.push(Puff { at: V(at[0], height(l, at[0], at[1]) + c.up + 0.8, at[1]), age: n() * 0.2, big: 1.1 + n(), own: [0.16; 3] });
            }
        }
        if skids.len() > 500 {
            skids.drain(..100);
        }
        for b in &r.bumps {
            if (b.at[0] - c.at[0]).hypot(b.at[1] - c.at[1]) > 90.0 || bits.len() > 170 {
                continue;
            }
            let at = V(b.at[0], height(l, b.at[0], b.at[1]) + b.up + 0.6, b.at[1]);
            for _ in 0..(b.power * 0.5).min(9.0) as usize {
                let go = V(b.go[0] * 0.6 + (n() - 0.5) * 12.0, 1.0 + n() * 5.0, b.go[1] * 0.6 + (n() - 0.5) * 12.0);
                bits.push(Bit { at, go, age: n() * 0.25, size: 0.14 + n() * 0.14, own: [1.5, 0.95 + n() * 0.4, 0.35] });
            }
            if b.wreck && b.car != me {
                let far = (b.at[0] - c.at[0]).hypot(b.at[1] - c.at[1]);
                self.ear.play(Sfx::Bump, 0.5 * (1.0 - far / 95.0), 0.8);
            }
        }
        self.screech -= STEP;
        if (c.drift != 0.0 || c.slides()) && c.up < 0.1 && self.screech <= 0.0 {
            self.screech = 0.24;
            self.ear.play(Sfx::Skid, 0.5, 0.95 + self.rng.below(100) as f32 / 1000.0);
        }
        // The eye looks between where the car points and where it goes.
        let want = if c.wreck > 0.0 || c.spin.abs() > 1.2 {
            if c.go[0].hypot(c.go[1]) > 4.0 { angle(c.go) } else { self.yaw }
        } else {
            c.yaw - c.slip() * 0.55
        };
        self.yaw = turn(self.yaw, want, 1.0 - (-6.5 * STEP).exp());
        for (i, e) in said {
            if *i == me || matches!(e, Event::Count(_) | Event::Go) {
                self.happened(*e, r);
            }
        }
    }
    fn happened(&mut self, e: Event, r: &Race) {
        let (mut word, mut shake) = (None, 0.0f32);
        let (sound, loud, fast) = match e {
            Event::Count(n) => {
                word = Some(n.to_string());
                (Sfx::Count, 0.7, 1.0)
            }
            Event::Go => {
                word = Some("Go!".into());
                (Sfx::Go, 0.9, 1.0)
            }
            Event::Drift => (Sfx::Skid, 0.6, 1.1),
            Event::Charged(n) => (Sfx::Pop, 0.6, 0.9 + n as f32 * 0.2),
            Event::Boost(n) => {
                word = Some(if n > 1 { "Large boost!" } else { "Boost!" }.into());
                (Sfx::Boost, 0.8, 1.1 - n as f32 * 0.1)
            }
            Event::Pad => (Sfx::Boost, 0.7, 1.0),
            Event::Hit => {
                shake = 0.3;
                (Sfx::Bump, 0.7, 1.1)
            }
            Event::Jump => (Sfx::Jump, 0.6, 0.9),
            Event::Land(t) => {
                shake = 0.22;
                if t > 0.75 {
                    word = Some(format!("{t:.1} s in the air!"));
                }
                (Sfx::Land, 0.8, 0.9)
            }
            Event::Crash => {
                (word, shake) = (Some("Crash!".into()), 0.6);
                (Sfx::Out, 0.9, 0.8)
            }
            Event::Takedown(_) => {
                (word, shake) = (Some("Takedown!".into()), 0.35);
                (Sfx::Punch, 1.0, 0.8)
            }
            Event::Out(_) => {
                word = Some("You are out!".into());
                (Sfx::Out, 0.9, 0.7)
            }
            Event::Knock(k) => {
                let light = k == rules::Kind::Cone;
                shake = if light { 0.0 } else { 0.18 };
                (Sfx::Bump, if light { 0.3 } else { 0.6 }, if light { 1.6 } else { 1.2 })
            }
            Event::Lap(n) => {
                word = Some(if r.setup.laps == n { "Last lap!".into() } else { format!("Lap {n}") });
                (Sfx::Call, 0.7, 1.0)
            }
            Event::Finish(p) => {
                word = Some(format!("{} place!", place(p)));
                (if p <= 3 { Sfx::Win } else { Sfx::Fin }, 0.9, 1.0)
            }
        };
        if let Some(w) = word {
            self.word = Some((w, 0.0));
        }
        self.shake = self.shake.max(shake);
        if shake > 0.1 {
            self.ear.buzz = self.ear.buzz.max((shake * 130.0) as u32);
        }
        self.ear.play(sound, loud, fast);
    }
    fn fade(&mut self, r: &Race, dt: f32) {
        for p in &mut self.puffs {
            p.age += dt;
            p.at.1 += dt * 0.9;
        }
        self.puffs.retain(|p| p.age < 0.9);
        self.bits.iter_mut().for_each(|b| b.step(&r.map, dt));
        self.bits.retain(|b| b.age < Bit::LASTS);
        if let Some(w) = &mut self.word {
            w.1 += dt;
        }
        self.word.take_if(|w| w.1 > 1.1);
        self.shake = (self.shake - dt).max(0.0);
    }
    /// Another car is followed now.
    fn follow(&mut self, r: &Race) {
        (self.yaw, self.was_yaw) = (r.cars[r.me].yaw, r.cars[r.me].yaw);
        self.skids.clear();
        self.sliding = None;
    }
}

impl Table for Drift {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64) {
        if let Some(n) = v["t"].as_u64() {
            for _ in 0..n.min(8) {
                self.was.clone_from(&self.race.cars);
                self.look.was_yaw = self.look.yaw;
                for _ in 0..2 {
                    let said = self.race.step();
                    if now >= 0.0 {
                        self.look.after(&self.race, &said);
                    }
                }
            }
            if now < 0.0 {
                self.look.follow(&self.race);
            }
            self.at = now;
        } else if let Some(i) = v["away"].as_u64().map(|i| i as usize).filter(|i| *i < self.race.setup.people) {
            self.race.cars[i].bot = true;
        } else if let (Some(i), Some(k)) = (seat.filter(|i| *i < self.race.setup.people), v.as_i64().filter(|k| (0..8 * WHEEL).contains(k))) {
            self.race.set(i, keys(k));
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let area = ui.available_rect_before_wrap();
        let resp = ui.interact(area, ui.scope_id().with("drift"), Sense::CLICK | Sense::DRAG);
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Drift race"));
        let over = self.over();
        // Whoever watches, or is out, sees the first of the players, but not another one all the time.
        let own = cx.seat.filter(|i| !self.race.cars[*i].gone());
        let me = own.unwrap_or_else(|| if cx.now - self.look.since > 5.0 || self.race.cars[self.race.me].gone() { self.race.order().into_iter().filter(|i| self.race.cars[*i].end.is_none() && !self.race.cars[*i].gone()).min_by_key(|i| self.race.cars[*i].bot).unwrap_or(0) } else { self.race.me });
        if me != self.race.me || self.look.since < 0.0 {
            self.race.me = me;
            self.look.since = cx.now;
            self.look.follow(&self.race);
        }
        if !over {
            if cx.seat.is_some() {
                let ctx = ui.ctx();
                ctx.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            }
            ui.ctx().request_repaint();
        }
        // Without an answer from the sensor, the arrows are there.
        let lean = if cx.hands.tilt && cx.seat.is_some() { hands::lean() } else { None };
        let touch = self.hands.touch || area.width() < 520.0 && !cx.tv;
        let mut ways = cx.hands;
        ways.tilt = lean.is_some();
        ways.gas &= touch;
        // Before the start, they choose the car.
        let before = self.race.time < 0.0;
        let pads = Pads::new(area, ways, self.race.setup.drift, self.race.time < -3.0);
        let mut held = [false; 5];
        if own.is_some() && !over {
            let h = &mut self.hands;
            let mut seen = h.fingers.clone();
            let d = ui.input(|i| {
                for e in &i.events {
                    if let In::Touch { id: TouchId(id), phase, pos, .. } = e {
                        h.touch = true;
                        match phase {
                            TouchPhase::Start | TouchPhase::Move => {
                                h.fingers.insert(*id, *pos);
                                // A short tap may be over before the next picture.
                                seen.insert(*id, *pos);
                            }
                            TouchPhase::End | TouchPhase::Cancel => drop(h.fingers.remove(id)),
                        }
                    }
                }
                seen.retain(|id, _| h.fingers.contains_key(id) || i.events.iter().any(|e| matches!(e, In::Touch { id: t, phase: TouchPhase::Start, .. } if t.0 == *id)));
                let k = |a: Key, b: Key| i.key_down(a) || i.key_down(b) || i.key_pressed(a) || i.key_pressed(b);
                if [Key::ArrowLeft, Key::ArrowRight, Key::A, Key::D, Key::Space].iter().any(|k| i.key_down(*k)) {
                    h.touch = false;
                }
                // The mouse works like one finger, where the buttons are shown.
                if !h.touch && i.pointer.primary_down() && let Some(p) = i.pointer.interact_pos().filter(|p| area.contains(*p)) {
                    seen.insert(u64::MAX, p);
                }
                held = pads.held(&seen);
                let steer = (k(Key::ArrowRight, Key::D) || held[1]) as i32 - (k(Key::ArrowLeft, Key::A) || held[0]) as i32;
                let brake = k(Key::ArrowDown, Key::S) || held[3];
                let drift = k(Key::Space, Key::Enter) || held[2];
                // One thumb cannot hold both the gas and the drift.
                let gas = !brake && (!ways.gas || held[4] || drift || k(Key::ArrowUp, Key::W));
                let steer = if let Some(l) = lean.filter(|_| steer == 0 && !before) { hands::wheel(l) } else { steer as f32 };
                Drive { gas, brake, steer, drift }
            });
            let mut k = code(&d);
            // A hand is never quite still.
            let slight = lean.is_some() && k / WHEEL == h.last / WHEEL && k != h.last;
            if slight && ((d.steer * TURNS as f32 - (h.last % WHEEL - TURNS) as f32).abs() < 0.7 || cx.now - h.sent < 0.07) {
                k = h.last;
            }
            // The relay takes 60 messages a second, and the leader gives 30 beats in that time.
            if k != h.last && cx.now - h.sent > 0.04 {
                (h.last, h.sent) = (k, cx.now);
                cx.act.push(json!(k));
            }
            // Back again after a break.
            if self.race.cars[me].bot && k != IDLE && cx.now - h.sent > 0.5 {
                h.sent = cx.now;
                cx.act.push(json!(k));
            }
        } else if self.hands.last != IDLE && !over {
            self.hands.last = IDLE;
            cx.act.push(json!(IDLE));
        }
        if cx.leads && !over {
            let last = *self.beat.get_or_insert(cx.now - DT);
            let n = ((cx.now - last) / DT).floor();
            if n >= 1.0 {
                self.beat = Some(if n > 8.0 { cx.now } else { last + n * DT });
                cx.act.push(json!({"t": n.min(8.0) as u64}));
            }
            for i in (0..self.race.setup.people).filter(|i| !cx.here[*i] && !self.race.cars[*i].bot) {
                cx.act.push(json!({"away": i}));
            }
        } else {
            self.beat = None;
        }

        let look = &mut self.look;
        let dt = (cx.now - look.last).clamp(0.0, 0.1) as f32;
        look.last = cx.now;
        look.fade(&self.race, dt);
        cx.ear = std::mem::take(&mut look.ear);
        cx.ear.music = (self.race.time > 0.0 && !over).then(|| (1, if self.race.cars[me].lap >= self.race.setup.laps { 1.12 } else { 1.0 }));

        // The picture, between the last two steps.
        let k = if cx.moving { ((cx.now - self.at) / DT).clamp(0.0, 1.0) as f32 } else { 1.0 };
        let mixed: Vec<Car> = self.was.iter().zip(&self.race.cars).map(|(a, b)| between(a, b, k)).collect();
        let real = std::mem::replace(&mut self.race.cars, mixed);
        let mut shake = Vec2::ZERO;
        if cx.moving && look.shake > 0.0 {
            let t = cx.now as f32 * 70.0;
            shake = vec2(t.sin(), (t * 1.3).cos()) * look.shake * area.height() * 0.03;
        }
        let view = look.view.get_or_insert_with(|| {
            let mut v = View::new(ui.ctx());
            v.sight = if cx.tv { 150.0 } else { SIGHT };
            v
        });
        if dt > 0.0 && dt < 0.1 {
            look.pace = (look.pace.0 + dt, look.pace.1 + 1);
            if look.pace.1 >= 40 {
                if look.pace.0 / 40.0 > 0.036 {
                    view.sight = (view.sight * 0.8).max(90.0);
                }
                look.pace = (0.0, 0);
            }
        }
        // With a boost everything rushes past.
        let want = if cx.moving && self.race.cars[me].boost > 0.0 { 1.0 } else { 0.0 };
        look.wide += (want - look.wide) * 0.1;
        let mut eye = View::eye(&self.race, area, turn(look.was_yaw, look.yaw, k), shake);
        eye.zoom *= 1.0 - 0.2 * look.wide;
        let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        view.show(&paint, area, &eye, &self.race, &look.skids, &look.puffs, &look.bits);
        if self.race.setup.rain {
            weather(&paint, area, self.race.map.biome == 3, if cx.moving { cx.now as f32 % 1000.0 } else { 1.0 }, self.race.cars[me].speed());
        }
        // People have their names above them.
        let small = area.width().min(area.height()) < 460.0;
        for i in (0..self.race.setup.people).filter(|i| *i != me && !over && !self.race.cars[*i].gone()) {
            let c = &self.race.cars[i];
            let at = V(c.at[0], height(&self.race.map, c.at[0], c.at[1]) + c.up + 1.9, c.at[1]);
            if let Some((p, _)) = eye.see(at).filter(|(p, s)| *s > 5.0 && area.contains(*p)) {
                put(ui, p, Align2::CENTER_BOTTOM, arena::name(cx.names, i), if cx.tv { 18.0 } else if small { 11.0 } else { 14.0 }, SEATS[i]);
            }
        }
        let card = self.signs(ui, area, cx, &pads, held, ways);
        self.race.cars = real;
        if let Some(b) = card.filter(|_| cx.seat.is_some() && touch && !cx.tv && hands::offered(true)) {
            let size = vec2((b.width() - 8.0) / 2.0, 42.0);
            let at = b.left_bottom() + vec2(0.0, 8.0);
            let steer = Button::new(if cx.hands.tilt { "Steer: turn phone" } else { "Steer: arrows" });
            if ui.put(Rect::from_min_size(at, size), steer).clicked() {
                cx.hands.tilt = !cx.hands.tilt;
            }
            let gas = Button::new(if cx.hands.gas { "Gas: button" } else { "Gas: automatic" });
            if ui.put(Rect::from_min_size(at + vec2(size.x + 8.0, 0.0), size), gas).clicked() {
                cx.hands.gas = !cx.hands.gas;
            }
        }
    }
    fn line(&self, _: &[String], seat: Option<usize>) -> String {
        let r = &self.race;
        match seat {
            Some(i) if !r.over() && r.cars[i].out.is_some() => "You are out. The others are still driving".into(),
            Some(i) if r.over() || r.cars[i].end.is_some() => match r.rank(i) {
                1 => "You win!".into(),
                n if r.over() => format!("You are {}", place(n)),
                n => format!("You are {}. The others are still driving", place(n)),
            },
            _ if r.over() => "The race is over".into(),
            _ => format!("{}: {} lap{}", r.map.name, r.setup.laps, if r.setup.laps == 1 { "" } else { "s" }),
        }
    }
    fn turned(&self) -> Option<(f32, f32)> {
        self.race.cars.first().map(|c| (c.yaw, c.speed()))
    }
    fn over(&self) -> bool {
        self.race.over()
    }
    fn sum(&self) -> u64 {
        self.race.sum()
    }
}

impl Drift {
    /// What is written over the picture.
    fn signs(&self, ui: &Ui, r: Rect, cx: &Cx, pads: &Pads, held: [bool; 5], ways: hands::Hands) -> Option<Rect> {
        let race = &self.race;
        let c = &race.cars[race.me];
        let small = r.width() < 520.0;
        let paint = ui.painter().with_clip_rect(r);
        let over = race.over();
        let big = if cx.tv { 32.0 } else if small { 20.0 } else { 26.0 };
        let left = |y: f32, t: &str, size: f32| put(ui, r.min + vec2(14.0, y), Align2::LEFT_CENTER, t, size, WHITE);
        if !over {
            left(big, &format!("{} of {}", place(race.rank(race.me)), race.cars.len()), big);
            left(big * 2.0, &format!("Lap {}/{}", c.lap.min(race.setup.laps), race.setup.laps), big * 0.66);
            left(big * 2.85, &clock(c.end.unwrap_or(race.time)), big * 0.66);

            // The map, with a dot for each car: the own one and other people are larger.
            let b = if small { 84.0 } else { 120.0 };
            let mid = pos2(r.right() - b / 2.0 - 12.0, r.top() + b / 2.0 + 12.0);
            paint.rect_filled(Rect::from_center_size(mid, Vec2::splat(b)), 8.0, Color32::from_black_alpha(95));
            let all: Vec<Pos2> = race.track.at.iter().step_by(4).map(|p| pos2(p[0], -p[1])).collect();
            let box_ = Rect::from_points(&all);
            let k = (b - 18.0) / box_.width().max(box_.height());
            let spot = |p: Pos2| mid + (p - box_.center()) * k;
            paint.add(Shape::closed_line(all.iter().map(|p| spot(*p)).collect(), Stroke::new(3.0, Color32::from_white_alpha(200))));
            for (i, q) in race.cars.iter().enumerate().rev().filter(|(i, q)| *i != race.me && !q.gone()).chain([(race.me, c)]) {
                let size = if i == race.me { 5.5 } else if i < race.setup.people { 4.5 } else { 3.0 };
                paint.circle(spot(pos2(q.at[0], -q.at[1])), size, SEATS[i], Stroke::new(if size > 3.0 { 1.2 } else { 0.0 }, Color32::WHITE));
            }
            let touch = self.hands.touch || small && !cx.tv;
            let at = if touch { r.center_top() + vec2(0.0, 24.0) } else { r.right_bottom() - vec2(74.0, 26.0) };
            put(ui, at, Align2::CENTER_CENTER, &format!("{:.0} km/h", c.speed().abs() * 4.6), big * 0.9, WHITE);
            if c.drift != 0.0 {
                let bar = Rect::from_center_size(pos2(r.center().x, if touch { r.top() + r.height() * 0.74 } else { r.bottom() - 26.0 }), vec2(150.0, 8.0));
                let part = (c.held / CHARGE[1]).min(1.0);
                paint.rect_filled(bar, 4.0, Color32::from_black_alpha(130));
                paint.rect_filled(Rect::from_min_size(bar.min, vec2(150.0 * part, 8.0)), 4.0, [Color32::WHITE, theme::RACE_SMALL, theme::RACE_LARGE][c.earned()]);
            }
            if let Some((w, age)) = &self.look.word {
                put(ui, pos2(r.center().x, r.top() + r.height() * 0.34), Align2::CENTER_CENTER, w, (r.width() / 11.0).clamp(28.0, 60.0), WHITE.gamma_multiply(((1.1 - age) * 4.0).clamp(0.0, 1.0)));
            }
            if let Some(t) = race.first.filter(|_| race.setup.people > 1) {
                let rest = (t + rules::REST - race.time).max(0.0).ceil();
                put(ui, r.center_top() + vec2(0.0, r.height() * 0.2), Align2::CENTER_CENTER, &format!("The race ends in {rest:.0}"), big * 0.8, GOLD);
            }
            if cx.seat != Some(race.me) {
                put(ui, r.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, arena::name(cx.names, race.me), big, SEATS[race.me]);
            } else if touch && c.end.is_none() {
                pads.draw(&paint, held, cx.p.accent, bold);
            }
            if race.time < -3.0 {
                return Some(self.choose(ui, r, cx, touch, big, ways));
            }
            return None;
        }
        paint.rect_filled(r, 0.0, Color32::from_black_alpha(80));
        let lines = race.order().into_iter().enumerate().map(|(n, i)| (n + 1, i, race.cars[i].end.map_or(if race.cars[i].out.is_some() { "crashed out" } else if race.setup.once { "still on the road" } else { "still driving" }.into(), clock))).collect();
        arena::list(ui, r, cx, "", lines);
        None
    }
    /// Before the start: how to drive, and which car.
    fn choose(&self, ui: &Ui, r: Rect, cx: &Cx, touch: bool, big: f32, ways: hands::Hands) -> Rect {
        let race = &self.race;
        let wide = (r.width() - 24.0).min(560.0);
        let m = &MAKES[race.cars[race.me].make];
        let drift = race.setup.drift;
        let how = match (touch, cx.tv) {
            (true, _) if ways.tilt && drift => "Turn the phone like a steering wheel. Hold Drift in a curve, then let go for a boost.",
            (true, _) if ways.tilt => "Turn the phone like a steering wheel.",
            (true, _) if drift => "Left and right steer. Hold Drift in a curve, then let go for a boost.",
            (true, _) => "Left and right steer.",
            (_, true) if drift => "Arrows steer, down brakes. Hold OK in a curve, then let go for a boost.",
            (_, false) if drift => "Arrows steer, down brakes. Hold Space in a curve, then let go for a boost.",
            _ => "Arrows steer, down brakes.",
        };
        let p = ui.painter();
        let text = |t: &str, f, c| {
            let mut job = eframe::egui::text::LayoutJob::simple(t.into(), f, c, wide - 28.0);
            job.halign = eframe::egui::Align::Center;
            p.layout_job(job)
        };
        let plain = |s: f32| eframe::egui::FontId::proportional(s);
        let mut all = vec![text(&race.map.name, bold(big), cx.p.text), text(if ways.gas { "Hold Gas to drive." } else { "The gas is always on." }, plain(big * 0.58), cx.p.text), text(how, plain(big * 0.58), cx.p.text)];
        if race.setup.once {
            all.push(text("One crash, and you are out. The last one on the road wins.", plain(big * 0.58), cx.p.accent));
        }
        if cx.hands.tilt && !ways.tilt && cx.seat.is_some() && touch {
            all.push(text("Turning: no answer from this phone yet. Tap once. If nothing changes, this browser does not allow it; the Android app does.", plain(big * 0.52), cx.p.accent));
        }
        if cx.seat.is_some() {
            all.push(text(&format!("Your car: {}", m.name), bold(big * 0.8), cx.p.accent));
            all.push(text(m.about, plain(big * 0.58), cx.p.text));
            all.push(text("Left and right choose another one.", plain(big * 0.52), cx.p.dim));
        }
        let high = all.iter().map(|g| g.size().y + 6.0).sum::<f32>() + 24.0;
        let b = Rect::from_min_size(pos2(r.center().x - wide / 2.0, r.top() + (r.height() * 0.2).max(big * 3.6)), vec2(wide, high));
        p.rect_filled(b, 14.0, cx.p.panel.gamma_multiply(0.92));
        hexa_ui::gradient(p, Rect::from_min_size(b.min + vec2(16.0, 0.0), vec2(wide - 32.0, 4.0)), &hexa_ui::PLAY);
        let mut y = b.top() + 14.0;
        for g in all {
            let s = g.size();
            p.galley(pos2(b.center().x, y), g, cx.p.text);
            y += s.y + 6.0;
        }
        b
    }
}

/// Rain or snow before the picture. With more speed it comes from ahead.
fn weather(paint: &Painter, r: Rect, snow: bool, time: f32, speed: f32) {
    use art::hash;
    paint.rect_filled(r, 0.0, if snow { Color32::from_rgba_unmultiplied(190, 205, 220, 26) } else { Color32::from_rgba_unmultiplied(20, 30, 45, 70) });
    let mid = pos2(r.center().x, r.top() + r.height() * 0.4);
    let fast = (speed / 40.0).clamp(0.0, 1.2);
    for i in 0..(r.area() / 3400.0).clamp(60.0, 200.0) as i32 {
        let h = |k: i32| hash(i, k, 901);
        let (near, t) = (0.4 + h(2) * 0.6, time * if snow { 0.22 } else { 1.5 } * (0.7 + h(3) * 0.6) + h(1));
        let drift = if snow { (time * 1.3 + h(4) * 6.0).sin() * 0.02 } else { 0.0 };
        let x = (hash(i, t.floor() as i32, 902) + drift).rem_euclid(1.0);
        let at = pos2(r.left() + x * r.width(), r.top() + t.fract() * r.height());
        let out = (at - mid) / r.width() * fast;
        if snow {
            paint.circle_filled(at + out * 40.0 * t.fract(), 1.0 + near * 1.8, Color32::from_white_alpha((90.0 + near * 110.0) as u8));
        } else {
            let way = vec2(out.x * 60.0, 20.0 + near * 22.0);
            paint.line_segment([at, at + way], Stroke::new(0.6 + near * 0.7, Color32::from_rgba_unmultiplied(200, 215, 235, (50.0 + near * 60.0) as u8)));
        }
    }
}
/// For the map in the window where a track is chosen.
pub fn color_of(biome: usize) -> Color32 {
    let c: Rgb = tools::LOOKS[biome].own[1];
    if biome == 5 { theme::LAVA } else { tools::color(c.map(|v| (v * if biome == 8 { 2.2 } else { 1.0 }).min(1.0)), 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Not more triangles and time than a phone has, on every track and with all cars.
    #[test]
    fn a_picture_is_not_too_much_work() {
        use eframe::egui::{Context, LayerId, RawInput};
        let ctx = Context::default();
        let mut view = View::new(&ctx);
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 700.0));
        for sight in [SIGHT, 90.0] {
            let (mut most, mut spent, mut n) = (0, 0.0, 0);
            for (level, l) in LEVELS.iter().enumerate() {
                let mut race = Race::new(level, l.clone(), Setup { bots: if level % 2 == 0 { 31 } else { 5 }, things: true, ..Setup::default() });
                view = View::again(view);
                view.sight = sight;
                for i in 0..5 {
                    for _ in 0..200 {
                        let d = race.robot(0);
                        race.set(0, d);
                        race.step();
                    }
                    let eye = View::eye(&race, area, race.cars[0].yaw, Vec2::ZERO);
                    let t = std::time::Instant::now();
                    let mut out = ctx.run_ui(RawInput::default(), |_| view.show(&Painter::new(ctx.clone(), LayerId::background(), area), area, &eye, &race, &[], &[], &[]));
                    if i > 0 { (spent, n) = (spent + t.elapsed().as_secs_f64(), n + 1) }
                    out.textures_delta.clear();
                    let all = out.shapes.iter().map(|s| if let Shape::Mesh(m) = &s.shape { assert!(m.is_valid()); m.indices.len() / 3 } else { 0 }).sum::<usize>();
                    most = most.max(all);
                }
            }
            println!("sight {sight}: {most} triangles, {:.1} ms for each picture", spent / n as f64 * 1000.0);
            assert!((2000..90_000).contains(&most), "{most}");
        }
    }
    #[test]
    fn keys_as_numbers() {
        for k in 0..8 * WHEEL {
            assert_eq!(code(&keys(k)), k);
        }
    }
    /// An own map: what is sent is what is driven, and short enough for the relay even with many names.
    #[test]
    fn own_maps_for_everybody() {
        let mut m = Pack::of(&OwnMap { ramps: vec![0.13337.into()], boosts: vec![tracks::Put { at: 0.4, size: 4, kind: 1 }], ups: vec![0.0, 12.34, -8.0], hills: 3.3333, biome: 7, ..OwnMap::default() }).map(0);
        let p = Pack::of(&m);
        assert!(m.whole() && p.map(0) == m && p.level().is_some());
        let sent: Pack = serde_json::from_str(&json!(p).to_string()).unwrap();
        assert_eq!(sent, p);
        let drive = |p: &Pack| {
            let mut t = make(Pick { track: 99, laps: 1, ..Pick::default() }, Some(p), 1, Some(6), Level::Hard, 5);
            t.apply(None, &json!({"away": 0}), 0.0);
            (0..500).for_each(|_| t.apply(None, &json!({"t": 1}), 0.0));
            (t.sum(), t.line(&[], None))
        };
        assert_eq!(drive(&sent), drive(&p));
        assert!(drive(&p).1.starts_with("My track"));
        // Every size and back again stays a good map.
        for (_, size) in tracks::SIZES {
            m.resize(size);
            m = Pack::of(&m).map(0);
            assert!(Pack::of(&m).level().is_some(), "{size}");
        }
        // Nonsense from a stranger is another track, not a crash.
        for (k, v) in [("w", json!([1, 2, 3])), ("w", json!([])), ("b", json!(99)), ("h", json!([700, 600, 2_000_000_000])), ("r", json!([-5])), ("r", json!([7])), ("o", json!([30])), ("u", json!([9000])), ("u", json!(vec![0; 99])), ("w", json!(vec![0; 40]))] {
            let mut bad = json!(p);
            bad[k] = v;
            let bad: Pack = serde_json::from_value(bad).unwrap();
            assert!(bad.level().is_none());
            drop(make(Pick::default(), Some(&bad), 1, None, Level::Easy, 1));
        }
        let long = Pack::of(&OwnMap { size: 120.0, way: vec![(-119.99, -119.99); 80], ups: vec![-39.9; 80], ramps: vec![0.99.into(); tracks::MANY], boosts: vec![0.99.into(); tracks::MANY], ..m });
        assert!(json!(long).to_string().len() < 17_000);
    }
    /// Steps and keys from players decide, and nothing else. Nonsense from a stranger changes nothing.
    #[test]
    fn the_same_everywhere() {
        let run = |now: f64| {
            let mut t = make(Pick { track: 2, laps: 1, things: true, ..Pick::default() }, None, 3, Some(9), Level::Mixed, 77);
            for i in 0..1500i64 {
                if i % 7 == 0 { t.apply(Some((i % 3) as usize), &json!(i * 5 % (8 * WHEEL)), now) }
                if i == 700 { t.apply(None, &json!({"away": 1}), now) }
                t.apply(None, &json!({"t": 1}), now);
            }
            t.sum()
        };
        assert_eq!(run(-9.0), run(3.0));
        let mut t = make(Pick { track: 999, laps: 999, ..Pick::default() }, None, 2, None, Level::Easy, 1);
        let old = t.sum();
        for v in [json!(8 * WHEEL), json!(-1), json!({"away": 9}), json!("x"), json!(null)] {
            t.apply(Some(0), &v, 1.0);
            t.apply(Some(9), &json!(3), 1.0);
            t.apply(None, &json!(3), 1.0);
        }
        assert_eq!(old, t.sum());
    }
}
