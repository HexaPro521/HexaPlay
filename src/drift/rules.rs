//! The rules of the race, from HexaGames but for several players at once: drifting that charges a boost, ramps to
//! jump from and things to knock over. The same on every device: only basic operations and square roots.

use super::art::hash;
use super::tracks::{Level, Lift};
use crate::theme::MOST;

pub const STEP: f32 = 1.0 / 60.0;
pub const LAPS: u32 = 10;
/// Beside the road there is this much room before the rail.
pub const ROOM: f32 = 7.0;
/// Seconds before the start, for choosing a car. The last three are counted.
pub const COUNT: f32 = 9.0;
/// Seconds that the others have once the first player is through, and the longest race.
pub const REST: f32 = 40.0;
const LONGEST: f32 = 1500.0;
const TOP: f32 = 40.0;
/// So long a drift has to be for a small and a large boost.
pub const CHARGE: [f32; 2] = [0.5, 1.3];
const FALL: f32 = 18.0;

/// What the leader has chosen for a race.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    /// 0 to 2, 3 for some of each, or 4 for the best.
    pub hard: usize,
    pub laps: u32,
    pub people: usize,
    pub bots: usize,
    pub drift: bool,
    /// Cones, barrels and boulders on the road.
    pub things: bool,
    /// Strips on the road that give a boost.
    pub pads: bool,
    /// Hard hits throw the cars over.
    pub crash: bool,
    /// Who crashes is out of the race.
    pub once: bool,
    /// Crashed cars spin and slide, and take others with them, but do not turn over.
    pub slide: bool,
    pub rain: bool,
    /// The other way round.
    pub back: bool,
    /// Turns the places at the start.
    pub seed: u64,
}
impl Default for Setup {
    fn default() -> Setup {
        Setup { hard: 1, laps: 3, people: 1, bots: 5, drift: true, things: false, pads: true, crash: true, once: false, slide: false, rain: false, back: false, seed: 0 }
    }
}
/// What a kind of car does better or worse than the first one.
pub struct Make {
    pub name: &'static str,
    pub about: &'static str,
    top: f32,
    push: f32,
    grip: f32,
    /// How fast a drift charges its boost.
    charge: f32,
    /// How fast it goes beside the road.
    off: f32,
}
pub const MAKES: [Make; 4] = [
    Make { name: "All-rounder", about: "Good at everything", top: 1.0, push: 1.0, grip: 1.0, charge: 1.0, off: 16.0 },
    Make { name: "Sprinter", about: "The fastest, but slow to start and it slides", top: 1.06, push: 0.88, grip: 0.92, charge: 1.0, off: 14.0 },
    Make { name: "Drifter", about: "Its drifts earn a boost sooner", top: 0.98, push: 1.05, grip: 0.98, charge: 1.45, off: 16.0 },
    Make { name: "Rally car", about: "Holds the road well, and grass hardly slows it", top: 0.97, push: 1.1, grip: 1.12, charge: 0.95, off: 29.0 },
];
/// A ramp on the road: where it begins, and how far to the right its middle is.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub s: f32,
    pub side: f32,
    /// From 0 to 4, and for boosters one of `BOOSTERS`.
    pub size: usize,
    pub kind: usize,
}
/// How long and high a ramp is, and half of its width, for each size.
pub const RAMPS: [[f32; 3]; 5] = [[6.0, 1.0, 2.7], [9.0, 1.9, 2.7], [12.0, 2.9, 3.1], [16.0, 4.2, 3.5], [21.0, 6.0, 4.0]];
impl Ramp {
    pub fn form(&self) -> [f32; 3] {
        RAMPS[self.size]
    }
}
/// How much stronger or weaker than others a booster is, for each speed.
const SPEEDS: [f32; 5] = [-0.45, 0.0, 0.5, 1.0, 1.6];
/// What a gate adds to the speed at once, and how fast a pad throws a car up.
const GATES: [f32; 5] = [4.0, 7.0, 11.0, 16.0, 22.0];
const JUMPS: [f32; 5] = [7.0, 9.0, 11.5, 14.0, 17.0];
/// A gate also counts for who flies through it, up to here.
pub const GATE: f32 = 7.0;
/// How long a boost strip is, and half of its width.
pub const PAD: [f32; 2] = [6.0, 1.9];
/// How high the ramps are at a place, and the ramp there.
fn floor(ramps: &[Ramp], all: f32, s: f32, side: f32) -> (f32, Option<Ramp>) {
    ramps.iter().map(|r| (r, (s - r.s).rem_euclid(all))).find(|(r, on)| *on < r.form()[0] && (side - r.side).abs() < r.form()[2]).map_or((0.0, None), |(r, on)| (on / r.form()[0] * r.form()[1], Some(*r)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Cone,
    Barrel,
    Tyres,
    Crate,
    /// Too heavy to move.
    Boulder,
}
/// Something that lies on the road.
#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub at: At,
    /// Where it was put, along the road and to its right. Once it was hit, this no longer counts.
    s: f32,
    side: f32,
    pub hit: bool,
    pub up: f32,
    go: At,
    rise: f32,
    /// Where it points to, and how far it has tipped over.
    pub turn: f32,
    pub tip: f32,
}

type At = [f32; 2];
fn minus(a: At, b: At) -> At {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: At, b: At) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: At) -> f32 {
    dot(a, a).sqrt()
}
/// To the right of a direction.
pub fn right(d: At) -> At {
    [d[1], -d[0]]
}
/// Sine and cosine, right to five places.
pub fn turned(a: f32) -> (f32, f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let sin = |a: f32| {
        let x = wrap(a);
        let x = if x > FRAC_PI_2 { PI - x } else if x < -FRAC_PI_2 { -PI - x } else { x };
        let q = x * x;
        x * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0))))
    };
    (sin(a), sin(a + FRAC_PI_2))
}
/// Where a direction points to, as `turned` takes it.
pub fn angle(d: At) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (a, b) = (d[0].abs(), d[1].abs());
    if a.max(b) < 1e-9 {
        return 0.0;
    }
    let k = a.min(b) / a.max(b);
    let q = k * k;
    let r = ((-0.046_496_475 * q + 0.159_314_22) * q - 0.327_622_76) * q * k + k;
    let r = if a > b { FRAC_PI_2 - r } else { r };
    let r = if d[1] < 0.0 { PI - r } else { r };
    if d[0] < 0.0 { -r } else { r }
}
/// What is left after fading away for `x`.
fn fade(x: f32) -> f32 {
    1.0 / (1.0 + x * (1.0 + x / 2.0 * (1.0 + x / 3.0 * (1.0 + x / 4.0))))
}
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// The middle of the road, a point about every two metres.
#[derive(Clone, Debug)]
pub struct Track {
    pub at: Vec<At>,
    pub dir: Vec<At>,
    /// How sharp it turns there: to the right above zero.
    pub bend: Vec<f32>,
    /// How high it is.
    pub up: Vec<f32>,
    /// From one point to the next.
    pub gap: f32,
}
impl Track {
    pub fn new(l: &Level) -> Track {
        let p: Vec<At> = l.way.iter().map(|(x, z)| [x * 10.0, z * 10.0]).collect();
        let n = p.len();
        let (mut fine, mut high) = (vec![], vec![]);
        let lift = |i: usize| l.ups.get(i % n).copied().unwrap_or(0.0);
        for i in 0..n {
            let [a, b, c, d] = [p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]];
            for k in 0..60 {
                let t = k as f32 / 60.0;
                high.push(lift(i) + (lift(i + 1) - lift(i)) * t * t * (3.0 - 2.0 * t));
                fine.push([0, 1].map(|j| 0.5 * (2.0 * b[j] + (c[j] - a[j]) * t + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t)));
            }
        }
        let m = fine.len();
        let all: f32 = (0..m).map(|i| len(minus(fine[(i + 1) % m], fine[i]))).sum();
        let count = (all / 2.0).round() as usize;
        let gap = all / count as f32;
        let (mut at, mut up, mut gone) = (vec![], vec![], 0.0);
        for i in 0..m {
            let (a, b) = (fine[i], fine[(i + 1) % m]);
            let l = len(minus(b, a));
            while at.len() < count && at.len() as f32 * gap < gone + l {
                let t = (at.len() as f32 * gap - gone) / l;
                at.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                up.push(high[i] + (high[(i + 1) % m] - high[i]) * t);
            }
            gone += l;
        }
        let n = at.len();
        // Sharp corners become rounder, so that the rail inside them has room.
        for _ in 0..90 {
            at = (0..n).map(|i| [0, 1].map(|j| (at[(i + n - 1) % n][j] + 2.0 * at[i][j] + at[(i + 1) % n][j]) / 4.0)).collect();
            up = (0..n).map(|i| (up[(i + n - 1) % n] + 2.0 * up[i] + up[(i + 1) % n]) / 4.0).collect();
        }
        let gap = (0..n).map(|i| len(minus(at[(i + 1) % n], at[i]))).sum::<f32>() / n as f32;
        let dir: Vec<At> = (0..n)
            .map(|i| {
                let d = minus(at[(i + 1) % n], at[(i + n - 1) % n]);
                let l = len(d);
                [d[0] / l, d[1] / l]
            })
            .collect();
        let bend = (0..n).map(|i| wrap(angle(dir[(i + 3) % n]) - angle(dir[(i + n - 3) % n])) / (6.0 * gap)).collect();
        Track { at, dir, bend, up, gap }
    }
    /// How much it goes up there, for each metre ahead.
    pub fn slope(&self, i: usize) -> f32 {
        let n = self.at.len();
        (self.up[(i + 1) % n] - self.up[(i + n - 1) % n]) / (2.0 * self.gap)
    }
    pub fn long(&self) -> f32 {
        self.at.len() as f32 * self.gap
    }
    /// The place on the road at a distance from the start, and its direction.
    pub fn spot(&self, s: f32) -> (At, At) {
        let t = s.rem_euclid(self.long()) / self.gap;
        let (i, k, n) = (t as usize % self.at.len(), t.fract(), self.at.len());
        let (a, b) = (self.at[i], self.at[(i + 1) % n]);
        ([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k], self.dir[i])
    }
    /// Ramps where the road stays straight for the flight, on one side and then the other.
    pub fn ramps(&self, l: &Level) -> Vec<Ramp> {
        let (n, all) = (self.at.len(), self.long());
        let side = |i: usize| [-0.45, 0.45, 0.0][i % 3] * l.half;
        if let Some(own) = &l.ramps {
            return own
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let size = r.size.min(4) as usize;
                    // Not wider than the road, and a gate is in its middle.
                    let room = (l.half - RAMPS[size][2]).max(0.0);
                    Ramp { s: r.at * all, side: if r.kind == 1 { 0.0 } else { side(i).clamp(-room, room) }, size, kind: r.kind as usize }
                })
                .collect();
        }
        // How much the road turns from before the ramp until after the landing.
        let turns = |i: usize| (0..38).map(|k| self.bend[(i + n + k - 6) % n].abs()).fold(0.0, f32::max);
        let mut best: Vec<(f32, usize)> = ((30.0 / self.gap) as usize..n - (60.0 / self.gap) as usize).map(|i| (turns(i), i)).collect();
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        let most = ((all / 600.0) as usize).max(4);
        let mut out: Vec<usize> = vec![];
        for (b, i) in best {
            if out.len() < most && (b < 1.0 / 95.0 || out.is_empty()) && out.iter().all(|o| o.abs_diff(i) as f32 * self.gap > 170.0) {
                out.push(i);
            }
        }
        out.sort();
        out.iter().enumerate().map(|(k, i)| Ramp { s: *i as f32 * self.gap, side: side(k), size: 1, kind: 0 }).collect()
    }
    /// Boost strips, away from the ramps: where the road is straight, on the other side than the ramp before.
    pub fn pads(&self, l: &Level, ramps: &[Ramp]) -> Vec<Ramp> {
        let (n, all) = (self.at.len(), self.long());
        let side = |i: usize| [0.4, -0.4][i % 2] * l.half;
        if let Some(own) = &l.pads {
            return own
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let size = r.size.min(4) as usize;
                    // Not wider than the road, and a gate is in its middle.
                    let room = (l.half - PAD[1]).max(0.0);
                    Ramp { s: r.at * all, side: if r.kind == 1 { 0.0 } else { side(i).clamp(-room, room) }, size, kind: r.kind as usize }
                })
                .collect();
        }
        let free = |i: usize| ramps.iter().all(|r| !(0.0..130.0).contains(&(i as f32 * self.gap - r.s + 35.0).rem_euclid(all)));
        let turns = |i: usize| (0..24).map(|k| self.bend[(i + k) % n].abs()).fold(0.0, f32::max);
        let mut best: Vec<(f32, usize)> = ((60.0 / self.gap) as usize..n - (30.0 / self.gap) as usize).filter(|i| free(*i)).map(|i| (turns(i), i)).collect();
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        let most = ((all / 600.0) as usize).max(4);
        let mut out: Vec<usize> = vec![];
        for (_, i) in best {
            if out.len() < most && out.iter().all(|o| o.abs_diff(i) as f32 * self.gap > 140.0) {
                out.push(i);
            }
        }
        out.sort();
        out.iter().enumerate().map(|(k, i)| Ramp { s: *i as f32 * self.gap, side: side(k), size: 1, kind: 0 }).collect()
    }
    /// The nearest point of the road close to `hint`, how far along it is, and how far to its right.
    pub fn near(&self, p: At, hint: usize) -> (usize, f32, f32) {
        let n = self.at.len();
        let far = |i: usize| len(minus(p, self.at[i]));
        let i = (0..25).map(|k| (hint + n + k - 12) % n).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(hint);
        let d = minus(p, self.at[i]);
        (i, i as f32 * self.gap + dot(d, self.dir[i]), dot(d, right(self.dir[i])))
    }
    /// How far it is to the road from anywhere.
    pub fn away(&self, p: At) -> f32 {
        self.at.iter().map(|a| dot(minus(p, *a), minus(p, *a))).fold(f32::MAX, f32::min).sqrt()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub gas: bool,
    pub brake: bool,
    /// From -1 to 1, to the right.
    pub steer: f32,
    /// The car slides while it is steered.
    pub drift: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Car {
    /// A robot drives, from the start or because somebody left.
    pub bot: bool,
    /// What its player holds, and how far that has turned the steering by now.
    pub keys: Drive,
    hand: f32,
    /// How much its player slid, the lap, when that began, and the fastest one.
    pub points: f32,
    pub lap: u32,
    began: f32,
    pub best: Option<f32>,
    pub at: At,
    pub go: At,
    /// Where it points to.
    pub yaw: f32,
    pub steer: f32,
    /// To which side it drifts, or 0, and for how long.
    pub drift: f32,
    pub held: f32,
    /// Seconds of boost that are left.
    pub boost: f32,
    /// How much stronger than others this boost is.
    kick: f32,
    /// The point of the road next to it, how far it has come, and how far it is to the right.
    pub next: usize,
    pub done: f32,
    pub side: f32,
    /// How far its wheels have turned.
    pub wheel: f32,
    pub end: Option<f32>,
    /// How high it is over the ground, how fast it rises, and for how long it has been in the air.
    pub up: f32,
    rise: f32,
    pub air: Option<f32>,
    /// Which of `MAKES` it is.
    pub make: usize,
    /// How much faster than at first it can go by now. It grows on the straight, and falls in curves.
    pub pace: f32,
    /// How fast a hit makes it turn.
    pub spin: f32,
    /// How far it has rolled over, how fast, and whether over its nose and not its side.
    pub tumble: f32,
    roll: f32,
    pub over: bool,
    /// Seconds until it drives again after a crash, and until it can crash again.
    pub wreck: f32,
    safe: f32,
    /// When it crashes, it slides and does not turn over.
    pub flat: bool,
    /// Who threw it over, or began the chain of cars that hit it.
    pub by: Option<usize>,
    /// When it crashed out of the race.
    pub out: Option<f32>,
    /// How fast it turns, and how much it still slides after a drift.
    rate: f32,
    loose: f32,
    /// How hard it met the rail in this step.
    struck: f32,
    /// Dents before, behind, left and right, up to 1.
    pub dents: [f32; 4],
}
/// A hit, for the sparks and pieces: how fast, and whether the car crashed.
#[derive(Clone, Copy, Debug)]
pub struct Bump {
    pub car: usize,
    pub at: At,
    pub go: At,
    pub up: f32,
    pub power: f32,
    pub wreck: bool,
}
/// So much faster it can go after each second, up to the last number, and so much slower after each second in a curve.
const PACE: [f32; 3] = [1.3, 5.0, 32.0];
/// How much faster a boost makes a car, and how hard it pushes.
const KICK: [f32; 2] = [24.0, 52.0];
impl Car {
    pub fn front(&self) -> At {
        turned(self.yaw).into()
    }
    pub fn speed(&self) -> f32 {
        dot(self.go, self.front())
    }
    /// The angle between where it points and where it goes.
    pub fn slip(&self) -> f32 {
        if len(self.go) < 3.0 { 0.0 } else { wrap(self.yaw - angle(self.go)) }
    }
    /// How fast it goes up.
    pub fn climbs(&self) -> f32 {
        self.rise
    }
    /// It slides after a crash.
    pub fn slides(&self) -> bool {
        self.flat && self.wreck > 0.0
    }
    /// It is out, and no longer on the road.
    pub fn gone(&self) -> bool {
        self.out.is_some() && self.wreck <= 0.0
    }
    /// The first one has the most.
    fn worth(&self) -> f32 {
        match (self.end, self.out) {
            (Some(t), _) => 1e6 - t,
            (_, Some(t)) => t - 1e6,
            _ => self.done,
        }
    }
    /// 0, or which boost the drift has earned so far.
    pub fn earned(&self) -> usize {
        CHARGE.iter().filter(|c| self.held >= **c).count()
    }

    /// Something hits it from the direction `n` with a speed.
    fn struck_from(&mut self, n: At, power: f32) {
        let (f, r) = (dot(n, self.front()), dot(n, right(self.front())));
        // Off its middle, a hit turns it.
        self.spin = (self.spin - 0.55 * f * r * (power - 2.0).max(0.0)).clamp(-7.0, 7.0);
        let side = if f.abs() > r.abs() { if f > 0.0 { 0 } else { 1 } } else if r < 0.0 { 2 } else { 3 };
        self.dents[side] = (self.dents[side] + (power - 3.0).max(0.0) * 0.045).min(1.0);
    }
    /// Thrown into the air, turning over and over.
    fn crash(&mut self, n: At, power: f32) -> bool {
        if self.wreck > 0.0 || self.safe > 0.0 {
            return false;
        }
        let (f, r) = (dot(n, self.front()), dot(n, right(self.front())));
        self.by = None;
        (self.drift, self.held, self.boost, self.pace) = (0.0, 0.0, 0.0, self.pace * 0.4);
        if self.flat {
            let way = if self.spin.abs() > 0.3 { self.spin.signum() } else if r.abs() > 0.05 { -r.signum() } else { self.side.signum() };
            self.spin = way * (4.5 + power.min(26.0) * 0.15);
            (self.roll, self.wreck) = (0.0, 1.7);
            return true;
        }
        self.over = f.abs() > 0.8;
        // Away from what it hit: over its side, or over its nose when it was from behind or ahead.
        let way = if self.over { 1.0 } else { -r.signum() };
        self.roll = way * (4.5 + power.min(26.0) * 0.22);
        self.rise = 4.4 + power.min(26.0) * 0.16;
        self.air = Some(0.0);
        self.wreck = 1.1;
        true
    }

    /// Returns whether it hit the rail. `best`: how fast this one can be, 1 for a good driver.
    fn step(&mut self, d: &Drive, l: &Level, t: &Track, ramps: &[Ramp], best: f32) -> bool {
        if let Some(air) = &mut self.air {
            *air += STEP;
            if self.wreck > 0.0 {
                self.tumble += self.roll * STEP;
            } else {
                self.steer += (d.steer.clamp(-1.0, 1.0) - self.steer).clamp(-7.0 * STEP, 7.0 * STEP);
            }
            // It steers in the air as well, and flies to where it turns.
            let turn = if self.wreck > 0.0 {
                0.0
            } else if self.drift != 0.0 {
                self.drift * (0.78 + 0.72 * self.steer * self.drift)
            } else {
                self.steer * 1.45 * (len(self.go) / 9.0).min(1.0)
            };
            self.rate += (turn - self.rate) * (1.0 - fade(20.0 * STEP));
            if self.wreck <= 0.0 {
                let (s, c) = turned(self.rate * STEP);
                self.go = [self.go[0] * c + self.go[1] * s, self.go[1] * c - self.go[0] * s];
                self.spin *= fade(3.0 * STEP);
            }
            self.yaw = wrap(self.yaw + (self.rate + self.spin) * STEP);
            self.at = [self.at[0] + self.go[0] * STEP, self.at[1] + self.go[1] * STEP];
            let hit = self.follow(t, l);
            self.rise -= FALL * STEP;
            self.up += self.rise * STEP;
            let low = floor(ramps, t.long(), self.done, self.side).0;
            if self.up <= low {
                self.up = low;
                if self.wreck > 0.0 && self.rise < -3.0 {
                    // It bounces, and rolls on.
                    self.rise *= -0.38;
                    self.roll *= 0.75;
                    self.go = self.go.map(|g| g * 0.82);
                } else {
                    (self.rise, self.air) = (0.0, None);
                }
            }
            return hit;
        }
        self.safe = (self.safe - STEP).max(0.0);
        if self.wreck > 0.0 {
            // It slides on, comes back onto its wheels, and turns to the road again.
            use std::f32::consts::TAU;
            self.wreck -= STEP;
            self.go = self.go.map(|g| g * (1.0 - if self.flat { 0.6 } else { 1.5 } * STEP));
            self.tumble += ((self.tumble / TAU).round() * TAU - self.tumble) * 0.11;
            self.spin *= 1.0 - if self.flat && self.wreck > 0.6 { 0.9 } else if self.flat { 9.0 } else { 4.0 } * STEP;
            self.yaw = wrap(self.yaw + self.spin * STEP);
            if self.wreck < 0.6 {
                let road = t.dir[self.next];
                self.yaw = wrap(self.yaw + wrap(angle(road) - self.yaw) * 0.12);
            }
            if self.wreck <= 0.0 {
                (self.wreck, self.tumble, self.spin, self.safe) = (0.0, 0.0, 0.0, 2.0);
                let f = self.front();
                // Who was fast is not quite standing now.
                let v = (len(self.go) * if self.flat { 0.6 } else { 1.0 }).max(7.0);
                self.go = [f[0] * v, f[1] * v];
            }
            self.at = [self.at[0] + self.go[0] * STEP, self.at[1] + self.go[1] * STEP];
            let hit = self.follow(t, l);
            self.up = floor(ramps, t.long(), self.done, self.side).0;
            return hit;
        }
        let off = self.side.abs() > l.half + 0.6;
        let m = &MAKES[self.make];
        let grip = l.grip * m.grip;
        let (f, r) = (self.front(), right(self.front()));
        let (mut ahead, mut across) = (dot(self.go, f), dot(self.go, r));
        let slip = self.slip();
        self.steer += (d.steer.clamp(-1.0, 1.0) - self.steer).clamp(-7.0 * STEP, 7.0 * STEP);

        self.loose = (self.loose - STEP * 2.5).max(0.0);
        if d.drift && self.drift == 0.0 && d.steer.abs() > 0.3 && ahead > 12.0 {
            self.drift = d.steer.signum();
            self.held = 0.0;
        } else if self.drift != 0.0 && (!d.drift || ahead < 8.0) {
            self.kicked([0.0, 0.8, 1.7][self.earned()], 0.0);
            self.drift = 0.0;
            self.held = 0.0;
            self.loose = 1.0;
        }
        let turn = if self.drift != 0.0 {
            // Steering opens and closes the curve.
            self.held += STEP * if off { 0.0 } else { m.charge };
            self.drift * (0.78 + 0.72 * self.steer * self.drift)
        } else {
            let hold = 0.55 + 0.45 * grip;
            self.steer * 1.85 * (ahead / 9.0).clamp(-1.0, 1.0) * (1.0 - 0.3 * (ahead / TOP).clamp(0.0, 1.0)) * hold
        };
        // From one curve into the next without a jerk.
        self.rate += (turn - self.rate) * (1.0 - fade(20.0 * STEP));
        self.yaw = wrap(self.yaw + (self.rate + self.spin) * STEP);
        let loose = 1.0 / (1.0 + self.spin.abs() * 0.9);
        self.spin *= fade(3.0 * STEP);

        // Each second a little faster, but not in curves, on grass or with the brake. Sliding costs less.
        let turning = ((self.steer.abs() - 0.15) / 0.85).max(0.0) * if self.drift != 0.0 { 0.5 } else { 1.0 };
        let more = if off || d.brake { -12.0 } else if turning > 0.0 { -PACE[1] * turning } else if d.gas { PACE[0] } else { -2.0 };
        self.pace = (self.pace + more * STEP).clamp(0.0, PACE[2]);
        ahead -= ahead.max(0.0) * 0.1 * turning * STEP;
        self.boost = (self.boost - STEP).max(0.0);
        if self.boost <= 0.0 {
            self.kick = 0.0;
        }
        let push = if self.boost > 0.0 { 1.0 + self.kick } else { 0.0 };
        let top = if off { m.off } else { (TOP * m.top + self.pace) * best * if self.drift != 0.0 { 0.9 } else { 1.0 } } + push * KICK[0];
        if d.gas {
            ahead += (15.0 * m.push + push * KICK[1]) * (1.0 - ahead / top).clamp(-1.0, 1.0) * STEP;
        } else {
            ahead -= ahead * 0.35 * STEP;
        }
        // Down the hill it goes by itself.
        if d.gas || ahead.abs() > 1.0 {
            ahead -= 9.8 * t.slope(self.next) * dot(f, t.dir[self.next]) * STEP;
        }
        if d.brake {
            ahead = if ahead > 0.5 { (ahead - 26.0 * STEP).max(0.0) } else { (ahead - 9.0 * STEP).max(-7.0) };
        }
        if off && ahead > m.off {
            ahead -= (ahead - m.off) * 1.6 * STEP;
        }
        if self.drift != 0.0 {
            // The car points into the curve, and slides along a wider one. Steering decides how far.
            let speed = (ahead * ahead + across * across).sqrt();
            let want = self.drift * (0.36 + 0.26 * self.steer * self.drift);
            let slip = slip + (want - slip) * (2.8 * STEP);
            let way = self.yaw - slip;
            let (s, c) = turned(way);
            self.go = [s * speed, c * speed];
        } else {
            // What slides to the side is soon held by the tyres again.
            let hold = 8.5 * grip * loose * (1.0 - 0.6 * self.loose) * if off { 0.7 } else { 1.0 };
            let less = across * (1.0 - fade(hold * STEP));
            across -= less;
            if d.gas && self.spin.abs() < 0.8 {
                ahead += less.abs() * 0.55;
            }
            let (f, r) = (self.front(), right(self.front()));
            self.go = [f[0] * ahead + r[0] * across, f[1] * ahead + r[1] * across];
        }
        self.at = [self.at[0] + self.go[0] * STEP, self.at[1] + self.go[1] * STEP];
        self.wheel += ahead * STEP / 0.34;
        let mut hit = self.follow(t, l);
        let (low, ramp) = floor(ramps, t.long(), self.done, self.side);
        if let Some(r) = ramp.filter(|r| low > self.up + 0.6 && (self.side - r.side).abs() > r.form()[2] - 1.0) {
            // Against the side of a ramp, which is a wall.
            let to = (self.side - r.side).signum();
            let (q, back) = (right(t.dir[self.next]), r.side + to * r.form()[2] - self.side);
            let into = -dot(self.go, q) * to;
            for j in 0..2 {
                self.at[j] += q[j] * back;
                self.go[j] += q[j] * to * into.max(0.0) * 1.2;
            }
            self.side += back;
            hit |= into > 4.0;
        } else if low < self.up - 0.02 && self.rise >= 0.0 {
            // The ground is gone. What it had in speed upwards, it keeps.
            self.air = Some(0.0);
        } else {
            self.rise = ((low - self.up) / STEP).clamp(0.0, if ramp.is_some_and(|r| r.size > 1) { 14.0 } else { 9.5 });
            self.up = low;
        }
        hit
    }
    /// A boost for some seconds. A weaker one does not end a stronger one.
    fn kicked(&mut self, long: f32, kick: f32) {
        self.kick = if self.boost > 0.0 { self.kick.max(kick) } else { kick };
        self.boost = self.boost.max(long);
    }
    /// Finds its place on the road again, and keeps it inside the rails.
    fn follow(&mut self, t: &Track, l: &Level) -> bool {
        let (i, s, side) = t.near(self.at, self.next);
        let all = t.long();
        let moved = (s - self.done.rem_euclid(all) + all * 1.5).rem_euclid(all) - all * 0.5;
        self.next = i;
        self.done += moved;
        self.side = side;
        let wall = l.half + ROOM - 1.0;
        self.struck = 0.0;
        if side.abs() <= wall {
            return false;
        }
        let r = right(t.dir[i]);
        let back = side.signum() * wall - side;
        self.at = [self.at[0] + r[0] * back, self.at[1] + r[1] * back];
        self.side = side.signum() * wall;
        let out = dot(self.go, r) * side.signum();
        if out > 0.0 {
            self.struck = out;
            let k = -out * 1.05 * side.signum();
            // The car slides along it, and loses only a little speed.
            let left = 1.0 - (out * 0.006).min(0.1);
            self.go = [(self.go[0] + r[0] * k) * left, (self.go[1] + r[1] * k) * left];
            // The rail turns it back along the road, and a little towards it.
            self.yaw = wrap(self.yaw + wrap(angle(t.dir[i]) - side.signum() * 0.1 - self.yaw) * 0.2);
        }
        out > 12.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Count(u32),
    Go,
    Drift,
    /// The drift is long enough for this boost by now.
    Charged(usize),
    Boost(usize),
    Hit,
    /// Off a ramp, and back on the road after so many seconds.
    Jump,
    Land(f32),
    /// Over a boost strip.
    Pad,
    /// The car turned over, or threw over another one.
    Crash,
    Takedown(usize),
    /// Crashed out of the race, in this place.
    Out(usize),
    /// Something on the road was knocked over.
    Knock(Kind),
    Lap(u32),
    Finish(usize),
}

#[derive(Clone, Debug)]
pub struct Race {
    /// The number of the track: one of `LEVELS`, or an own one.
    pub level: usize,
    pub map: Level,
    /// The same before rain and turning round.
    pub plain: Level,
    pub track: Track,
    pub ramps: Vec<Ramp>,
    pub pads: Vec<Ramp>,
    /// The hits of the last step.
    pub bumps: Vec<Bump>,
    pub things: Vec<Thing>,
    /// The players first, then the robots.
    pub cars: Vec<Car>,
    /// Whom the picture follows. The rules do not care.
    pub me: usize,
    pub setup: Setup,
    /// Seconds since the start. Before it, below zero.
    pub time: f32,
    /// When the first player was through.
    pub first: Option<f32>,
    done: bool,
}

/// Things on the road: always the same ones on a track, always with room to pass. None where the cars start or jump.
fn things(t: &Track, l: &Level, ramps: &[Ramp], pads: &[Ramp], start: f32) -> Vec<Thing> {
    let (all, mut out, mut s, mut k) = (t.long(), vec![], 50.0, 0);
    let seed = (all * 10.0) as i32;
    while s < all - start {
        k += 1;
        let roll = |j: i32| hash(seed + k, j, 77);
        let clear = ramps.iter().all(|r| !(0.0..120.0).contains(&(s - r.s + 30.0).rem_euclid(all))) && pads.iter().all(|r| !(0.0..40.0).contains(&(s - r.s + 20.0).rem_euclid(all)));
        if clear {
            let side = (roll(1) * 2.0 - 1.0) * (l.half - 1.8);
            let (kind, many, gap) = match (roll(2) * 6.0) as i32 {
                0 => (Kind::Boulder, 1, 0.0),
                1 | 2 => (Kind::Cone, 3, 1.5),
                3 => (Kind::Barrel, 2, 1.3),
                4 => (Kind::Crate, 2, 1.7),
                _ => (Kind::Tyres, 2, 1.5),
            };
            for i in 0..many {
                // From one rim towards the middle.
                let side = side - side.signum() * i as f32 * gap;
                let (p, d) = t.spot(s);
                let r = right(d);
                out.push(Thing { kind, at: [p[0] + r[0] * side, p[1] + r[1] * side], s, side, hit: false, up: 0.0, go: [0.0; 2], rise: 0.0, turn: roll(3 + i) * 6.0, tip: 0.0 });
            }
        }
        s += 32.0 + roll(9) * 26.0;
    }
    out
}

impl Race {
    pub fn new(level: usize, map: Level, setup: Setup) -> Race {
        let plain = map.clone();
        let mut map = if setup.back { map.back() } else { map };
        if setup.rain {
            map.grip = (map.grip * 0.8).max(0.52);
        }
        let track = Track::new(&map);
        let people = setup.people.min(MOST);
        let setup = Setup { hard: setup.hard.min(5), once: setup.once && setup.crash, slide: setup.slide && setup.crash, laps: setup.laps.clamp(1, LAPS), people, bots: setup.bots.clamp((people == 0) as usize, MOST - people), ..setup };
        let count = setup.bots + people;
        // Two side by side, or three when there are many.
        let wide = if count > 12 { 3 } else { 2 };
        let all = track.long();
        map.lift = Lift::new(&track);
        let ramps = track.ramps(&map);
        let pads = if setup.pads { track.pads(&map, &ramps) } else { vec![] };
        // On a short track they stand closer, so that they do not reach around it.
        let apart = if wide == 2 { 6.5f32 } else { 2.4 }.min(all * 0.45 / count as f32);
        let cars = (0..count)
            .map(|i| {
                // The players start last, and by lot.
                let n = if i < people { setup.bots + (i + setup.seed as usize % people) % people } else { i - people };
                let s = -7.0 - n as f32 * apart;
                let side = if wide == 2 { [-2.6, 2.6][n % 2] } else { [-1.0, 0.0, 1.0][n % 3] * (map.half - 2.2).min(4.6) };
                let (p, d) = track.spot(s);
                let r = right(d);
                let at = [p[0] + r[0] * side, p[1] + r[1] * side];
                let next = (s.rem_euclid(all) / track.gap) as usize % track.at.len();
                Car { at, yaw: angle(d), next, done: s, side, up: floor(&ramps, all, s, side).0, bot: i >= people, keys: Drive { gas: true, ..Drive::default() }, lap: 1, flat: setup.slide, ..Car::default() }
            })
            .collect();
        let things = if setup.things { things(&track, &map, &ramps, &pads, 20.0 + count as f32 * apart) } else { vec![] };
        Race { level, map, plain, track, ramps, pads, bumps: vec![], things, cars, me: 0, setup, time: -COUNT, first: None, done: false }
    }
    /// Everybody is through, or had enough time.
    pub fn over(&self) -> bool {
        self.done
    }
    /// What a player holds now. Before the start, left and right choose the car.
    pub fn set(&mut self, i: usize, d: Drive) {
        let c = &mut self.cars[i];
        c.bot = false;
        if self.time < 0.0 && d.steer != 0.0 && c.keys.steer == 0.0 {
            c.make = (c.make + if d.steer > 0.0 { 1 } else { MAKES.len() - 1 }) % MAKES.len();
        }
        c.keys = d;
    }
    /// For tests: the same on every device.
    pub fn sum(&self) -> u64 {
        let all = self.cars.iter().flat_map(|c| [c.at[0], c.at[1], c.go[0], c.go[1], c.yaw, c.up, c.done, c.pace, c.boost]).chain(self.things.iter().flat_map(|t| [t.at[0], t.at[1], t.up]));
        all.chain([self.time]).fold(7, |h: u64, x| (h ^ x.to_bits() as u64).wrapping_mul(0x0100_0000_01B3).rotate_left(5))
    }
    /// The place of a car, from 1.
    pub fn rank(&self, i: usize) -> usize {
        1 + self.cars.iter().enumerate().filter(|(k, c)| *k != i && c.worth() > self.cars[i].worth()).count()
    }

    /// All cars from the first to the last.
    pub fn order(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.cars.len()).collect();
        all.sort_by(|a, b| self.cars[*b].worth().total_cmp(&self.cars[*a].worth()));
        all
    }

    /// How good a robot is, from 0 to 4.
    fn grade(&self, i: usize) -> usize {
        match self.setup.hard {
            3 => i.saturating_sub(self.setup.people) % 4,
            4 => 3,
            5 => 4,
            h => h,
        }
    }
    /// What a robot does with a car.
    pub fn robot(&self, i: usize) -> Drive {
        let (c, t, l) = (&self.cars[i], &self.track, &self.map);
        let v = c.speed();
        // Each has its own lane, and cuts the curves a little.
        let soon = (c.next + 12) % t.at.len();
        let mut lane = (turned(i as f32 * 1.7).0 * 0.45 + (t.bend[soon] * 26.0).clamp(-0.4, 0.4)) * l.half;
        let all = t.long();
        let ahead = |s: f32| (s - c.done + 21.0).rem_euclid(all) - 21.0;
        // Onto a ramp or well past it, but not against its side.
        if let Some(r) = self.ramps.iter().find(|r| (-r.form()[0]..50.0).contains(&ahead(r.s))) {
            let past = r.form()[2] + 1.5;
            if i % 2 == 0 || (lane - r.side).abs() < r.form()[2] * 0.7 {
                lane = r.side;
            } else if (lane - r.side).abs() < past {
                lane = r.side + (lane - r.side).signum() * past;
            }
        }
        for x in self.things.iter().filter(|x| !x.hit && (1.0..42.0).contains(&ahead(x.s))) {
            let room = if x.kind == Kind::Boulder { 3.4 } else { 2.4 };
            if (x.side - lane).abs() < room {
                // Past it where there is more road.
                lane = x.side - if x.side.abs() < 0.8 { (lane - x.side).signum() * -room } else { x.side.signum() * room };
            }
        }
        let (p, d) = t.spot(c.done + 7.0 + v.max(0.0) * 0.42);
        let r = right(d);
        let to = minus([p[0] + r[0] * lane, p[1] + r[1] * lane], c.at);
        let off = wrap(angle(to) - c.yaw);
        // As fast as the curves ahead allow.
        let late = [1.12, 1.12, 1.12, 1.2, 1.27][self.grade(i)];
        let hold = 0.55 + 0.45 * l.grip;
        let most = (0..34)
            .map(|k| {
                let b = t.bend[(c.next + k) % t.at.len()].abs().max(0.001);
                let there = late * hold / b;
                (there * there + 2.0 * 17.0 * (k as f32 * t.gap - 4.0).max(0.0)).sqrt()
            })
            .fold(f32::MAX, f32::min);
        Drive { gas: v < most, brake: v > most + 3.0, steer: (off * 2.6).clamp(-1.0, 1.0), drift: false }
    }

    /// Cars against the things on the road, and how those fly and roll.
    fn knock(&mut self, said: &mut Vec<(usize, Event)>) {
        let crash = self.setup.crash;
        for x in &mut self.things {
            let heavy = x.kind == Kind::Boulder;
            let reach = if heavy { 2.2 } else { 1.45 };
            for (i, c) in self.cars.iter_mut().enumerate() {
                let d = minus(x.at, c.at);
                // Who was thrown over flies and slides past.
                if c.gone() || heavy && c.wreck > 0.0 && !c.flat || d[0].abs() > reach || d[1].abs() > reach || c.up > x.up + 1.1 || x.up > c.up + 1.3 {
                    continue;
                }
                let far = len(d).max(0.01);
                let n = [d[0] / far, d[1] / far];
                let to = dot(minus(c.go, x.go), n);
                if far > reach || to <= 0.5 {
                    continue;
                }
                if heavy {
                    let go = c.go;
                    for j in 0..2 {
                        c.at[j] -= n[j] * (reach - far);
                        c.go[j] -= n[j] * to * 1.35;
                    }
                    let mut wreck = false;
                    if crash && c.wreck <= 0.0 {
                        c.struck_from(n, to);
                        if to > 15.0 && c.crash(n, to) {
                            // Over the boulder, and on.
                            if !c.flat {
                                c.go = go.map(|g| g * 0.45);
                                c.up = c.up.max(0.9);
                            }
                            wreck = true;
                            said.push((i, Event::Crash));
                        }
                    }
                    if to > 4.0 {
                        self.bumps.push(Bump { car: i, at: c.at, go, up: c.up, power: to, wreck });
                    }
                } else {
                    let keep = match x.kind {
                        Kind::Cone => 0.985,
                        Kind::Barrel => 0.93,
                        Kind::Crate => 0.9,
                        _ => 0.87,
                    };
                    x.go = [0, 1].map(|j| c.go[j] * 0.85 + n[j] * to * 0.3);
                    (x.rise, x.hit) = (1.5 + to * 0.14, true);
                    c.go = c.go.map(|v| v * keep);
                }
                if to > 2.0 {
                    said.push((i, if heavy { Event::Hit } else { Event::Knock(x.kind) }));
                }
            }
            let v = len(x.go);
            if v > 0.1 || x.up > 0.0 {
                x.at = [x.at[0] + x.go[0] * STEP, x.at[1] + x.go[1] * STEP];
                x.rise -= FALL * STEP;
                x.up += x.rise * STEP;
                x.turn += v * 0.09 * STEP;
                if x.up > 0.05 {
                    x.tip += (2.0 + v * 0.35) * STEP;
                }
                if x.up <= 0.0 {
                    x.up = 0.0;
                    x.rise = if x.rise < -2.5 { -x.rise * 0.4 } else { 0.0 };
                    let slow = 1.0 - 2.2 * STEP;
                    let slow = if x.rise == 0.0 { slow * slow } else { slow };
                    x.go = x.go.map(|g| g * slow);
                    if x.rise == 0.0 {
                        // It comes to rest on its side or upright.
                        let flat = (x.tip / std::f32::consts::FRAC_PI_2).round() * std::f32::consts::FRAC_PI_2;
                        x.tip += (flat - x.tip) * 0.2;
                    }
                }
            } else {
                x.go = [0.0; 2];
            }
        }
    }

    pub fn step(&mut self) -> Vec<(usize, Event)> {
        let mut said = vec![];
        self.bumps.clear();
        if self.done {
            return said;
        }
        let old = self.time;
        self.time += STEP;
        if self.time < 0.0 {
            if old.floor() != self.time.floor() && self.time >= -3.0 {
                said.push((0, Event::Count(-self.time.floor() as u32)));
            }
            return said;
        }
        if old < 0.0 {
            said.push((0, Event::Go));
        }
        let l = &self.map;
        let count = self.cars.len();
        // Robots drive with the first of the players in mind.
        let lead = self.cars.iter().filter(|c| !c.bot && c.out.is_none()).map(|c| c.done).reduce(f32::max);
        for i in 0..self.cars.len() {
            if self.cars[i].gone() {
                continue;
            }
            let mine = !self.cars[i].bot && self.cars[i].end.is_none();
            let mut d = if mine {
                let c = &mut self.cars[i];
                // The steering follows the hand smoothly, and comes back to the middle more slowly.
                let fast = if c.keys.steer * c.hand > 0.0 || c.hand.abs() < 0.01 { 9.0 } else { 14.0 };
                c.hand += (c.keys.steer - c.hand) * (1.0 - fade(fast * STEP));
                Drive { steer: c.hand, ..c.keys }
            } else {
                self.robot(i)
            };
            d.drift &= self.setup.drift;
            // Robots wait a little for who is behind, and try harder when they are behind themselves.
            let gap = lead.map_or(0.0, |l| ((l - self.cars[i].done) / 120.0).clamp(-1.0, 1.0));
            let (n, grade) = (i.saturating_sub(self.setup.people), self.grade(i));
            // The best ones wait for nobody.
            let gap = if grade >= 3 { gap.max(0.0) } else { gap };
            let best = if !self.cars[i].bot { 1.0 } else { [0.74, 0.86, 0.96, 1.06, 1.17][grade] * (1.012 - if grade == 4 { 0.04 } else { 0.072 } * n as f32 / (count - self.setup.people).saturating_sub(1).max(1) as f32) + gap * 0.05 };
            let c = &mut self.cars[i];
            let (drift, earned, air, was) = (c.drift, c.earned(), c.air, c.done);
            let hit = c.step(&d, l, &self.track, &self.ramps, best);
            // A long jump ends with a little boost.
            let landed = air.filter(|a| c.air.is_none() && *a > 0.3);
            let landed = landed.filter(|_| c.wreck <= 0.0);
            if landed.is_some() {
                c.kicked(0.6, 0.0);
            }
            let c = &mut self.cars[i];
            let all = self.track.long();
            let pad = self.pads.iter().find(|p| {
                let on = (c.done - p.s).rem_euclid(all);
                match p.kind {
                    // Through it in this step.
                    1 => c.up < GATE && c.done > was && on < c.done - was,
                    _ => c.air.is_none() && (c.side - p.side).abs() < PAD[1] + 0.5 && on < PAD[0],
                }
            });
            if let Some(p) = pad.filter(|_| c.wreck <= 0.0) {
                if mine && (c.boost < 0.85 || p.kind > 0) {
                    said.push((i, Event::Pad));
                }
                match p.kind {
                    1 => {
                        let v = len(c.go).max(1.0);
                        c.go = c.go.map(|g| g * (v + GATES[p.size]) / v);
                        c.kicked(1.4, SPEEDS[p.size]);
                    }
                    2 => {
                        (c.air, c.rise) = (Some(0.0), JUMPS[p.size]);
                        // It still pushes after the landing.
                        c.kicked(2.0 * JUMPS[p.size] / FALL + 0.5, 0.0);
                    }
                    _ => c.kicked(1.0, SPEEDS[p.size]),
                }
            }
            let rail = c.struck;
            if rail > 4.0 {
                let r = right(self.track.dir[c.next]);
                let n = [r[0] * c.side.signum(), r[1] * c.side.signum()];
                // Sparks, but nobody crashes there.
                self.bumps.push(Bump { car: i, at: [c.at[0] + n[0], c.at[1] + n[1]], go: c.go, up: c.up, power: rail, wreck: false });
            }
            if mine {
                let c = &mut self.cars[i];
                if c.drift != 0.0 {
                    c.points += c.speed().max(0.0) * c.slip().abs().min(1.0) * STEP * 4.0;
                }
                match (drift != 0.0, c.drift != 0.0) {
                    (false, true) => said.push((i, Event::Drift)),
                    (true, true) if c.earned() > earned => said.push((i, Event::Charged(c.earned()))),
                    (true, false) if earned > 0 => said.push((i, Event::Boost(earned))),
                    _ => {}
                }
                if air.is_none() && c.air.is_some() && c.rise > 2.0 {
                    said.push((i, Event::Jump));
                }
                said.extend(landed.map(|t| (i, Event::Land(t))));
                if hit {
                    said.push((i, Event::Hit));
                }
            }
        }
        // Cars push each other away.
        for i in 1..self.cars.len() {
            let (a, b) = self.cars.split_at_mut(i);
            for (k, p) in a.iter_mut().enumerate() {
                let q = &mut b[0];
                if p.gone() || q.gone() {
                    continue;
                }
                let d = minus(q.at, p.at);
                if d[0].abs() > 2.5 || (p.up - q.up).abs() > 1.3 {
                    continue;
                }
                let far = len(d).max(0.01);
                let n = [d[0] / far, d[1] / far];
                // Who knocks the other one aside: the first or the second of them, or nobody.
                let mut firm = 0;
                if far < 2.5 {
                    let back = [-n[0], -n[1]];
                    let hit = if let Some(to) = caught(q, p, k, n) { Some((k, &*p, to)) } else { caught(p, q, i, back).map(|to| (i, &*q, to)) };
                    if let Some((car, c, power)) = hit {
                        self.bumps.push(Bump { car, at: c.at, go: c.go, up: c.up, power, wreck: true });
                        said.push((car, Event::Crash));
                        said.extend(c.by.map(|who| (who, Event::Takedown(car))));
                    }
                }
                if far < 2.5 {
                    let back = [-n[0], -n[1]];
                    let done = if let Some(x) = shove(p, q, n, self.setup.crash) {
                        firm = 1;
                        Some((k, i, x))
                    } else if let Some(x) = shove(q, p, back, self.setup.crash) {
                        firm = 2;
                        Some((i, k, x))
                    } else {
                        None
                    };
                    if let Some((who, whom, (power, wreck))) = done {
                        if wreck {
                            if firm == 1 { &mut *q } else { &mut *p }.by = Some(who);
                        }
                        let at = [(p.at[0] + q.at[0]) / 2.0, (p.at[1] + q.at[1]) / 2.0];
                        let o = if firm == 1 { &*q } else { &*p };
                        self.bumps.push(Bump { car: whom, at, go: o.go, up: o.up, power, wreck });
                        said.push((who, if wreck { Event::Takedown(whom) } else { Event::Hit }));
                        said.push((whom, if wreck { Event::Crash } else { Event::Hit }));
                    }
                }
                if far < 2.5 {
                    let gap = (2.5 - far) / 2.0;
                    // Who knocks another one out is not pushed by it, neither then nor while that one still rolls.
                    let (a, b) = if firm == 1 || firm == 0 && q.wreck > 0.0 && p.wreck <= 0.0 { (0.0, 2.0) } else if firm == 2 || p.wreck > 0.0 && q.wreck <= 0.0 { (2.0, 0.0) } else { (1.0, 1.0) };
                    for j in 0..2 {
                        p.at[j] -= n[j] * gap * a;
                        q.at[j] += n[j] * gap * b;
                    }
                    let was = [(p.go, p.spin), (q.go, q.spin)];
                    let to = dot(minus(p.go, q.go), n);
                    if to > 0.0 {
                        for j in 0..2 {
                            p.go[j] -= n[j] * to * 0.6 * a;
                            q.go[j] += n[j] * to * 0.6 * b;
                        }
                        if to > 2.0 {
                            said.extend([(k, Event::Hit), (i, Event::Hit)]);
                        }
                        if to > 3.0 {
                            let back = [-n[0], -n[1]];
                            // The faster one towards the other did it. With a boost, less is enough.
                            let first = dot(p.go, n) + dot(q.go, n) > 0.0;
                            let (mut pw, mut qw) = (false, false);
                            if self.setup.crash {
                                let ram = if first { p.boost } else { q.boost } > 0.0;
                                // Players throw robots over more easily than the other way round.
                                let need = |who: bool, whom: bool| match (who, whom) {
                                    (false, true) => 15.0,
                                    (true, false) => if ram { 4.5 } else { 9.0 },
                                    _ => if ram { 7.5 } else { 13.0 },
                                };
                                let (pp, qp) = (!p.bot, !q.bot);
                                let own = |player: bool| if player { 30.0 } else { 22.0 };
                                if p.wreck <= 0.0 {
                                    p.struck_from(n, to);
                                }
                                if q.wreck <= 0.0 {
                                    q.struck_from(back, to);
                                }
                                // Who rams is only thrown over by a very hard hit.
                                qw = to > if first { need(pp, qp) } else { own(qp) } && q.crash(back, to);
                                pw = to > if first { own(pp) } else { need(qp, pp) } && p.crash(n, to);
                                if qw {
                                    q.by = first.then_some(k);
                                }
                                if pw {
                                    p.by = (!first).then_some(i);
                                }
                                if qw && !pw {
                                    (p.go, p.spin) = was[0];
                                    (0..2).for_each(|j| q.go[j] += n[j] * to * 0.6 * (2.0 - b));
                                } else if pw && !qw {
                                    (q.go, q.spin) = was[1];
                                    (0..2).for_each(|j| p.go[j] -= n[j] * to * 0.6 * (2.0 - a));
                                }
                                if pw {
                                    said.push((k, Event::Crash));
                                    if !first && !qw { said.push((i, Event::Takedown(k))) }
                                }
                                if qw {
                                    said.push((i, Event::Crash));
                                    if first && !pw { said.push((k, Event::Takedown(i))) }
                                }
                            }
                            let at = [(p.at[0] + q.at[0]) / 2.0, (p.at[1] + q.at[1]) / 2.0];
                            self.bumps.push(Bump { car: k, at, go: p.go, up: p.up, power: to, wreck: pw });
                            if qw {
                                self.bumps.push(Bump { car: i, at, go: q.go, up: q.up, power: to, wreck: true });
                            }
                        }
                    }
                }
            }
        }
        self.knock(&mut said);
        if self.setup.once {
            let mut outs = vec![];
            for (i, c) in self.cars.iter_mut().enumerate().filter(|(_, c)| c.end.is_none()) {
                if c.out.is_none() && c.wreck > 0.0 {
                    c.out = Some(self.time);
                }
                if c.gone() && c.go != [0.0; 2] {
                    (c.go, c.spin, c.keys) = ([0.0; 2], 0.0, Drive::default());
                    outs.push(i);
                }
            }
            said.extend(outs.into_iter().map(|i| (i, Event::Out(self.rank(i)))));
        }
        let all = self.track.long();
        for i in 0..self.cars.len() {
            if self.cars[i].end.is_none() && self.cars[i].out.is_none() && self.cars[i].done >= all * self.setup.laps as f32 {
                self.cars[i].end = Some(self.time);
                said.push((i, Event::Finish(self.rank(i))));
                if !self.cars[i].bot {
                    self.first.get_or_insert(self.time);
                }
            }
        }
        for (i, c) in self.cars.iter_mut().enumerate() {
            let lap = (c.done / all).floor().max(0.0) as u32 + 1;
            if lap > c.lap && c.lap <= self.setup.laps {
                let t = self.time - c.began;
                c.best = Some(c.best.map_or(t, |b: f32| b.min(t)));
                (c.lap, c.began) = (lap, self.time);
                if lap <= self.setup.laps {
                    said.push((i, Event::Lap(lap)));
                }
            }
        }
        let mut people = self.cars.iter().filter(|c| !c.bot).peekable();
        let through = if people.peek().is_some() { people.all(|c| c.end.is_some() || c.gone()) } else { self.cars.iter().any(|c| c.end.is_some()) };
        // The last one on the road has won.
        let last = self.setup.once && count > 1 && self.cars.iter().filter(|c| !c.gone()).count() < 2;
        self.done = last || through || self.time > LONGEST || self.first.is_some_and(|t| self.time > t + REST);
        said
    }
}

/// A player beside another car: who is faster shoves it away, and throws it over with a boost. How hard, and whether it crashed.
fn shove(p: &mut Car, q: &mut Car, n: At, crash: bool) -> Option<(f32, bool)> {
    let beside = dot(n, right(p.front())).abs() > 0.6;
    let more = p.speed() - q.speed();
    let to = dot(minus(p.go, q.go), n);
    if p.bot || p.end.is_some() || p.wreck > 0.0 || q.wreck > 0.0 || q.safe > 0.0 || !beside || to <= 0.4 || p.boost <= 0.0 && more <= 2.0 {
        return None;
    }
    let over = crash && (p.boost > 0.0 || more > 10.0);
    let power = if over { 13.0 } else { 6.0 + more.clamp(0.0, 10.0) * 0.5 };
    let go = (power - dot(minus(q.go, p.go), n)).max(0.0);
    (0..2).for_each(|j| q.go[j] += n[j] * go);
    let back = [-n[0], -n[1]];
    let mut wreck = false;
    if crash {
        q.struck_from(back, power);
        wreck = over && q.crash(back, power);
        if !wreck {
            q.spin += 2.4 * dot(n, right(q.front())).signum();
        }
    }
    q.safe = q.safe.max(0.5);
    Some((power, wreck))
}

/// A sliding car takes another one with it, but not the one that began it. `n`: from the other one towards it.
fn caught(from: &Car, c: &mut Car, i: usize, n: At) -> Option<f32> {
    let to = dot(minus(c.go, from.go), n);
    if !from.slides() || c.wreck > 0.0 || c.safe > 0.0 || from.by == Some(i) || to < 2.0 {
        return None;
    }
    let to = to.max(6.0);
    c.struck_from(n, to);
    c.crash(n, to).then(|| {
        c.by = from.by;
        to
    })
}

#[cfg(test)]
mod tests {
    use super::super::tracks::LEVELS;
    use super::*;

    /// A whole race on an own map.
    #[test]
    fn a_race_on_an_own_map() {
        let m = super::super::tracks::OwnMap { ramps: vec![0.1.into()], boosts: vec![0.4.into()], biome: 9, ..Default::default() };
        let mut r = Race::new(0, m.level(), Setup { people: 1, bots: 31, laps: 1, things: true, ..Setup::default() });
        while !r.over() && r.time < 300.0 {
            let d = r.robot(0);
            r.set(0, d);
            r.step();
        }
        assert!(r.cars[0].end.is_some() && r.ramps.len() == 1 && r.pads.len() == 1);
        for l in &LEVELS {
            let m = super::super::tracks::OwnMap { way: l.way.to_vec(), half: l.half, ..Default::default() };
            assert!(m.trouble(&Track::new(l)).1.is_none(), "{}", l.name);
        }
    }
    fn race(level: usize, s: Setup) -> Race {
        Race::new(level, LEVELS[level].clone(), s)
    }
    #[test]
    fn angles_are_right() {
        for i in -700..700 {
            let a = i as f32 * 0.01;
            let (s, c) = turned(a);
            assert!((s - a.sin()).abs() < 1e-5 && (c - a.cos()).abs() < 1e-5, "{a}");
            assert!(wrap(angle([a.sin(), a.cos()]) - a).abs() < 5e-4, "{a}");
        }
        assert!((0..30).all(|i| (fade(i as f32 * 0.01) - (i as f32 * -0.01).exp()).abs() < 1e-4));
    }
    /// Robots take the wheel of four players and drive all tracks to the end.
    #[test]
    fn all_tracks_end() {
        for level in 0..LEVELS.len() {
            let mut r = race(level, Setup { laps: 1, people: 4, bots: if level % 3 == 0 { 28 } else { 4 }, things: level % 2 == 0, back: level % 5 == 0, rain: level % 7 == 0, seed: level as u64, ..Setup::default() });
            let mut said = vec![];
            while !r.over() {
                for i in 0..4 {
                    let d = r.robot(i);
                    r.set(i, Drive { gas: true, ..d });
                }
                said.extend(r.step());
                assert!(r.time < 400.0, "{level}");
            }
            for i in 0..4 {
                assert!(r.cars[i].end.is_some(), "{level}: {i} is not through");
                assert_eq!(said.iter().filter(|e| e.0 == i && matches!(e.1, Event::Finish(_))).count(), 1);
            }
            let mut places: Vec<usize> = (0..r.cars.len()).map(|i| r.rank(i)).collect();
            places.sort();
            assert_eq!(places[0], 1);
            println!("{level:2} {:16} {:.0} s, crashes {}", r.map.name, r.time, said.iter().filter(|e| e.1 == Event::Crash).count());
        }
    }
    #[test]
    fn who_leaves_or_dawdles_does_not_hold_up_the_others() {
        let mut r = race(0, Setup { laps: 1, people: 3, bots: 2, ..Setup::default() });
        r.cars[2].bot = true;
        while !r.over() {
            let d = r.robot(0);
            r.set(0, d);
            r.set(1, Drive { brake: true, ..Drive::default() });
            r.step();
        }
        assert!(r.cars[0].end.is_some() && r.cars[1].end.is_none());
        assert!((r.time - r.first.unwrap() - REST).abs() < 0.1);
        // Without anybody, it ends with the first robot.
        let mut r = race(0, Setup { laps: 1, people: 1, bots: 2, ..Setup::default() });
        r.cars[0].bot = true;
        while !r.over() { r.step(); }
        assert!(r.first.is_none() && r.cars.iter().any(|c| c.end.is_some()));
    }
    #[test]
    fn a_car_is_chosen_before_the_start() {
        let mut r = race(0, Setup::default());
        let d = |s: f32| Drive { steer: s, gas: true, ..Drive::default() };
        [1.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, -1.0, 0.0, -1.0].iter().for_each(|s| r.set(0, d(*s)));
        assert_eq!(r.cars[0].make, 3);
        while r.time < 0.1 { r.step(); }
        r.set(0, d(0.0));
        r.set(0, d(1.0));
        assert_eq!(r.cars[0].make, 3);
    }
    /// The gas is on from the start, also for who has not touched anything yet.
    #[test]
    fn it_drives_by_itself() {
        let mut r = race(0, Setup { people: 2, bots: 0, ..Setup::default() });
        while r.time < 3.0 { r.step(); }
        assert!(r.cars.iter().all(|c| c.speed() > 15.0));
    }
    /// Two players side by side: whoever has the boost wins, the first or the second.
    #[test]
    fn players_knock_each_other_out() {
        for who in 0..2 {
            let mut r = race(0, Setup { people: 2, bots: 0, pads: false, ..Setup::default() });
            r.time = 1.0;
            let (p, d) = r.track.spot(40.0);
            let q = right(d);
            for i in 0..2 {
                let side = i as f32 * 2.6 - 1.3;
                let more = if i == who { 3.0 } else { 0.0 };
                let to = if i == who { if i == 0 { 5.0 } else { -5.0 } } else { 0.0 };
                r.cars[i] = Car { at: [p[0] + q[0] * side, p[1] + q[1] * side], go: [d[0] * (30.0 + more) + q[0] * to, d[1] * (30.0 + more) + q[1] * to], yaw: angle(d), done: 40.0, side, next: (40.0 / r.track.gap) as usize, lap: 1, boost: if i == who { 1.0 } else { 0.0 }, ..Car::default() };
            }
            let said: Vec<_> = (0..20).flat_map(|_| r.step()).collect();
            assert!(said.contains(&(who, Event::Takedown(1 - who))) && said.contains(&(1 - who, Event::Crash)), "{said:?}");
            assert!(r.cars[1 - who].wreck > 0.0 && r.cars[who].wreck <= 0.0);
        }
    }

    /// One crash and out, by turning over and by sliding: everybody gets a place, and it ends the same way each time.
    #[test]
    fn one_crash_and_out() {
        for slide in [false, true] {
            let run = || {
                let (mut r, mut outs, mut downs) = (race(7, Setup { people: 2, bots: 30, hard: 4, things: true, once: true, slide, laps: 1, seed: 4, ..Setup::default() }), vec![], 0);
                while !r.over() && r.time < 300.0 {
                    for i in 0..2 {
                        let d = Drive { drift: false, ..r.robot(i) };
                        r.cars[i].keys = d;
                    }
                    for (i, e) in r.step() {
                        match e {
                            Event::Out(p) => outs.push((i, p)),
                            Event::Takedown(_) => downs += 1,
                            _ => {}
                        }
                    }
                    assert!(!slide || r.cars.iter().all(|c| c.tumble == 0.0));
                }
                (r.over(), r.sum(), outs, downs)
            };
            let a = run();
            println!("slide {slide}: {} out, {} knocked out by somebody", a.2.len(), a.3);
            assert!(a.0 && a.2.len() > 2 && a == run());
        }
        // Two people: who stays on the road wins.
        let mut r = race(0, Setup { people: 2, bots: 0, once: true, ..Setup::default() });
        r.time = 1.0;
        r.cars[1].crash([1.0, 0.0], 20.0);
        let said: Vec<_> = (0..400).flat_map(|_| r.step()).collect();
        assert!(said.contains(&(1, Event::Out(2))) && r.over() && r.rank(0) == 1, "{said:?}");
    }
    /// The slide goes from car to car, and the one that began it drives on.
    #[test]
    fn slides_spread() {
        let mut r = race(0, Setup { people: 1, bots: 4, pads: false, slide: true, ..Setup::default() });
        r.time = 1.0;
        for i in 0..5 {
            let s = 20.0 + [0.0, 6.0, 11.0, 16.0, 21.0][i];
            let (p, d) = r.track.spot(s);
            let v = if i == 0 { 38.0 } else { 14.0 };
            r.cars[i] = Car { at: p, go: d.map(|d| d * v), yaw: angle(d), done: s, next: (s / r.track.gap) as usize, lap: 1, bot: i > 0, flat: true, boost: if i == 0 { 1.0 } else { 0.0 }, ..Car::default() };
        }
        let mut down = 0;
        for _ in 0..240 {
            down += r.step().iter().filter(|e| matches!(e, (0, Event::Takedown(_)))).count();
            assert!(r.cars[0].wreck <= 0.0 && r.cars.iter().all(|c| c.tumble == 0.0));
        }
        println!("{down} slid"); assert!(down >= 2, "{down}");
    }
}
