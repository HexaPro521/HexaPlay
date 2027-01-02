//! The world of the 3D games: heroes, floors, things that move, and who wins. Everything here has to come out the
//! same on every device, so it uses only `math` and the seed.

use super::math::*;
use super::render::Shape;
use crate::rng::Rng;
use crate::theme::MOST;
use eframe::egui::Color32;
use std::collections::VecDeque;

/// Steps in a second.
pub const HZ: i32 = 30;
pub const DT: f32 = 1.0 / HZ as f32;
/// Time to read what the game is about, before it starts.
pub const READY: i32 = 105;
/// Steps after the end, to see who has won.
pub const AFTER: i32 = 110;
/// How good the robots are.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Level {
    Easy,
    #[default]
    Normal,
    Hard,
    Extreme,
    /// Also runs faster and thinks more quickly than anybody can.
    Insane,
    /// Some of each, but no insane ones.
    Mixed,
}
impl Level {
    pub const ALL: [Level; 6] = [Level::Easy, Level::Normal, Level::Hard, Level::Extreme, Level::Insane, Level::Mixed];
    /// From 0 to 1, and a little more for the best; `x` from 0 to a half makes them differ.
    fn skill(self, x: f32, rng: &mut Rng) -> f32 {
        match self {
            Level::Easy => x * 0.4,
            Level::Normal => 0.35 + x,
            Level::Hard => 0.88 + x * 0.24,
            Level::Extreme => 1.06 + x * 0.16,
            Level::Insane => 1.09 + x * 0.06,
            Level::Mixed => Level::ALL[rng.below(4)].skill(x, rng),
        }
    }
}
/// Below this, a robot is slow and hesitates.
const CLUMSY: f32 = 0.25;
/// Here it takes the right moment, and who runs faster comes too early. Insane robots stay at the normal speed.
const CALM: [&str; 3] = ["road", "cannons", "bombers"];
/// Games that need no button: there it hits whoever stands in front.
const FISTS: [&str; 18] = ["bumpers", "colours", "meteors", "hotbomb", "tilt", "bull", "chairs", "ghosts", "lasers", "plates", "coins", "crown", "sheep", "eggs", "ducks", "road", "doors", "maze"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Stay in longer than the others.
    Last,
    /// The most points.
    Most,
    /// Be there first.
    First,
}
pub struct Mini {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub how: &'static str,
    pub goal: Goal,
    pub secs: i32,
    pub start: fn(&mut W),
    pub tick: fn(&mut W),
    /// What a robot does: where to, and whether it presses the button.
    pub bot: fn(&mut W, usize) -> (V3, bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct In {
    pub d: V3,
    pub a: bool,
}
pub struct Hero {
    pub p: V3,
    pub v: V3,
    pub face: V3,
    pub home: V3,
    pub on: bool,
    pub out: Option<i32>,
    /// Fell just now, and is still to be seen.
    pub fin: Option<i32>,
    pub score: i32,
    pub bot: bool,
    pub skill: f32,
    /// An insane robot.
    pub insane: bool,
    pub i: In,
    /// The button went down since the last step, or the stick to a side.
    pub tap: bool,
    pub flick: Option<usize>,
    pub was: bool,
    /// Steps until the next blow.
    pub fist: i32,
    pub stun: i32,
    /// For the games: numbers, and what a robot has in mind.
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub k: i32,
    pub wait: i32,
    pub aim: V3,
    pub tag: String,
    /// How far, in races that nobody has finished.
    pub far: f32,
}
#[derive(Clone, Debug)]
pub struct Thing {
    pub id: u32,
    pub k: i32,
    pub p: V3,
    pub v: V3,
    pub d: V3,
    pub s: Shape,
    pub c: Color32,
    pub yaw: f32,
    /// Pulled down this much.
    pub g: f32,
    pub age: i32,
    pub a: f32,
    pub n: i32,
    pub o: usize,
    pub gone: bool,
    /// Heroes can stand on it.
    pub solid: bool,
}
impl Thing {
    pub fn v(mut self, v: V3) -> Thing {
        self.v = v;
        self
    }
    pub fn g(mut self, g: f32) -> Thing {
        self.g = g;
        self
    }
    pub fn n(mut self, n: i32) -> Thing {
        self.n = n;
        self
    }
    pub fn o(mut self, o: usize) -> Thing {
        self.o = o;
        self
    }
    pub fn a(mut self, a: f32) -> Thing {
        self.a = a;
        self
    }
    pub fn yaw(mut self, a: f32) -> Thing {
        self.yaw = a;
        self
    }
    pub fn solid(mut self) -> Thing {
        self.solid = true;
        self
    }
}
pub fn ball(k: i32, p: V3, r: f32, c: Color32) -> Thing {
    body(k, Shape::Ball, p, v(r, r, r) * 2.0, c)
}
pub fn cube(k: i32, p: V3, d: V3, c: Color32) -> Thing {
    body(k, Shape::Cube, p, d, c)
}
pub fn body(k: i32, s: Shape, p: V3, d: V3, c: Color32) -> Thing {
    Thing { id: 0, k, p, v: O, d, s, c, yaw: 0.0, g: 0.0, age: 0, a: 0.0, n: 0, o: 99, gone: false, solid: false }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Floor {
    None,
    Disc(f32),
    Rect(f32, f32),
    /// Squares of this size from `grid`, `gw` wide and `gh` deep. Below 0 is a hole.
    Tiles(f32),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Fx {
    Burst,
    Text(i32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Hero,
    OnBall,
    Ship,
    Car,
    Boat,
    Tank,
    Sight,
    None,
}

pub struct W {
    pub mini: &'static Mini,
    pub t: i32,
    pub end: Option<i32>,
    pub h: Vec<Hero>,
    pub things: Vec<Thing>,
    pub fx: Vec<(V3, Color32, i32, Fx)>,
    pub floor: Floor,
    pub grid: Vec<i32>,
    pub gw: usize,
    pub gh: usize,
    /// How high a tile of this value stands.
    pub tall: fn(i32) -> f32,
    /// Falling is the end, or back to the start.
    pub back: bool,
    pub speed: f32,
    pub grip: f32,
    pub jump: f32,
    pub gravity: f32,
    pub bounce: f32,
    pub r: f32,
    /// Heroes push each other.
    pub push: bool,
    /// Nobody leaves this field.
    pub fence: Option<(f32, f32)>,
    pub look: Body,
    pub theme: usize,
    pub cam: super::render::Cam,
    /// Looks at the hero of this screen, along these directions.
    pub follow: V3,
    pub text: String,
    pub s: [f32; 8],
    pub q: Vec<i32>,
    pub stop: bool,
    pub rng: Rng,
    ids: u32,
}

pub const G: f32 = 20.0;
fn flat(_: i32) -> f32 {
    0.0
}

impl W {
    /// Robots, if nobody says how many: they fill up to four, and make teams even.
    pub fn robots(people: usize) -> usize {
        match people { 0..=4 => 4 - people, _ => 6usize.saturating_sub(people) }
    }
    pub fn new(mini: &'static Mini, people: usize, robots: usize, level: Level, seed: u64) -> W {
        let mut rng = Rng::new(seed);
        // Nobody can win alone.
        let n = (people + robots).clamp(2, MOST);
        let h = (0..n)
            .map(|i| Hero {
                p: O, v: O, face: v(0.0, 0.0, 1.0), home: O, on: true, out: None, fin: None, score: 0, bot: i >= people,
                skill: { let x = rng.below(50) as f32 / 100.0; level.skill(x, &mut rng) }, insane: level == Level::Insane && !CALM.contains(&mini.id), i: In::default(), tap: false, flick: None, was: false, fist: 0, stun: 0,
                a: 0.0, b: 0.0, c: 0.0, k: 0, wait: 0, aim: O, tag: String::new(), far: 0.0,
            })
            .collect();
        let mut w = W {
            mini, t: -READY, end: None, h, things: vec![], fx: vec![], floor: Floor::Disc(7.0), grid: vec![], gw: 0, gh: 0, tall: flat,
            back: false, speed: 5.0, grip: 0.3, jump: 0.0, gravity: G, bounce: 0.3, r: 0.45, push: true, fence: None, look: Body::Hero, theme: 0,
            cam: super::render::Cam { c: v(0.0, 0.0, 0.4), half: v(7.4, 1.0, 7.0), pitch: 0.9 }, follow: O, text: String::new(), s: [0.0; 8], q: vec![], stop: false, rng, ids: 0,
        };
        w.ring(4.5);
        (mini.start)(&mut w);
        w.settle();
        // Nobody begins inside a wall.
        for i in 0..w.n() {
            if let (Floor::Tiles(_), Some(c)) = (w.floor, w.cell(w.h[i].p)) && w.grid[c] > 0 && (w.tall)(w.grid[c]) > w.h[i].p.y + 0.3 {
                w.grid[c] = 0;
            }
        }
        w.h.iter_mut().for_each(|h| {
            h.home = h.p;
            h.aim = h.p;
        });
        w
    }

    // For the games -----------------------------------------------------------------------

    pub fn n(&self) -> usize {
        self.h.len()
    }
    pub fn rnd(&mut self) -> f32 {
        self.rng.below(10_000) as f32 / 10_000.0
    }
    /// From -k to k.
    pub fn both(&mut self, k: f32) -> f32 {
        (self.rnd() * 2.0 - 1.0) * k
    }
    pub fn pick(&mut self, n: usize) -> usize {
        self.rng.below(n.max(1))
    }
    pub fn chance(&mut self, k: f32) -> bool {
        self.rnd() < k
    }
    pub fn every(&self, secs: f32) -> bool {
        self.t % ((secs * HZ as f32) as i32).max(1) == 0
    }
    pub fn secs(&self) -> f32 {
        self.t as f32 * DT
    }
    pub fn view(&mut self, c: V3, half: V3, pitch: f32) {
        self.cam = super::render::Cam { c, half, pitch };
    }
    /// Everybody in a circle, with smaller ones inside if there are too many for one.
    pub fn ring(&mut self, r: f32) {
        let gap = self.r * 2.3;
        let room = |r: f32| ((r * TAU / gap) as usize).max(1);
        let mut left = self.n();
        let mut rings = vec![];
        let mut at = r;
        while left > 0 && at > gap * 0.5 {
            let k = room(at).min(left);
            rings.push((at, k));
            left -= k;
            at -= gap;
        }
        rings[0].1 += left;
        let mut i = 0;
        for (r, n) in rings {
            for k in 0..n {
                self.h[i].p = dir((k as f32 + 0.5) / n as f32 * TAU) * r;
                self.h[i].face = -self.h[i].p.unit();
                i += 1;
            }
        }
    }
    /// One circle, however many there are.
    pub fn circle(&mut self, r: f32) {
        let n = self.n() as f32;
        for (i, h) in self.h.iter_mut().enumerate() {
            h.p = dir((i as f32 + 0.5) / n * TAU) * r;
            h.face = -h.p.unit();
        }
    }
    /// A row that stays between -half and half: if it gets too long, there are more rows behind it.
    pub fn crowd(&mut self, z: f32, gap: f32, half: f32, deep: f32) {
        let n = self.n();
        if (n - 1) as f32 * gap <= half * 2.0 {
            return self.row(z, gap);
        }
        let gap = gap.min(0.95);
        let per = (half * 2.0 / gap) as usize + 1;
        for i in 0..n {
            let (k, row) = (i % per, i / per);
            let m = per.min(n - row * per);
            self.h[i].p = v((k as f32 - (m as f32 - 1.0) / 2.0) * gap, 0.0, z + row as f32 * deep);
        }
    }
    /// A row that gets closer together instead, for those who do not push each other.
    pub fn squeeze(&mut self, z: f32, gap: f32, half: f32) {
        self.row(z, gap.min(half * 2.0 / (self.n() - 1) as f32));
    }
    /// How much of a row can be seen. Beyond that the picture goes along with the own hero.
    pub fn wide(&mut self, gap: f32) -> f32 {
        if self.n() > 8 {
            self.follow.x = 1.0;
        }
        self.n().min(8) as f32 * gap / 2.0
    }
    /// Things for six come more often if there are more: steps between them.
    pub fn often(&self, steps: i32) -> i32 {
        (steps * 6 / self.n().max(6) as i32).max(2)
    }
    /// And there are more of them.
    pub fn more(&self, k: usize) -> usize {
        k * self.n().max(6) / 6
    }
    /// How much larger a field has to be for so many.
    pub fn big(&self) -> f32 {
        (self.n() as f32 / 10.0).sqrt().max(1.0)
    }
    /// Pushes apart who stands in somebody else at the start.
    fn settle(&mut self) {
        if !self.push || self.n() <= 6 {
            return;
        }
        for _ in 0..80 {
            for i in 0..self.n() {
                for j in i + 1..self.n() {
                    let d = (self.h[j].p - self.h[i].p).flat();
                    let gap = self.r * 2.02 - d.len();
                    if gap > 0.0 && (self.h[i].p.y - self.h[j].p.y).abs() < 0.5 {
                        let n = if d.len() < 1e-3 { dir(i as f32) } else { d.unit() };
                        self.h[i].p -= n * (gap / 2.0);
                        self.h[j].p += n * (gap / 2.0);
                    }
                }
                let p = self.h[i].p;
                let edge = self.r + 0.1;
                self.h[i].p = match (self.fence, self.floor) {
                    (Some((x, z)), _) => v(p.x.clamp(-x, x), p.y, p.z.clamp(-z, z)),
                    (_, Floor::Rect(x, z)) => v(p.x.clamp(edge - x, x - edge), p.y, p.z.clamp(edge - z, z - edge)),
                    (_, Floor::Disc(r)) if p.flat().len() > r - edge => p.flat().unit().at(0.0) * (r - edge) + v(0.0, p.y, 0.0),
                    _ => p,
                };
            }
        }
    }
    pub fn row(&mut self, z: f32, gap: f32) {
        let n = self.n() as f32;
        for (i, h) in self.h.iter_mut().enumerate() {
            h.p = v((i as f32 - (n - 1.0) / 2.0) * gap, 0.0, z);
        }
    }
    pub fn tiles(&mut self, gw: usize, gh: usize, size: f32, fill: i32) {
        (self.gw, self.gh, self.floor, self.grid) = (gw, gh, Floor::Tiles(size), vec![fill; gw * gh]);
    }
    pub fn size(&self) -> f32 {
        if let Floor::Tiles(s) = self.floor { s } else { 1.0 }
    }
    pub fn cell(&self, p: V3) -> Option<usize> {
        let s = self.size();
        let (x, z) = (p.x / s + self.gw as f32 / 2.0, p.z / s + self.gh as f32 / 2.0);
        (x >= 0.0 && z >= 0.0 && x < self.gw as f32 && z < self.gh as f32).then(|| x as usize + z as usize * self.gw)
    }
    pub fn mid(&self, i: usize) -> V3 {
        let s = self.size();
        v((i % self.gw) as f32 + 0.5 - self.gw as f32 / 2.0, 0.0, (i / self.gw) as f32 + 0.5 - self.gh as f32 / 2.0) * s
    }
    pub fn next_to(&self, i: usize) -> Vec<usize> {
        let (x, z) = (i % self.gw, i / self.gw);
        let mut o = vec![];
        if x > 0 { o.push(i - 1) }
        if x + 1 < self.gw { o.push(i + 1) }
        if z > 0 { o.push(i - self.gw) }
        if z + 1 < self.gh { o.push(i + self.gw) }
        o
    }
    /// The first step of the shortest way over tiles.
    pub fn route(&self, from: usize, ok: impl Fn(usize) -> bool, there: impl Fn(usize) -> bool) -> Option<usize> {
        let mut seen = vec![usize::MAX; self.grid.len()];
        let mut q = VecDeque::from([from]);
        seen[from] = from;
        while let Some(c) = q.pop_front() {
            if there(c) {
                let mut c = c;
                while seen[c] != from {
                    c = seen[c];
                }
                return Some(c);
            }
            for n in self.next_to(c) {
                if seen[n] == usize::MAX && ok(n) {
                    seen[n] = c;
                    q.push_back(n);
                }
            }
        }
        None
    }
    pub fn add(&mut self, mut t: Thing) {
        self.ids += 1;
        t.id = self.ids;
        self.things.push(t);
    }
    pub fn of(&self, k: i32) -> impl Iterator<Item = &Thing> {
        self.things.iter().filter(move |t| t.k == k && !t.gone)
    }
    pub fn get(&self, k: i32, f: impl Fn(&Thing) -> bool) -> Option<Thing> {
        self.of(k).find(|t| f(t)).cloned()
    }
    pub fn live(&self) -> Vec<usize> {
        // Somebody else comes first in every step, or the first player would win all ties.
        let n = self.n();
        (0..n).map(|i| (i + self.t.rem_euclid(n as i32) as usize) % n).filter(|i| self.h[*i].out.is_none() && self.h[*i].fin.is_none()).collect()
    }
    pub fn playing(&self, i: usize) -> bool {
        self.h[i].out.is_none() && self.h[i].fin.is_none()
    }
    pub fn burst(&mut self, p: V3, c: Color32) {
        self.fx.push((p, c, self.t, Fx::Burst));
    }
    pub fn out(&mut self, i: usize) {
        if self.h[i].out.is_none() {
            self.h[i].out = Some(self.t);
            self.burst(self.h[i].p, crate::theme::SEATS[i]);
        }
    }
    pub fn done(&mut self, i: usize) {
        self.h[i].fin.get_or_insert(self.t);
    }
    pub fn score(&mut self, i: usize, n: i32) {
        self.h[i].score += n;
        self.fx.push((self.h[i].p + v(0.0, 1.7, 0.0), crate::theme::SEATS[i], self.t, Fx::Text(n)));
    }
    pub fn stun(&mut self, i: usize, t: i32) {
        self.h[i].stun = self.h[i].stun.max(t);
    }
    pub fn knock(&mut self, i: usize, v: V3) {
        self.h[i].v += v;
        self.stun(i, 10);
    }
    /// The nearest other one that still plays.
    pub fn near(&self, i: usize) -> Option<usize> {
        let p = self.h[i].p;
        self.live().into_iter().filter(|j| *j != i).min_by(|a, b| (self.h[*a].p - p).len().total_cmp(&(self.h[*b].p - p).len()))
    }
    pub fn close(&self, p: V3, r: f32) -> Option<usize> {
        self.live().into_iter().find(|i| (self.h[*i].p - p).flat().len() < r)
    }
    /// The nearest thing of a kind.
    pub fn thing(&self, k: i32, p: V3) -> Option<&Thing> {
        self.of(k).min_by(|a, b| (a.p - p).flat().len().total_cmp(&(b.p - p).flat().len()))
    }
    /// The button went down.
    pub fn hit(&self, i: usize) -> bool {
        self.h[i].tap && self.h[i].stun <= 0
    }

    // For robots --------------------------------------------------------------------------

    pub fn to(&self, i: usize, p: V3) -> V3 {
        let d = (p - self.h[i].p).flat();
        if d.len() < 0.2 { O } else { d.unit() }
    }
    /// Presses about this many times a second.
    pub fn mash(&mut self, i: usize, rate: f32) -> bool {
        let k = rate * DT * (0.7 + 0.6 * self.h[i].skill);
        !self.h[i].was && self.chance(k * 1.6)
    }
    /// Walks around without a plan.
    pub fn stroll(&mut self, i: usize, r: f32) -> V3 {
        if self.h[i].wait <= 0 || (self.h[i].aim - self.h[i].p).flat().len() < 0.4 {
            self.h[i].aim = v(self.both(r), 0.0, self.both(r));
            self.h[i].wait = 40 + self.pick(50) as i32;
        }
        self.to(i, self.h[i].aim)
    }
    /// Runs into the nearest other one, but keeps away from the edge.
    pub fn charge(&mut self, i: usize, edge: f32) -> V3 {
        let p = self.h[i].p + self.h[i].v * 0.25;
        let far = if let Floor::Rect(x, z) = self.floor { (p.x.abs() / x).max(p.z.abs() / z) * edge } else { p.flat().len() };
        if far > edge * (0.62 + 0.2 * self.h[i].skill) {
            return -p.flat().unit();
        }
        self.near(i).map_or(O, |j| self.to(i, self.h[j].p + self.h[j].v * 0.2))
    }
    /// Away from things that come close, else a little around the middle.
    pub fn dodge(&mut self, i: usize, k: i32, r: f32) -> V3 {
        let p = self.h[i].p;
        let mut d = O;
        for t in self.of(k) {
            let soon = t.p + t.v * 0.35;
            let q = (p - soon).flat();
            if q.len() < r {
                // Out of its way, not along it.
                let way = t.v.flat().unit();
                let aside = q - way * q.dot(way);
                d += (if way.len() > 0.1 { aside.unit() + q.unit() * 0.3 } else { q.unit() }) * (r - q.len() + 0.1);
            }
        }
        if d.len() < 0.05 { self.to(i, p * 0.5) * if p.len() > 2.5 { 1.0 } else { 0.0 } } else { (d.unit() - p * 0.08).unit() }
    }

    // Moving ------------------------------------------------------------------------------

    /// The floor below a point; nothing far below.
    pub fn ground(&self, p: V3) -> f32 {
        let base = match self.floor {
            Floor::None => -99.0,
            Floor::Disc(r) => if p.flat().len() <= r { 0.0 } else { -99.0 },
            Floor::Rect(x, z) => if p.x.abs() <= x && p.z.abs() <= z { 0.0 } else { -99.0 },
            Floor::Tiles(_) => self.cell(p).map_or(-99.0, |c| if self.grid[c] < 0 { -99.0 } else { (self.tall)(self.grid[c]) }),
        };
        self.things.iter().filter(|t| t.solid && !t.gone && (p.x - t.p.x).abs() < t.d.x / 2.0 + 0.15 && (p.z - t.p.z).abs() < t.d.z / 2.0 + 0.15).map(|t| t.p.y + t.d.y / 2.0).filter(|y| *y <= p.y + 0.3).fold(base, f32::max)
    }
    /// All heroes walk, jump, fall and push each other.
    pub fn walk(&mut self) {
        for i in 0..self.n() {
            if !self.playing(i) {
                continue;
            }
            let free = self.h[i].stun <= 0;
            let wish = if free { self.h[i].i.d * (self.speed * if self.h[i].bot && self.h[i].insane { 1.12 } else { 1.0 }) } else { O };
            let grip = if !free { self.grip * 0.25 } else if self.h[i].on { self.grip } else { self.grip * 0.45 };
            let mut h = std::mem::take(&mut self.h[i].v);
            h += (wish - h).flat() * grip;
            let p = self.h[i].p;
            if self.jump > 0.0 && self.h[i].on && self.hit(i) {
                h.y = self.jump;
            }
            // Carried along by what is below.
            let under = self.things.iter().find(|t| t.solid && !t.gone && self.h[i].on && (p.y - t.p.y - t.d.y / 2.0).abs() < 0.12 && (p.x - t.p.x).abs() < t.d.x / 2.0 + 0.15 && (p.z - t.p.z).abs() < t.d.z / 2.0 + 0.15).map(|t| t.v);
            h.y -= self.gravity * DT;
            let step = (h + under.map_or(O, |u| u.flat())) * DT;
            let mut q = p + step;
            // Higher tiles are walls.
            if let Floor::Tiles(_) = self.floor {
                let wall = |x: f32, z: f32| [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().any(|(a, b)| self.cell(v(x + a * self.r * 0.75, 0.0, z + b * self.r * 0.75)).is_some_and(|c| self.grid[c] >= 0 && (self.tall)(self.grid[c]) > p.y + 0.32));
                if wall(q.x, p.z) && !wall(p.x, p.z) {
                    q.x = p.x;
                }
                if wall(q.x, q.z) && !wall(q.x, p.z) {
                    q.z = p.z;
                }
            }
            if let Some((x, z)) = self.fence {
                if q.x.abs() > x {
                    q.x = q.x.clamp(-x, x);
                    h.x = -h.x * self.bounce;
                }
                if q.z.abs() > z {
                    q.z = q.z.clamp(-z, z);
                    h.z = -h.z * self.bounce;
                }
            }
            let g = self.ground(v(q.x, p.y, q.z));
            let on = q.y <= g && h.y <= 0.01 && p.y >= g - 0.35;
            if on {
                (q.y, h.y) = (g, 0.0);
            }
            let me = &mut self.h[i];
            (me.p, me.v, me.on) = (q, h, on);
            if free && me.i.d != O {
                me.face = me.i.d;
            }
            if q.y < -5.0 {
                if self.back { self.again(i) } else { self.out(i) }
            }
        }
        if self.push {
            self.shove();
        }
    }
    /// Back to the start.
    pub fn again(&mut self, i: usize) {
        let h = &mut self.h[i];
        (h.p, h.v, h.on, h.stun) = (h.home, O, true, 15);
    }
    /// Pairs that touched, after pushing them apart.
    pub fn shove(&mut self) -> Vec<(usize, usize)> {
        let mut all = vec![];
        let l = self.live();
        for (x, &i) in l.iter().enumerate() {
            for &j in &l[x + 1..] {
                let d = (self.h[j].p - self.h[i].p).flat();
                let gap = d.len();
                if gap >= self.r * 2.0 || (self.h[i].p.y - self.h[j].p.y).abs() > 1.0 {
                    continue;
                }
                let n = if gap < 1e-3 { dir(i as f32) } else { d.unit() };
                let push = n * ((self.r * 2.0 - gap) / 2.0);
                self.h[i].p -= push;
                self.h[j].p += push;
                let k = (self.h[i].v - self.h[j].v).dot(n);
                if k > 0.0 {
                    let k = n * (k * (1.0 + self.bounce) / 2.0);
                    self.h[i].v -= k;
                    self.h[j].v += k;
                }
                all.push((i, j));
            }
        }
        all
    }
    /// Forward with all the strength, with a pause between.
    pub fn dash(&mut self, k: f32) {
        for i in self.live() {
            self.h[i].b -= 1.0;
            if self.h[i].b <= 0.0 && self.hit(i) {
                let f = self.h[i].face;
                self.h[i].v += f * k;
                self.h[i].b = 30.0;
            }
        }
    }
    /// Balls that bounce off each other and off heroes, for football and the like.
    pub fn kick(&mut self, k: i32, force: f32) -> Vec<usize> {
        let mut who = vec![];
        for i in self.live() {
            let (p, hv, a) = (self.h[i].p, self.h[i].v, self.h[i].i.a);
            for t in self.things.iter_mut().filter(|t| t.k == k) {
                let d = (t.p - p).flat();
                let r = t.d.x / 2.0 + self.r;
                if d.len() < r && (t.p.y - p.y).abs() < r + 0.6 {
                    let n = d.unit();
                    t.p += n * (r - d.len());
                    let go = (hv - t.v).dot(n);
                    if go > 0.0 {
                        t.v += n * (go * 1.2 + if a { force } else { 0.0 });
                    }
                    who.push(i);
                }
            }
        }
        who
    }

    pub fn fists(&self) -> bool {
        FISTS.contains(&self.mini.id)
    }
    /// The button hits whoever stands in front, and throws them back.
    fn punch(&mut self) {
        for i in self.live() {
            self.h[i].fist -= 1;
            let (p, f) = (self.h[i].p, self.h[i].face);
            let front: Vec<usize> = self.live().into_iter().filter(|j| {
                let d = self.h[*j].p - p;
                *j != i && d.flat().len() < self.r * 2.0 + 0.75 && d.y.abs() < 1.0 && d.flat().unit().dot(f) > 0.4
            }).collect();
            if self.h[i].bot && !front.is_empty() && self.h[i].fist < -20 {
                let k = 0.07 * self.h[i].skill + if self.h[i].skill > 0.86 { 0.06 } else { 0.0 } + if self.h[i].insane { 0.12 } else { 0.0 };
                self.h[i].tap |= self.chance(k);
            }
            if !self.hit(i) || self.h[i].fist > 0 {
                continue;
            }
            self.h[i].fist = 20;
            let k = if self.look == Body::OnBall { 5.0 } else { 9.0 };
            self.h[i].v += f * (k * 0.3);
            for j in front {
                let d = ((self.h[j].p - p).flat().unit() + f).unit();
                self.knock(j, d * k);
            }
        }
    }

    // The clock ---------------------------------------------------------------------------

    pub fn step(&mut self) {
        self.t += 1;
        for i in 0..self.n() {
            if self.h[i].bot && self.t > 0 && self.end.is_none() && self.playing(i) {
                self.h[i].wait -= 1 + (self.h[i].insane && self.t % 2 == 0) as i32;
                let (mut d, a) = (self.mini.bot)(self, i);
                if self.h[i].skill < CLUMSY {
                    // Now and then it stands there and thinks.
                    d = if (self.t + i as i32 * 37) % 100 < 14 { O } else { d * 0.85 };
                }
                self.set(i, d, a);
            }
        }
        if self.t > 0 && self.end.is_none() {
            if self.fists() {
                self.punch();
            }
            (self.mini.tick)(self);
            self.move_things();
            if self.over() {
                self.end = Some(self.t);
                self.text.clear();
            }
        } else if self.end.is_some() {
            // The winners jump for joy.
            for i in 0..self.n() {
                self.h[i].v = O;
            }
        }
        let t = self.t;
        self.fx.retain(|f| t - f.2 < 40);
        for h in &mut self.h {
            h.stun -= 1;
            h.was = h.i.a;
            (h.tap, h.flick) = (false, None);
        }
    }
    pub fn move_things(&mut self) {
        for t in &mut self.things {
            t.v.y -= t.g * DT;
            t.p += t.v * DT;
            t.age += 1;
        }
        self.things.retain(|t| !t.gone && t.p.y > -40.0);
    }
    fn over(&self) -> bool {
        let left = self.live().len();
        let first = self.h.iter().filter_map(|h| h.fin).min();
        self.stop
            || self.t >= self.mini.secs * HZ
            || match self.mini.goal {
                Goal::Last => left <= 1,
                Goal::Most => left == 0,
                Goal::First => left == 0 || first.is_some_and(|f| self.t > f + 12 * HZ),
            }
    }
    pub fn set(&mut self, i: usize, d: V3, a: bool) {
        let h = &mut self.h[i];
        let side = |d: V3| if d == O { None } else if d.x.abs() > d.z.abs() { Some(if d.x > 0.0 { 1 } else { 0 }) } else { Some(if d.z < 0.0 { 2 } else { 3 }) };
        if side(d).is_some() && side(d) != side(h.i.d) {
            h.flick = side(d);
        }
        if a && !h.i.a {
            h.tap = true;
        }
        h.i = In { d, a };
    }
    fn worth(&self, i: usize) -> f32 {
        let h = &self.h[i];
        match self.mini.goal {
            Goal::Last => h.out.map_or(1e6, |t| t as f32) + h.score as f32 * 1e-3,
            Goal::Most => h.score as f32,
            Goal::First => h.fin.map_or(h.far * 1e-2, |t| 1e6 - t as f32),
        }
    }
    /// 1 is the first; equals share a place.
    pub fn place(&self, i: usize) -> usize {
        1 + (0..self.n()).filter(|j| self.worth(*j) > self.worth(i)).count()
    }
    pub fn over_for_good(&self) -> bool {
        self.end.is_some_and(|e| self.t >= e + AFTER)
    }
    /// Something that changes if anything does, to compare devices.
    pub fn sum(&self) -> u64 {
        let mut s = self.t as u64;
        let mut add = |f: f32| s = s.wrapping_mul(1_099_511_628_211) ^ f.to_bits() as u64;
        self.h.iter().for_each(|h| [h.p.x, h.p.y, h.p.z, h.a, h.b, h.score as f32].into_iter().for_each(&mut add));
        self.things.iter().for_each(|t| [t.p.x, t.p.y, t.p.z].into_iter().for_each(&mut add));
        s
    }
}
