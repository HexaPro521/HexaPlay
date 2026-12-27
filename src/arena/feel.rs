//! What makes a game feel alive: sounds, sparks, shaking, squashing. It only watches what happens in the world and never
//! changes it, so it may differ between devices and use any numbers.

use super::math::*;
use super::render::{Cam, FLAT, Obj, Shape, turn};
use super::world::{Body, Floor, Fx, Goal, HZ, W};
use crate::rng::Rng;
use crate::sound::{Ear, Sfx};
use crate::theme::*;
use eframe::egui::Color32;

struct Part {
    p: V3,
    v: V3,
    age: f32,
    life: f32,
    r: f32,
    pull: f32,
    c: Color32,
    s: Shape,
}
#[derive(Clone)]
struct Was {
    p: V3,
    v: V3,
    on: bool,
    out: bool,
    fin: bool,
    score: i32,
    fist: i32,
}
pub struct Feel {
    pub me: Option<usize>,
    pub ear: Ear,
    /// Large words that jump at the player, and how old they are.
    pub word: Option<(String, Color32, f32)>,
    pub flash: Option<(Color32, f32)>,
    parts: Vec<Part>,
    shake: f32,
    /// How squashed each hero is: how much, and since when.
    squash: Vec<(f32, f32)>,
    was: Vec<Was>,
    text: String,
    streak: (i32, i32),
    led: i32,
    steps: i32,
    rng: Rng,
    last: f64,
}
impl Default for Feel {
    fn default() -> Feel {
        Feel { me: None, ear: Ear::default(), word: None, flash: None, parts: vec![], shake: 0.0, squash: vec![], was: vec![], text: String::new(), streak: (0, 0), led: 0, steps: 0, rng: Rng::new(5), last: 0.0 }
    }
}
fn tune(w: &W) -> u8 {
    match w.mini.goal { Goal::Most => 0, Goal::First => 1, Goal::Last => 2 }
}
impl Feel {
    fn r(&mut self) -> f32 {
        self.rng.below(2001) as f32 / 1000.0 - 1.0
    }
    fn say(&mut self, t: &str, c: Color32) {
        self.word = Some((t.into(), c, 0.0));
    }
    fn sparks(&mut self, p: V3, n: usize, fast: f32, r: f32, c: Color32) {
        for k in 0..n {
            let (x, z, y) = (self.r(), self.r(), self.r().abs());
            let c = if k % 3 == 0 { WHITE } else { c };
            self.parts.push(Part { p, v: v(x * fast, (0.4 + y) * fast, z * fast), age: 0.0, life: 0.45 + 0.3 * y, r, pull: 14.0, c, s: if k % 2 == 0 { Shape::Ball } else { Shape::Cube } });
        }
    }
    /// A ring that runs outwards over the floor.
    fn wave(&mut self, p: V3, size: f32, c: Color32) {
        self.parts.push(Part { p: p + v(0.0, 0.08, 0.0), v: O, age: 0.0, life: 0.35, r: size, pull: 0.0, c, s: Shape::Ring });
    }
    fn hit(&mut self, k: f32) {
        self.shake = self.shake.max(k);
        self.ear.buzz = self.ear.buzz.max((k * 90.0) as u32);
    }
    /// A new game begins, or one that was already going on.
    pub fn reset(&mut self) {
        let me = self.me;
        *self = Feel { me, last: self.last, ..Feel::default() };
    }

    /// Compares the world with the one a step before.
    pub fn after(&mut self, w: &W) {
        self.steps += 1;
        let new = self.was.len() != w.n();
        self.squash.resize(w.n(), (0.0, 9.0));
        let me = self.me.filter(|i| *i < w.n());
        // How loud something is: the own things most, those of a crowd hardly.
        let crowd = (4.0 / w.n() as f32).sqrt().min(1.0);
        let loud = |i: usize| if Some(i) == me { 1.0 } else { 0.4 * crowd };
        if !new && w.t <= 0 {
            match w.t {
                t if t < 0 && -t % HZ == 0 && -t <= 3 * HZ => self.ear.play(Sfx::Count, 0.7, 1.0),
                0 => self.ear.play(Sfx::Go, 0.9, 1.0),
                _ => {}
            }
        }
        if !new && w.t > 0 {
            for i in 0..w.n() {
                let (a, h) = (self.was[i].clone(), &w.h[i]);
                let mine = Some(i) == me;
                let c = SEATS[super::colour(w, i)];
                if h.out.is_some() {
                    if !a.out {
                        self.sparks(a.p.at(a.p.y.max(0.3)), 14, 6.0, 0.16, c);
                        self.wave(a.p, 2.6, c);
                        if mine {
                            self.ear.play(Sfx::Lose, 0.9, 1.0);
                            self.hit(1.0);
                            self.flash = Some((RED, 0.0));
                        } else {
                            self.ear.play(Sfx::Out, 0.6 * crowd.max(0.6), 0.9 + 0.2 * self.rng.below(100) as f32 / 100.0);
                            self.hit(0.25);
                        }
                    }
                    continue;
                }
                if h.fin.is_some() && !a.fin {
                    self.sparks(h.p + v(0.0, 0.8, 0.0), 18, 6.0, 0.14, GOLD);
                    self.ear.play(Sfx::Fin, loud(i), 1.0);
                    if mine {
                        let n = w.place(i);
                        self.say(&format!("{n}{}!", match n { 1 => "st", 2 => "nd", 3 => "rd", 21 | 31 => "st", 22 | 32 => "nd", 23 => "rd", _ => "th" }), GOLD);
                    }
                }
                let d = h.score - a.score;
                if d > 0 {
                    // Several in a short time climb up the scale.
                    if mine {
                        self.streak = if w.t - self.streak.1 < 40 { (self.streak.0 + 1, w.t) } else { (0, w.t) };
                        // Points for time come every moment; those only tick.
                        self.ear.play(Sfx::Coin, 0.75, 2f32.powf(self.streak.0.min(7) as f32 * 2.0 / 12.0));
                        self.squash[i] = (0.22, 0.0);
                        self.sparks(h.p + v(0.0, 1.0, 0.0), 5, 3.5, 0.09, GOLD);
                    } else if w.n() <= 6 {
                        self.ear.play(Sfx::Coin, 0.12, 0.8);
                    }
                } else if d < 0 && mine {
                    self.ear.play(Sfx::Bad, 0.8, 1.0);
                    self.hit(0.6);
                    self.flash = Some((RED, 0.0));
                }
                if h.fist > a.fist {
                    self.ear.play(Sfx::Punch, 0.8 * loud(i), 1.0);
                }
                // Put back to the start: that was a fall.
                if (h.p - a.p).len() > 2.0 {
                    self.sparks(a.p, 8, 4.0, 0.14, c);
                    self.ear.play(Sfx::Out, 0.7 * loud(i), 1.2);
                    if mine { self.hit(0.6) }
                    continue;
                }
                let kick = (h.v - a.v).flat().len();
                if kick > 3.2 && !matches!(w.look, Body::Sight | Body::None) {
                    let k = (kick / 9.0).min(1.0);
                    self.ear.play(Sfx::Bump, loud(i) * (0.4 + 0.6 * k), 1.25 - 0.4 * k);
                    self.squash[i] = (-0.3 * k - 0.1, 0.0);
                    self.sparks(h.p + v(0.0, 0.6, 0.0), 3 + (k * 6.0) as usize, 3.0 + 4.0 * k, 0.1, WHITE);
                    if mine {
                        self.hit(0.25 + 0.55 * k);
                        self.wave(h.p, 1.2 + k, WHITE);
                    }
                }
                if a.on && !h.on && h.v.y > 2.0 {
                    self.ear.play(Sfx::Jump, 0.6 * loud(i), 0.95 + 0.1 * (i % 3) as f32);
                    self.squash[i] = (0.3, 0.0);
                } else if !a.on && h.on && a.v.y < -3.0 {
                    self.ear.play(Sfx::Land, 0.7 * loud(i), 1.0);
                    self.squash[i] = (-0.32, 0.0);
                    self.dust(h.p, 5);
                } else if h.on && w.n() <= 12 && h.v.flat().len() > 3.0 && (w.t + i as i32 * 3) % 7 == 0 && matches!(w.look, Body::Hero | Body::Car) {
                    self.dust(h.p, 1);
                }
            }
            for (p, _, t, kind) in &w.fx {
                if *t == w.t && *kind == Fx::Burst {
                    let near = me.map_or(0.5, |i| 1.0 - ((w.h[i].p - *p).len() / 9.0).min(0.85));
                    self.ear.play(Sfx::Pop, 0.8 * near, 0.85 + 0.3 * self.rng.below(100) as f32 / 100.0);
                    if near > 0.6 { self.shake = self.shake.max(0.35 * near) }
                }
            }
            let left = w.mini.secs - w.t / HZ;
            if w.end.is_none() {
                if w.text != self.text && !w.text.is_empty() {
                    self.ear.play(Sfx::Call, 0.7, 1.0);
                }
                let live = w.live().len();
                if w.mini.goal == Goal::Last {
                    let was = self.was.iter().filter(|a| !a.out).count();
                    if live != was && w.n() > 3 && (2..=3).contains(&live) {
                        self.say(if live == 2 { "Final two!" } else { "3 left!" }, GOLD);
                        self.ear.play(Sfx::Call, 0.6, 1.2);
                    }
                } else if w.t % HZ == 0 && left == 10 {
                    self.say("10 seconds!", WHITE);
                }
                if w.t % HZ == 0 && (1..=5).contains(&left) {
                    self.ear.play(Sfx::Tick, 0.7, 1.0 + (5 - left) as f32 * 0.06);
                }
                if let Some(i) = me && w.mini.goal == Goal::Most && w.t > 5 * HZ && w.t - self.led > 6 * HZ && w.h[i].score > self.was[i].score {
                    let others = w.h.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, h)| h.score).max().unwrap_or(0);
                    if w.h[i].score > others && self.was[i].score <= others {
                        self.led = w.t;
                        self.say("You lead!", GOLD);
                    }
                }
            } else if w.end == Some(w.t) {
                let first: Vec<usize> = (0..w.n()).filter(|i| w.place(*i) == 1).collect();
                self.ear.play(if me.is_none_or(|i| first.contains(&i)) { Sfx::Win } else { Sfx::End }, 0.9, 1.0);
                for i in first.into_iter().take(3) {
                    for k in 0..45 {
                        let c = [GOLD, PINK, BLUE, GREEN, WHITE][k % 5];
                        let (x, z, y) = (self.r(), self.r(), self.r().abs());
                        self.parts.push(Part { p: w.h[i].p + v(x, 0.5, z), v: v(x * 4.0, 5.0 + y * 5.0, z * 4.0), age: 0.0, life: 1.6 + y, r: 0.09, pull: 6.0, c, s: Shape::Cube });
                    }
                }
            }
        }
        self.ear.music = (w.t > 0 && w.end.is_none()).then(|| (tune(w), if w.mini.secs - w.t / HZ <= 10 { 1.18 } else { 1.0 }));
        self.text = w.text.clone();
        self.was = w.h.iter().map(|h| Was { p: h.p, v: h.v, on: h.on, out: h.out.is_some(), fin: h.fin.is_some(), score: h.score, fist: h.fist }).collect();
        let much = self.parts.len().saturating_sub(300);
        self.parts.drain(..much);
    }
    fn dust(&mut self, p: V3, n: usize) {
        for _ in 0..n {
            let (x, z) = (self.r(), self.r());
            self.parts.push(Part { p: p + v(x * 0.25, 0.1, z * 0.25), v: v(x * 1.3, 0.7, z * 1.3), age: 0.0, life: 0.4, r: 0.13, pull: 0.0, c: Color32::from_gray(215), s: Shape::Ball });
        }
    }

    /// Time goes on, once for each picture. Hands over what is to be heard.
    pub fn tick(&mut self, now: f64) -> Ear {
        let dt = ((now - self.last) as f32).clamp(0.0, 0.1);
        self.last = now;
        // After a break, not everything at once.
        if self.steps > 12 {
            self.parts.clear();
            self.ear.list.clear();
            (self.word, self.flash, self.shake, self.ear.buzz) = (None, None, 0.0, 0);
        }
        self.steps = 0;
        for p in &mut self.parts {
            p.age += dt;
            p.v.y -= p.pull * dt;
            p.p += p.v * dt;
            if p.pull > 0.0 && p.pull < 10.0 {
                // Confetti sails.
                p.v = p.v * (1.0 - 1.6 * dt);
            }
        }
        self.parts.retain(|p| p.age < p.life);
        self.shake *= (1.0 - 5.5 * dt).max(0.0);
        self.squash.iter_mut().for_each(|s| s.1 += dt);
        let old = |a: &mut f32, end: f32| { *a += dt; *a < end };
        if !self.word.as_mut().is_none_or(|w| old(&mut w.2, 1.3)) { self.word = None }
        if !self.flash.as_mut().is_none_or(|f| old(&mut f.1, 0.35)) { self.flash = None }
        Ear { music: self.ear.music, ..std::mem::take(&mut self.ear) }
    }
    /// Shakes the camera, and goes close to the winner in the end.
    pub fn camera(&self, w: &W, c: &mut Cam, now: f64) {
        let k = self.shake * self.shake.min(1.0) * c.half.x * 0.05;
        let t = now as f32;
        c.c += v((t * 71.0).sin() * k, (t * 97.0).sin() * k * 0.7, (t * 83.0).cos() * k);
        if let Some(e) = w.end && !matches!(w.look, Body::Sight | Body::None) {
            let first: Vec<usize> = (0..w.n()).filter(|i| w.place(*i) == 1).collect();
            let x = ((w.t - e) as f32 / 26.0 - 0.15).clamp(0.0, 1.0);
            let x = x * x * (3.0 - 2.0 * x);
            if let [i] = first[..] && w.h[i].p.y > -3.0 {
                // Room above the hat, for the name.
                let up = if w.look == Body::OnBall { 2.6 } else { 1.5 };
                c.c = c.c.mix(w.h[i].p + v(0.0, up, 0.0), x);
                c.half = c.half.mix(v(2.8, up + 0.5, 1.8), x);
                c.pitch += (0.45 - c.pitch) * x;
            }
        }
    }
    /// Adds the sparks, squashes the heroes, and shows the player which one is theirs.
    pub fn paint(&self, w: &W, all: &mut Vec<Obj>, at: impl Fn(usize) -> V3, now: f64) {
        for o in all.iter_mut().filter(|o| (1000..1000 + 40 * MOST as u32).contains(&o.key)) {
            let i = (o.key - 1000) as usize / 40;
            let Some((k, age)) = self.squash.get(i).copied().filter(|s| s.1 < 0.6) else { continue };
            let y = 1.0 + k * (-7.0 * age).exp() * (age * 20.0).cos();
            let (x, p) = (1.0 / y.sqrt(), at(i));
            let d = o.p - p;
            o.p = p + v(d.x * x, d.y * y, d.z * x);
            o.d = v(o.d.x * x, o.d.y * y, o.d.z * x);
        }
        for p in &self.parts {
            let k = p.age / p.life;
            let (d, c) = if p.s == Shape::Ring {
                let r = p.r * (0.3 + 0.7 * k) * 2.0;
                (v(r, 0.5 * (1.0 - k), r), p.c)
            } else {
                let r = p.r * 2.0 * (1.0 - k * k);
                (v(r, r, r), p.c)
            };
            let q = if p.s == Shape::Cube { turn(p.age * 7.0 + p.r * 90.0, p.age * 9.0, 0.0) } else { FLAT };
            all.push(Obj { key: 0, s: p.s, p: p.p, d, q, c });
        }
        if let Some(i) = self.me.filter(|i| *i < w.n() && w.playing(*i) && w.end.is_none()) && matches!(w.look, Body::Hero | Body::OnBall | Body::Car | Body::Tank) {
            let p = at(i);
            let g = w.ground(p + v(0.0, 0.2, 0.0));
            let t = now as f32;
            if g > -5.0 && w.mini.id != "tilt" && w.floor != Floor::None {
                let r = (if w.look == Body::Hero { 1.35 } else { 2.1 }) + 0.12 * (t * 6.0).sin();
                all.push(Obj { key: 0, s: Shape::Ring, p: v(p.x, g + 0.05, p.z), d: v(r, 0.35, r), q: FLAT, c: WHITE });
            }
            if w.t < 2 * HZ {
                let up = if w.look == Body::OnBall { 3.9 } else { 2.5 };
                all.push(Obj { key: 0, s: Shape::Cone, p: p + v(0.0, up + 0.25 * (t * 7.0).sin().abs(), 0.0), d: v(0.5, 0.6, 0.5), q: turn(0.0, std::f32::consts::PI, 0.0), c: GOLD });
            }
        }
    }
}
