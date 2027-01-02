//! 78 small games in 3D for up to 32, alone or in a row as a party. Robots take the free places.
//! The device that leads gives the beat; everybody computes the same world from the same steps.

pub mod feel;
pub mod last;
pub mod math;
pub mod most;
pub mod race;
pub mod render;
pub mod skill;
pub mod world;

use crate::games::{Cx, Table, bold};
use crate::theme::{self, *};
use eframe::egui::{Align2, Color32, CornerRadius, Event, FontId, Key, Pos2, Rect, Role, Sense, Stroke, TouchId, TouchPhase, Ui, Vec2, WidgetInfo, pos2, vec2};
use math::*;
use render::{Cam, FLAT, Renderer, Scene, Shape, turn};
use serde_json::{Value, json};
use world::{Body, DT, Floor, Fx, Goal, HZ, Level, Mini, READY, W};

pub fn all() -> impl Iterator<Item = &'static Mini> {
    last::ALL.iter().chain(&most::ALL).chain(&race::ALL).chain(&skill::ALL)
}
pub fn find(id: &str) -> Option<&'static Mini> {
    all().find(|m| m.id == id)
}
/// Several games in a row, by lot.
pub const CUPS: [(&str, usize); 2] = [("party5", 5), ("party10", 10)];
const ROBOTS: [&str; MOST] = [
    "Bolt", "Rusty", "Pixel", "Gizmo", "Widget", "Sprocket", "Cog", "Chip", "Dynamo", "Gadget", "Tinker", "Rivet", "Clank", "Beep", "Turbo", "Zippy",
    "Socket", "Piston", "Copper", "Magnet", "Buzz", "Servo", "Diode", "Spark", "Ratchet", "Tin", "Whirr", "Nickel", "Fuse", "Boop", "Crank", "Orbit",
];
/// Points in a party, by place. Among many, they go down evenly instead, so that every place counts.
fn worth(place: usize, n: usize) -> i32 {
    if n <= 6 {
        return [10, 7, 5, 3, 2, 1][place.clamp(1, 6) - 1];
    }
    ((n - place) * 10 / (n - 1)) as i32 + match place { 1 => 3, 2 => 2, 3 => 1, _ => 0 }
}
const BOARD: i32 = 7 * HZ;

pub fn name(names: &[String], i: usize) -> &str {
    names.get(i).map_or(ROBOTS[i], |n| n)
}

// The picture ----------------------------------------------------------------------------

fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    a.lerp_to_gamma(b, k.clamp(0.0, 1.0))
}
fn tile(w: &W, c: usize, g: i32) -> Color32 {
    let base = WORLDS[w.theme][2 + (c % w.gw + c / w.gw) % 2];
    match w.mini.id {
        "tiles" if g > 1 => mix(GOLD, RED, g as f32 / 20.0),
        "lava" => mix(WORLDS[2][3], ORANGE, g as f32 / 9.0),
        "bombers" => match g { 0 => base, 1 => WOOD, _ => STONE },
        "maze" | "dots" => if g == 0 { WORLDS[w.theme][4] } else { base },
        "ghosts" | "snowballs" | "tanks" if g > 0 => STONE,
        "plates" if g >= 10 => [RED, BLUE, GOLD, GREEN][g as usize - 10],
        _ => match g {
            10..=14 => CALLED[g as usize - 10].0,
            20..=25 => mix(SEATS[g as usize - 20], base, 0.12),
            30..=36 => mix(RED, BLUE, (g - 30) as f32 / 6.0),
            41 => GREEN,
            42 => GOLD,
            _ if w.mini.id == "snowroll" => mix(WORLDS[1][4], base, g as f32 / 50.0),
            _ => base,
        },
    }
}
fn floor(w: &W, s: &mut Scene) {
    let c = WORLDS[w.theme];
    match w.floor {
        Floor::None => {}
        Floor::Disc(r) => {
            let q = if w.mini.id == "tilt" { turn(0.0, w.s[1].atan(), -w.s[0].atan()) } else { FLAT };
            s.put(0, Shape::Tube, v(0.0, -0.35, 0.0), v(r * 2.0, 0.7, r * 2.0), q, c[4]);
            for (k, y) in [(1.0, 0.0), (0.72, 0.012), (0.4, 0.024)] {
                s.put(0, Shape::Tube, v(0.0, y - 0.02, 0.0), v(r * 2.0 * k, 0.04, r * 2.0 * k), q, if k == 0.72 { c[3] } else { c[2] });
            }
        }
        Floor::Rect(x, z) => {
            // Long tracks bring their own ground.
            if z > 30.0 { return }
            s.cube(v(0.0, -0.36, 0.0), v(x * 2.0, 0.68, z * 2.0), c[4]);
            let (n, m) = ((x / 0.8).round().max(1.0), (z / 0.8).round().max(1.0));
            let (dx, dz) = (x * 2.0 / n, z * 2.0 / m);
            for i in 0..n as i32 {
                for j in 0..m as i32 {
                    s.cube(v((i as f32 + 0.5) * dx - x, -0.01, (j as f32 + 0.5) * dz - z), v(dx, 0.02, dz), c[2 + ((i + j) % 2) as usize]);
                }
            }
        }
        Floor::Tiles(size) => {
            for (i, g) in w.grid.iter().enumerate().filter(|g| *g.1 >= 0) {
                let (top, p) = ((w.tall)(*g), w.mid(i));
                let low = if top > 2.0 || w.mini.id == "lava" { -1.5 } else { -0.5 };
                s.cube(p.at((top + low) / 2.0), v(size * 0.965, top - low, size * 0.965), tile(w, i, *g));
            }
        }
    }
}

/// Two large teams have two colours.
fn colour(w: &W, i: usize) -> usize {
    if w.n() > 6 && matches!(w.mini.id, "football" | "tug") { i % 2 } else { i }
}
/// A hero: a six-sided body with eyes, hands and feet, and a hat that tells them apart without colours.
fn hero(w: &W, s: &mut Scene, i: usize) {
    let h = &w.h[i];
    let c = SEATS[colour(w, i)];
    let key = |k: u32| 1000 + i as u32 * 40 + k;
    let yaw = h.face.x.atan2(h.face.z);
    let run = h.v.flat().len();
    let won = w.end.is_some() && w.place(i) == 1;
    let t = w.t as f32;
    let mut p = h.p;
    let mut lean = (run * 0.03).min(0.25);
    let mut roll = 0.0;
    if won {
        p.y += (t * 0.25).sin().abs() * 0.6;
    }
    if h.stun > 0 && w.end.is_none() {
        roll = (t * 0.9).sin() * 0.35;
        lean = -0.2;
    }
    match w.mini.id {
        "wire" => roll = -h.a * 0.9,
        "storm" if h.i.a && h.b < 1.0 => lean = 0.0,
        "flap" => lean = -h.v.y * 0.06,
        "tug" => lean = -0.35,
        _ => {}
    }
    let (sy, cy) = yaw.sin_cos();
    // From the hero's own right, up and front to the world.
    let at = |x: f32, y: f32, z: f32| {
        let (sr, cr) = roll.sin_cos();
        let (x, y) = (x * cr - y * sr, x * sr + y * cr);
        let (sp, cp) = lean.sin_cos();
        let (y, z) = (y * cp - z * sp, y * sp + z * cp);
        p + v(x * cy + z * sy, y, z * cy - x * sy)
    };
    let q = turn(yaw, lean, roll);
    let mut up = 0.0;
    match w.look {
        Body::None => return,
        Body::Sight => {
            s.put(key(0), Shape::Ring, p, v(1.0, 2.2, 1.0), turn(0.0, 1.571, 0.0), c);
            s.ball(key(1), p, 0.09, c);
            return;
        }
        Body::Ship => {
            let up = w.mini.id == "moon";
            let q = if up { FLAT } else { turn(yaw, 1.571, 0.0) };
            let m = p + v(0.0, if up { 0.7 } else { 0.0 }, 0.0);
            s.put(key(0), Shape::Cone, m, v(0.8, 1.3, 0.8), q, c);
            s.put(key(1), Shape::Ball, m + if up { v(0.0, 0.0, 0.25) } else { v(0.0, 0.2, 0.0) }, v(0.4, 0.4, 0.4), FLAT, WHITE);
            if (up && h.a > 0.0) || (!up && h.i.d != O) {
                let f = if up { v(0.0, -0.9, 0.0) } else { -h.face * 0.8 };
                let k = 0.35 + 0.15 * (t * 2.1).sin();
                s.ball(key(2), m + f, k, ORANGE);
            }
            return;
        }
        Body::OnBall => {
            let r = if w.mini.id == "snowroll" { h.a } else { w.r };
            let spin = turn(yaw, h.p.flat().len() * 1.3, 0.0);
            s.put(key(30), Shape::Ball, p + v(0.0, r, 0.0), v(r, r, r) * 2.0, spin, if w.mini.id == "snowroll" { WHITE } else { mix(c, WHITE, 0.45) });
            s.put(key(31), Shape::Ring, p + v(0.0, r, 0.0), v(r * 2.04, r * 0.9, r * 2.04), spin, c);
            up = r * 1.92;
        }
        Body::Car | Body::Tank => {
            let tank = w.look == Body::Tank;
            s.put(key(30), Shape::Cube, at(0.0, 0.32, 0.0), v(1.05, 0.36, 1.45), turn(yaw, 0.0, 0.0), c);
            for (k, (x, z)) in [(-0.52, -0.45), (0.52, -0.45), (-0.52, 0.45), (0.52, 0.45)].into_iter().enumerate() {
                s.put(key(31 + k as u32), Shape::Tube, at(x, 0.2, z), v(0.42, 0.2, 0.42), turn(yaw, 0.0, 1.571), COAL);
            }
            if tank {
                s.put(key(36), Shape::Tube, at(0.0, 0.62, 0.75), v(0.2, 1.1, 0.2), turn(yaw, 1.571, 0.0), COAL);
            }
            up = 0.4;
        }
        Body::Boat => {
            s.put(key(30), Shape::Ball, at(0.0, 0.1, 0.0), v(1.0, 0.5, 2.0), turn(yaw, 0.0, 0.0), WOOD);
            let a = h.a * if h.k == 1 { 1.0 } else { -1.0 };
            for (k, x) in [-0.85f32, 0.85].into_iter().enumerate() {
                let on = if a * -x > 0.0 { h.a } else { 0.0 };
                s.put(key(31 + k as u32), Shape::Cube, at(x, 0.35 - on * 0.2, -on * 0.5), v(1.1, 0.07, 0.16), turn(yaw, 0.0, 0.3 * x.signum()), WHITE);
            }
            up = 0.2;
        }
        Body::Hero => {}
    }
    let b = |x: f32, y: f32, z: f32| at(x, y + up, z);
    // Steps: feet and hands go back and forth.
    let step = if h.on && run > 0.4 && w.look == Body::Hero { (t * 0.55 + i as f32).sin() * (run * 0.07).min(0.32) } else { 0.0 };
    let air = !h.on || h.p.y > 0.05 && h.v.y.abs() > 0.5;
    let hands = if won || air { 0.95 } else { 0.5 };
    let dark = mix(c, COAL, 0.45);
    s.put(key(0), Shape::Hex, b(0.0, 0.58, 0.0), v(0.86, 0.84, 0.8), q, c);
    for (k, x) in [-1.0f32, 1.0].into_iter().enumerate() {
        let k = k as u32;
        s.put(key(1 + k), Shape::Ball, b(x * 0.2, 0.09, step * x), v(0.3, 0.2, 0.4), q, dark);
        // A blow: the right hand shoots forward and is large for a moment.
        let blow = if k == 1 && w.t > 0 { ((h.fist - 12) as f32 / 8.0).clamp(0.0, 1.0) } else { 0.0 };
        let size = 0.22 + 0.24 * blow;
        s.put(key(3 + k), Shape::Ball, b(x * (0.52 - 0.3 * blow), hands + 0.1 * blow, -step * x + 0.06 + 0.95 * blow), v(size, size, size), q, dark);
        s.put(key(5 + k), Shape::Ball, b(x * 0.16, 0.7, 0.35), v(0.2, 0.26, 0.12), q, WHITE);
        s.put(key(7 + k), Shape::Ball, b(x * 0.16, 0.7, 0.405), v(0.1, 0.14, 0.06), q, COAL);
    }
    let mut hat = |k: u32, shape, x: f32, y: f32, z: f32, d: V3, c: Color32| s.put(key(10 + k), shape, b(x, y, z), d, q, c);
    match i {
        0 => hat(0, Shape::Cone, 0.0, 1.2, 0.0, v(0.42, 0.55, 0.42), WHITE),
        1 => [-1.0f32, 1.0].into_iter().enumerate().for_each(|(k, x)| hat(k as u32, Shape::Ball, x * 0.2, 1.17, 0.0, v(0.16, 0.5, 0.14), WHITE)),
        2 => {
            hat(0, Shape::Tube, 0.0, 1.02, 0.0, v(0.8, 0.06, 0.8), COAL);
            hat(1, Shape::Tube, 0.0, 1.2, 0.0, v(0.5, 0.34, 0.5), COAL);
        }
        3 => (0..3).for_each(|k| hat(k, Shape::Cone, 0.0, 1.08, 0.2 - 0.2 * k as f32, v(0.14, 0.3, 0.2), WHITE)),
        4 => {
            hat(0, Shape::Ball, 0.0, 1.02, 0.0, v(0.62, 0.34, 0.6), WHITE);
            hat(1, Shape::Cube, 0.0, 0.99, 0.36, v(0.44, 0.05, 0.3), WHITE);
        }
        _ => {
            hat(0, Shape::Tube, 0.0, 1.14, 0.0, v(0.05, 0.3, 0.05), COAL);
            hat(1, Shape::Ball, 0.0, 1.36, 0.0, v(0.22, 0.22, 0.22), RED);
        }
    }
    match w.mini.id {
        "tails" if h.c <= 0.0 => (0..4).for_each(|k| s.put(key(20 + k), Shape::Ball, b((t * 0.3 + k as f32).sin() * 0.06, 0.35 + 0.06 * k as f32, -0.45 - 0.17 * k as f32), v(0.2, 0.2, 0.2), q, RED)),
        "frogs" if h.a > 0.05 => {
            let (a, e) = (b(0.0, 0.5, 0.35), h.p + h.face * h.a + v(0.0, 0.8, 0.0));
            s.bar(a, e, 0.07, PINK);
            s.ball(key(20), e, 0.2, PINK);
        }
        "moles" => {
            let swing = (h.b / 9.0).clamp(0.0, 1.0);
            s.put(key(20), Shape::Tube, b(0.52, 0.85, 0.3), v(0.08, 0.7, 0.08), turn(yaw, 0.3 + swing * 1.2, 0.0), WOOD);
            s.put(key(21), Shape::Cube, b(0.52, 1.15 - swing * 0.35, 0.4 + swing * 0.35), v(0.3, 0.3, 0.5), turn(yaw, 0.3 + swing * 1.2, 0.0), STONE);
        }
        "fishing" => s.bar(b(0.4, 0.6, 0.3), v(h.p.x, 2.0, -1.2), 0.035, WOOD),
        "bowling" if h.c <= 0.0 && h.k < 4 => {
            (1..7).for_each(|k| s.ball(0, v(h.home.x + h.a * 0.125 * k as f32 * 0.8, 0.08, 0.9 - 0.8 * k as f32), 0.09, GOLD));
        }
        "curling" if h.k < 3 => (2..8).for_each(|k| s.ball(0, h.p + h.face * (k as f32 * 0.7) + v(0.0, 0.1, 0.0), 0.07, c)),
        _ => {}
    }
}

pub fn draw(w: &W) -> Scene {
    let mut s = Scene::default();
    floor(w, &mut s);
    let gone = |i: usize| w.h[i].out.is_some();
    (0..w.n()).filter(|i| !gone(*i)).for_each(|i| hero(w, &mut s, i));
    for t in &w.things {
        let mut c = t.c;
        if matches!((w.mini.id, t.k), ("skydive", 2)) {
            c = c.gamma_multiply(0.35);
        }
        s.put(10_000 + t.id, t.s, t.p, t.d, turn(t.yaw, if w.mini.id == "beat" { 1.571 } else { 0.0 }, 0.0), c);
        // What some of them are.
        let f = if t.v.flat().len() > 0.05 { t.v.flat().unit() } else { v(0.0, 0.0, 1.0) };
        let k = 20_000 + t.id * 8;
        let r = t.d.x / 2.0;
        match (w.mini.id, t.k) {
            ("sheep" | "count", 1) => {
                s.ball(k, t.p + f * r * 0.95 + v(0.0, r * 0.3, 0.0), r * 0.5, COAL);
            }
            ("ducks", 1) => s.ball(k, t.p + f * 0.2 + v(0.0, 0.28, 0.0), 0.18, ORANGE),
            ("ghosts", 1) | ("dots", 2) => [-1.0, 1.0].into_iter().enumerate().for_each(|(n, x)| s.ball(k + n as u32, t.p + f * r * 0.85 + f.side() * (x * r * 0.4) + v(0.0, r * 0.3, 0.0), r * 0.24, COAL)),
            ("bull", 1) => {
                let i = w.things.iter().position(|o| o.id == t.id).unwrap_or(0);
                let f = if t.v == O { v(w.s[2 + i * 2], 0.0, w.s[3 + i * 2]) } else { f };
                s.ball(k, t.p + f * 0.95 + v(0.0, 0.35, 0.0), 0.45, mix(t.c, COAL, 0.3));
                [-1.0, 1.0].into_iter().enumerate().for_each(|(n, x)| s.put(k + 1 + n as u32, Shape::Cone, t.p + f * 1.0 + f.side() * (x * 0.42) + v(0.0, 0.8, 0.0), v(0.18, 0.5, 0.18), FLAT, WHITE));
                if t.v == O {
                    (3..14).for_each(|n| s.ball(0, (t.p + f * (n as f32 * 0.6)).at(0.05), 0.08, RED));
                }
            }
            ("meteors", 1) => {
                let near = 1.0 - (t.p.y / 14.0).clamp(0.0, 1.0);
                s.put(k, Shape::Tube, t.p.at(0.03), v(t.a * 2.0, 0.03, t.a * 2.0), FLAT, RED.gamma_multiply(0.2 + 0.5 * near));
            }
            ("coins" | "balloons" | "eggs", 1) if t.p.y > 1.0 => s.put(k, Shape::Tube, t.p.at(0.03), v(r * 2.0, 0.02, r * 2.0), FLAT, COAL.gamma_multiply(0.35)),
            ("hotbomb" | "bombers", 1) => s.ball(k, t.p + v(0.0, t.d.y * 0.62, 0.0), 0.12, if w.t / 3 % 2 == 0 { GOLD } else { RED }),
            ("moles", 1) if t.n == -2 => (0..5).for_each(|n| { let d = dir(n as f32 * 1.256) * 0.3; s.put(0, Shape::Cone, t.p + d + v(0.0, 0.45, 0.0), v(0.14, 0.3, 0.14), FLAT, WHITE) }),
            ("road", 1) => s.cube(t.p + v(0.0, 0.55, 0.0), v(t.d.x * 0.55, 0.45, 1.0), mix(t.c, WHITE, 0.6)),
            _ => {}
        }
    }
    if w.mini.id == "goals" {
        for k in 0..6 {
            let m = dir((k as f32 + 0.5) * TAU / 6.0);
            let who = (0..w.n()).find(|i| w.h[*i].k == k && !gone(*i));
            let (c, high) = who.map_or((STONE, 0.9), |i| (SEATS[i], 0.08));
            s.put(0, Shape::Cube, (m * 6.0).at(high / 2.0), v(6.6, high, 0.25), turn(m.x.atan2(m.z), 0.0, 0.0), c);
        }
    }
    for (n, (p, c, t0, kind)) in w.fx.iter().enumerate() {
        let a = (w.t - t0) as f32 * DT;
        if *kind == Fx::Burst && a < 0.7 {
            for k in 0..9 {
                let d = dir(k as f32 * 0.7 + n as f32) * (2.0 + (k % 3) as f32) * a;
                let r = 0.24 * (1.0 - a / 0.7);
                s.cube(*p + d + v(0.0, 0.4 + 4.5 * a - 7.0 * a * a, 0.0), v(r, r, r), if k % 3 == 0 { WHITE } else { *c });
            }
        }
    }
    if w.mini.id == "tilt" {
        let (a, b) = (w.s[0], w.s[1]);
        s.all.iter_mut().skip(4).for_each(|o| o.p.y -= o.p.x * a + o.p.z * b);
    }
    s
}
fn sky(w: &W) -> [Color32; 2] {
    [WORLDS[w.theme][0], WORLDS[w.theme][1]]
}
/// Where to look: at this hero, or at the one in front.
fn cam(w: &W, seat: Option<usize>, was: &[V3], k: f32) -> Cam {
    let mut c = w.cam;
    if w.follow != O {
        let i = seat.filter(|i| w.playing(*i)).or_else(|| w.live().into_iter().max_by(|a, b| w.h[*a].far.total_cmp(&w.h[*b].far))).or(seat).unwrap_or(0);
        let p = was.get(i).map_or(w.h[i].p, |p| p.mix(w.h[i].p, k));
        // Not past the last lane, or the edge of the field.
        let tiles = matches!(w.floor, Floor::Tiles(_));
        let far = if tiles { w.gw as f32 * w.size() / 2.0 } else { w.h.iter().map(|h| h.home.x.abs()).fold(0.0, f32::max) + 1.1 };
        let end = (far - c.half.x).max(0.0);
        let deep = if tiles { (w.gh as f32 * w.size() / 2.0 - c.half.z).max(0.0) } else { 1e6 };
        c.c += v((p.x * w.follow.x).clamp(-end, end), p.y * w.follow.y, (p.z * w.follow.z).clamp(-deep, deep));
    }
    c
}
/// The picture in the list of games: robots play it for a moment.
pub fn thumb(r: &mut Renderer, slot: usize, m: &'static Mini) {
    let mut w = W::new(m, 0, 4, Level::Normal, 7);
    (0..READY + 110).for_each(|_| w.step());
    if w.mini.id == "bridge" {
        w = W::new(m, 0, 4, Level::Normal, 7);
        (0..READY + 40).for_each(|_| w.step());
    }
    let c = cam(&w, None, &[], 1.0);
    r.draw(slot, [336, 200], &c, &draw(&w).all, sky(&w));
}

// The table ------------------------------------------------------------------------------

struct Cup {
    games: Vec<&'static Mini>,
    at: usize,
    total: Vec<i32>,
    won: Vec<i32>,
    /// Steps that the ranking is still shown.
    board: i32,
    done: bool,
}
#[derive(Default)]
struct Hands {
    /// Fingers: where they began, where they are, and whether they steer.
    fingers: Vec<(TouchId, Pos2, Pos2, bool)>,
    touch: bool,
    last: i64,
    sent: f64,
}
pub struct Arena {
    w: W,
    cup: Option<Cup>,
    seed: u64,
    people: usize,
    robots: usize,
    level: Level,
    was: Scene,
    now: Scene,
    was_p: Vec<V3>,
    at: f64,
    beat: Option<f64>,
    hands: Hands,
    feel: feel::Feel,
}

/// With so many robots, or as many as it takes for a good game.
pub fn make(id: &str, people: usize, robots: Option<usize>, level: Level, seed: u64) -> Option<Box<dyn Table>> {
    let cup = CUPS.iter().find(|c| c.0 == id).map(|c| {
        let mut games: Vec<&'static Mini> = all().collect();
        crate::rng::Rng::new(seed ^ 0xC0FFEE).shuffle(&mut games);
        games.truncate(c.1);
        Cup { games, at: 0, total: vec![], won: vec![], board: 0, done: false }
    });
    let mini = cup.as_ref().map(|c| c.games[0]).or_else(|| find(id))?;
    let robots = robots.unwrap_or(W::robots(people));
    let w = W::new(mini, people, robots, level, seed);
    let now = draw(&w);
    let mut a = Arena { cup, seed, people, robots, level, was: Scene::default(), was_p: w.h.iter().map(|h| h.p).collect(), now, w, at: -9.0, beat: None, hands: Hands::default(), feel: Default::default() };
    if let Some(c) = &mut a.cup {
        c.total = vec![0; a.w.n()];
    }
    Some(Box::new(a))
}

fn stick(d: i64) -> V3 {
    if d == 0 { O } else { dir((d - 1) as f32 / 16.0 * TAU) }
}
impl Arena {
    fn step(&mut self) {
        if let Some(c) = &mut self.cup {
            if c.board > 0 {
                c.board -= 1;
                if c.board == 0 {
                    c.at += 1;
                    if c.at >= c.games.len() {
                        c.done = true;
                    } else {
                        let robots: Vec<bool> = self.w.h.iter().map(|h| h.bot).collect();
                        self.w = W::new(c.games[c.at], self.people, self.robots, self.level, self.seed.wrapping_add(c.at as u64 * 7919));
                        self.w.h.iter_mut().zip(robots).for_each(|(h, b)| h.bot = b);
                        self.now = Scene::default();
                    }
                }
                return;
            }
            if c.done {
                return;
            }
        } else if self.w.over_for_good() {
            return;
        }
        self.w.step();
        if self.w.over_for_good() && let Some(c) = &mut self.cup {
            c.won = (0..self.w.n()).map(|i| worth(self.w.place(i), self.w.n())).collect();
            c.total.iter_mut().zip(&c.won).for_each(|(t, w)| *t += w);
            c.board = BOARD;
        }
    }
    /// What the player holds now: a direction of 16, and the button.
    fn read(&mut self, ui: &Ui, area: Rect) -> i64 {
        let h = &mut self.hands;
        let (mut d, mut a) = (Vec2::ZERO, false);
        ui.input(|i| {
            for e in &i.events {
                if let Event::Touch { id, phase, pos, .. } = e {
                    h.touch = true;
                    match phase {
                        TouchPhase::Start if area.contains(*pos) => {
                            let steer = pos.x < area.left() + area.width() * 0.55 && !h.fingers.iter().any(|f| f.3);
                            h.fingers.retain(|f| f.0 != *id);
                            h.fingers.push((*id, *pos, *pos, steer));
                            // A short tap may be over before the next picture.
                            a |= !steer;
                        }
                        TouchPhase::Move => h.fingers.iter_mut().filter(|f| f.0 == *id).for_each(|f| f.2 = *pos),
                        TouchPhase::End | TouchPhase::Cancel => h.fingers.retain(|f| f.0 != *id),
                        _ => {}
                    }
                }
            }
            for f in &mut h.fingers {
                if f.3 {
                    let q = f.2 - f.1;
                    if q.length() > 14.0 { d = q }
                    // The stick comes along with a finger that goes far.
                    if q.length() > 60.0 { f.1 = f.2 - q.normalized() * 60.0 }
                } else {
                    a = true;
                }
            }
            let k = |a: Key, b: Key| (i.key_down(a) || i.key_down(b) || i.key_pressed(a) || i.key_pressed(b)) as i32 as f32;
            let e = vec2(k(Key::ArrowRight, Key::D) - k(Key::ArrowLeft, Key::A), k(Key::ArrowDown, Key::S) - k(Key::ArrowUp, Key::W));
            if e != Vec2::ZERO { d = e }
            a |= i.key_down(Key::Enter) || i.key_down(Key::Space) || i.key_pressed(Key::Enter) || i.key_pressed(Key::Space);
            a |= !h.touch && i.pointer.primary_down() && i.pointer.interact_pos().is_some_and(|p| area.contains(p));
        });
        let k = if d == Vec2::ZERO { 0 } else { 1 + (d.y.atan2(d.x) / std::f32::consts::TAU * 16.0).round().rem_euclid(16.0) as i64 };
        k + 17 * a as i64
    }
    fn hint(w: &W, touch: bool, tv: bool) -> &'static str {
        // The rules say what to do; this says with what.
        let button = w.fists() || w.mini.how.to_lowercase().contains("button");
        match (touch, tv, button) {
            (true, _, true) => "Left thumb: stick.  Right thumb: button.",
            (true, _, false) => "Slide your left thumb to steer.",
            (_, true, true) => "Arrows of the remote, and OK as the button.",
            (_, true, false) => "Arrows of the remote.",
            (_, _, true) => "Arrow keys or WASD.  Button: space, Enter or a click.",
            _ => "Arrow keys or WASD.",
        }
    }
}
/// Text that can be read on any picture.
pub fn put(ui: &Ui, at: Pos2, a: Align2, t: &str, size: f32, c: Color32) -> Rect {
    let p = ui.painter();
    for d in [vec2(1.5, 1.5), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
        p.text(at + d * (size / 24.0).max(0.8), a, t, bold(size), Color32::from_black_alpha(170));
    }
    p.text(at, a, t, bold(size), c)
}

impl Table for Arena {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64) {
        if let Some(n) = v["t"].as_u64() {
            for _ in 0..n.min(8) {
                self.was_p = self.w.h.iter().map(|h| h.p).collect();
                let id = self.w.mini.id;
                self.step();
                if self.w.mini.id != id || now < 0.0 {
                    self.feel.reset();
                } else if self.cup.as_ref().is_none_or(|c| c.board == 0 && !c.done) {
                    self.feel.after(&self.w);
                }
            }
            self.was = std::mem::replace(&mut self.now, draw(&self.w));
            self.at = now;
        } else if let Some(i) = v["away"].as_u64().map(|i| i as usize).filter(|i| *i < self.people) {
            // A robot goes on for somebody who left.
            self.w.h[i].bot = true;
        } else if let (Some(i), Some(k)) = (seat.filter(|i| *i < self.w.n()), v.as_i64().filter(|k| (0..34).contains(k))) {
            self.w.h[i].bot = false;
            self.w.set(i, stick(k % 17), k >= 17);
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let area = ui.available_rect_before_wrap();
        let resp = ui.interact(area, ui.scope_id().with("arena"), Sense::hover());
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, self.w.mini.name));
        let ctx = ui.ctx().clone();
        let over = self.over();
        if !over {
            // Arrows belong to the game now.
            if cx.seat.is_some() {
                ctx.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            }
            ctx.request_repaint();
        }
        if let Some(i) = cx.seat && !over {
            let k = self.read(ui, area);
            let h = &mut self.hands;
            // The button at once, the stick not too often: the relay takes only so many messages.
            if k != h.last && (k / 17 != h.last / 17 || k % 17 == 0 || cx.now - h.sent > 0.06) {
                (h.last, h.sent) = (k, cx.now);
                cx.act.push(json!(k));
            }
            // Back again after a break.
            if self.w.h[i].bot && k != 0 && h.last == k && cx.now - h.sent > 0.5 {
                h.sent = cx.now;
                cx.act.push(json!(k));
            }
        } else if self.hands.last != 0 && !over {
            self.hands.last = 0;
            cx.act.push(json!(0));
        }
        if cx.leads && !over {
            let last = *self.beat.get_or_insert(cx.now - DT as f64);
            let n = ((cx.now - last) / DT as f64).floor();
            if n >= 1.0 {
                self.beat = Some(if n > 8.0 { cx.now } else { last + n * DT as f64 });
                cx.act.push(json!({"t": n.min(8.0) as u64}));
            }
            for i in (0..self.people).filter(|i| !cx.here[*i] && !self.w.h[*i].bot) {
                cx.act.push(json!({"away": i}));
            }
        } else {
            self.beat = None;
        }

        // The picture.
        self.feel.me = cx.seat;
        cx.ear = self.feel.tick(cx.now);
        if over || self.w.end.is_some() {
            cx.ear.music = None;
        }
        let w = &self.w;
        let k = if cx.moving { ((cx.now - self.at) / DT as f64).clamp(0.0, 1.0) as f32 } else { 1.0 };
        let mut cam = cam(w, cx.seat, &self.was_p, k);
        // On a phone held upright, more from above: that fills the picture.
        if area.aspect_ratio() < 0.9 && w.follow == O && cam.pitch > 0.7 {
            cam.pitch = cam.pitch.max(1.25);
        }
        if cx.moving {
            self.feel.camera(w, &mut cam, cx.now);
        }
        if let Some(r) = cx.view.as_deref_mut() {
            if !over {
                r.watch(cx.now);
            }
            let mut all = Scene::between(&self.was, &self.now, k);
            if cx.moving {
                self.feel.paint(w, &mut all, |i| self.was_p.get(i).map_or(w.h[i].p, |p| p.mix(w.h[i].p, k)), cx.now);
            }
            // Not more points than a phone or a TV can draw smoothly.
            let scale = ui.pixels_per_point().min((if cx.tv { 1.0e6 } else { 2.4e6 } / (area.width() * area.height()).max(1.0)).sqrt()) * r.fine;
            let px = [(area.width() * scale) as u32, (area.height() * scale) as u32];
            let id = r.draw(0, px, &cam, &all, sky(w));
            eframe::egui::Image::from_texture((id, area.size())).corner_radius(CornerRadius::same(10)).paint_at(ui, area);
        }

        // Names, and what games write above the heroes.
        let small = area.width().min(area.height()) < 460.0;
        let size = if cx.tv { 18.0 } else if small { 11.0 } else { 14.0 };
        let board = self.cup.as_ref().is_some_and(|c| c.board > 0 || c.done);
        for i in (0..w.n()).filter(|i| w.h[*i].out.is_none() && !board) {
            let p = self.was_p.get(i).map_or(w.h[i].p, |p| p.mix(w.h[i].p, k));
            let high = match w.look { Body::OnBall if w.mini.id == "snowroll" => 1.3 + w.h[i].a * 2.0, Body::OnBall => 3.0, Body::Sight => 0.55, Body::Ship => 1.2, Body::Car | Body::Tank => 1.9, _ => 1.5 };
            if let Some(q) = cam.project(p + v(0.0, high, 0.0), area).filter(|q| area.contains(*q)) {
                // Among many, only people have their names above them.
                let known = if w.n() > 8 { i < self.people && !small } else { !small || w.t < 0 };
                let r = if Some(i) == cx.seat || known { put(ui, q, Align2::CENTER_BOTTOM, name(cx.names, i), size, SEATS[colour(w, i)]) } else { Rect::from_center_size(q, Vec2::ZERO) };
                // Long ones of so many would cover the game.
                if !w.h[i].tag.is_empty() && (w.n() <= 8 || i < self.people || w.h[i].tag.chars().count() < 4) {
                    put(ui, r.center_top(), Align2::CENTER_BOTTOM, &w.h[i].tag, size + 1.0, WHITE);
                }
            }
        }
        for (p, c, t0, kind) in &w.fx {
            if let (Fx::Text(n), Some(q)) = (kind, cam.project(*p, area)) {
                let a = (w.t - t0) as f32 * DT;
                put(ui, q - vec2(0.0, 40.0 * a + 14.0), Align2::CENTER_BOTTOM, &format!("{n:+}"), (size + 8.0) * (1.0 + (0.6 - a * 4.0).max(0.0)), if *n < 0 { RED } else { *c });
            }
        }
        let big = (area.height() * 0.085).clamp(22.0, 64.0);
        let top = area.center_top() + vec2(0.0, 8.0);
        if w.t > 0 && w.end.is_none() {
            let left = w.mini.secs - w.t / HZ;
            if w.mini.goal != Goal::Last || left <= 10 {
                put(ui, area.right_top() + vec2(-12.0, 8.0), Align2::RIGHT_TOP, &left.to_string(), big * 0.55, if left <= 5 { RED } else { WHITE });
            }
            let called = theme::CALLED.iter().find(|c| c.1 == w.text).map_or(WHITE, |c| c.0);
            put(ui, top, Align2::CENTER_TOP, &w.text, big * if w.text.len() > 12 { 0.6 } else { 1.0 }, called);
            if w.t < 20 && w.text.is_empty() {
                put(ui, area.center(), Align2::CENTER_CENTER, "GO!", big * 1.6, GOLD);
            }
            if cx.seat.is_some_and(|i| w.h[i].out.is_some()) {
                put(ui, area.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, "You are out", big * 0.5, WHITE);
            }
        }
        if let Some((t, c, age)) = &self.feel.word && w.end.is_none() {
            // Jumps at the player, stays, and fades.
            let k = 1.0 + 1.2 * (1.0 - age * 6.0).max(0.0).powi(2);
            put(ui, area.center_top() + vec2(0.0, area.height() * 0.24), Align2::CENTER_CENTER, t, big * 1.1 * k, c.gamma_multiply(((1.3 - age) * 4.0).clamp(0.0, 1.0)));
        }
        if let Some((c, age)) = self.feel.flash && cx.moving {
            ui.painter().rect_filled(area, 10.0, c.gamma_multiply(0.3 * (1.0 - age / 0.35)));
        }
        if self.hands.touch && w.end.is_none() && cx.seat.is_some() {
            let c = |a: u8| Color32::from_white_alpha(a);
            let r = area.right_bottom() - vec2(62.0, 62.0);
            ui.painter().circle(r, 40.0, c(if self.hands.last >= 17 { 90 } else { 32 }), Stroke::new(2.0, c(110)));
            match self.hands.fingers.iter().find(|f| f.3) {
                Some(f) => {
                    ui.painter().circle_stroke(f.1, 46.0, Stroke::new(2.0, c(110)));
                    ui.painter().circle_filled(f.1 + (f.2 - f.1).normalized() * (f.2 - f.1).length().min(46.0), 20.0, c(110));
                }
                None => drop(ui.painter().circle_stroke(area.left_bottom() + vec2(70.0, -62.0), 46.0, Stroke::new(2.0, c(60)))),
            }
        }
        if w.t <= 0 {
            self.intro(ui, area, cx);
        } else if board {
            self.ranking(ui, area, cx);
        } else if let Some(e) = w.end.filter(|e| w.t <= e + 62) {
            // First the winner, then the list.
            let a = (w.t - e) as f32 * DT;
            let first: Vec<usize> = (0..w.n()).filter(|i| w.place(*i) == 1).collect();
            let t = match first[..] {
                [i] if Some(i) == cx.seat => "YOU WIN!".into(),
                [i] => format!("{} wins!", name(cx.names, i)),
                _ if cx.seat.is_some_and(|i| first.contains(&i)) => "YOU WIN, together!".into(),
                _ => "A draw!".to_string(),
            };
            let k = 1.0 + 1.5 * (1.0 - a * 4.0).max(0.0).powi(2);
            put(ui, area.center_top() + vec2(0.0, area.height() * 0.17), Align2::CENTER_CENTER, &t, big * k * if t.len() > 14 { 1.0 } else { 1.4 }, GOLD);
        } else if w.end.is_some() {
            let mut order: Vec<usize> = (0..w.n()).collect();
            order.sort_by_key(|i| w.place(*i));
            let lines = order.iter().map(|i| {
                let what = match w.mini.goal {
                    Goal::Most => w.h[*i].score.to_string(),
                    Goal::First => w.h[*i].fin.map_or("–".into(), |t| format!("{:.1} s", t as f32 * DT)),
                    Goal::Last => w.h[*i].out.map_or("★".into(), |t| format!("{:.1} s", t as f32 * DT)),
                };
                (w.place(*i), *i, what)
            });
            list(ui, area, cx, "", lines.collect());
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        let w = &self.w;
        let win = |first: Vec<usize>| match first[..] {
            [i] if Some(i) == seat => "You win!".to_string(),
            [i] => format!("{} wins!", name(names, i)),
            _ => format!("A draw: {}", first.iter().map(|i| name(names, *i)).collect::<Vec<_>>().join(", ")),
        };
        if let Some(c) = &self.cup {
            let best = c.total.iter().max().copied().unwrap_or(0);
            if c.done {
                return win((0..w.n()).filter(|i| c.total[*i] == best).collect());
            }
            return format!("Game {} of {}: {}", c.at + 1, c.games.len(), w.mini.name);
        }
        match w.end {
            Some(_) => win((0..w.n()).filter(|i| w.place(*i) == 1).collect()),
            None => match w.mini.goal { Goal::Last => "The last one wins", Goal::Most => "The most points win", Goal::First => "The first one wins" }.into(),
        }
    }
    fn over(&self) -> bool {
        self.cup.as_ref().map_or(self.w.over_for_good(), |c| c.done)
    }
    fn points(&self) -> Option<Vec<i32>> {
        match &self.cup {
            Some(c) => Some(c.total.clone()),
            None => (self.w.mini.goal == Goal::Most).then(|| self.w.h.iter().map(|h| h.score).collect()),
        }
    }
    fn sum(&self) -> u64 {
        self.w.sum()
    }
}
impl Arena {
    fn intro(&self, ui: &Ui, area: Rect, cx: &Cx) {
        let w = &self.w;
        let wide = area.width().min(560.0) - 24.0;
        let p = ui.painter();
        let big = if cx.tv { 40.0 } else if wide < 400.0 { 26.0 } else { 34.0 };
        let text = |t: &str, f: FontId, c: Color32| p.layout(t.into(), f, c, wide - 32.0);
        let a = text(w.mini.name, bold(big), cx.p.text);
        let how = if w.fists() { format!("{} Button: punch!", w.mini.how) } else { w.mini.how.into() };
        let b = text(&how, FontId::proportional(big * 0.5), cx.p.text);
        let c = text(Self::hint(w, self.hands.touch || (!cx.tv && hexa_ui::narrow(ui.ctx())), cx.tv), FontId::proportional(big * 0.42), cx.p.dim);
        let high = a.size().y + b.size().y + c.size().y + 52.0;
        let r = Rect::from_center_size(pos2(area.center().x, area.top() + area.height() * 0.3), vec2(wide, high));
        p.rect_filled(r, 14.0, cx.p.panel.gamma_multiply(0.94));
        hexa_ui::gradient(p, Rect::from_min_size(r.min + vec2(16.0, 0.0), vec2(wide - 32.0, 4.0)), &hexa_ui::PLAY);
        let mut y = r.top() + 16.0;
        for g in [a, b, c] {
            let s = g.size();
            p.galley(pos2(r.center().x - s.x / 2.0, y), g, cx.p.text);
            y += s.y + 10.0;
        }
        let left = (-w.t + HZ - 1) / HZ;
        if left > 0 {
            put(ui, pos2(area.center().x, area.top() + area.height() * 0.68), Align2::CENTER_CENTER, &left.to_string(), big * 2.0, GOLD);
        }
    }
    fn ranking(&self, ui: &Ui, area: Rect, cx: &Cx) {
        let Some(c) = &self.cup else { return };
        let mut order: Vec<usize> = (0..self.w.n()).collect();
        order.sort_by_key(|i| -c.total[*i]);
        let lines = order.iter().map(|i| (1 + c.total.iter().filter(|t| **t > c.total[*i]).count(), *i, format!("+{}    {}", c.won.get(*i).unwrap_or(&0), c.total[*i]))).collect();
        let next = c.games.get(c.at + 1).filter(|_| !c.done).map_or("The final ranking".into(), |m| format!("Next: {}", m.name));
        list(ui, area, cx, &next, lines);
    }
}
/// Places, names and what they got.
pub fn list(ui: &Ui, area: Rect, cx: &Cx, title: &str, lines: Vec<(usize, usize, String)>) {
    let mut lines = lines;
    let least = if cx.tv { 30.0 } else { 20.0 };
    let row = if cx.tv { 44.0 } else { 34.0f32.min(area.height() / 9.0) };
    let row = row.min((area.height() - 40.0) / (lines.len() + 1) as f32).max(least);
    let more = if title.is_empty() { 0.0 } else { row };
    // The first ones, and always the own place.
    let fit = (((area.height() - 40.0 - more) / row) as usize).max(3);
    if lines.len() > fit {
        let me = lines.iter().position(|l| Some(l.1) == cx.seat).filter(|n| *n >= fit);
        if let Some(n) = me {
            lines.swap(fit - 1, n);
        }
        lines.truncate(fit);
    }
    let r = Rect::from_center_size(area.center(), vec2((area.width() - 24.0).min(420.0), row * lines.len() as f32 + 24.0 + more));
    let p = ui.painter();
    p.rect_filled(r, 14.0, cx.p.panel.gamma_multiply(0.94));
    hexa_ui::gradient(p, Rect::from_min_size(r.min + vec2(16.0, 0.0), vec2(r.width() - 32.0, 4.0)), &hexa_ui::PLAY);
    if more > 0.0 {
        p.text(pos2(r.center().x, r.top() + 12.0 + row / 2.0), Align2::CENTER_CENTER, title, bold(row * 0.5), cx.p.dim);
    }
    for (n, (place, i, what)) in lines.into_iter().enumerate() {
        let y = r.top() + 12.0 + more + (n as f32 + 0.5) * row;
        let f = |s: f32| if Some(i) == cx.seat { bold(row * s) } else { FontId::proportional(row * s) };
        p.text(pos2(r.left() + 30.0, y), Align2::CENTER_CENTER, format!("{place}."), bold(row * 0.5), if place == 1 { GOLD } else { cx.p.dim });
        p.circle_filled(pos2(r.left() + 62.0, y), row * 0.2, SEATS[i]);
        p.text(pos2(r.left() + 82.0, y), Align2::LEFT_CENTER, name(cx.names, i), f(0.48), cx.p.text);
        p.text(pos2(r.right() - 22.0, y), Align2::RIGHT_CENTER, what, f(0.48), cx.p.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(m: &'static Mini, people: usize, robots: usize, seed: u64) -> W {
        let mut w = W::new(m, people, robots, Level::Normal, seed);
        while !w.over_for_good() {
            w.step();
            assert!(w.t < m.secs * HZ + 200, "{} does not end", m.id);
            assert!(w.h.iter().all(|h| h.p.x.is_finite() && h.p.y.is_finite() && h.p.z.is_finite()), "{} is lost in space", m.id);
        }
        w
    }
    #[test]
    fn a_hundred_games_with_names_of_their_own() {
        assert_eq!(all().count(), 78);
        assert_eq!(crate::games::all().len(), 101);
        for f in [|g: &crate::games::Info| g.id, |g: &crate::games::Info| g.name] {
            let mut v: Vec<_> = crate::games::all().iter().map(f).collect();
            v.sort();
            v.dedup();
            assert_eq!(v.len(), 101);
        }
    }
    /// Robots play every game to its end; there is somebody who wins, and not always the same one.
    fn can_be_won(n: usize, games: &'static [Mini]) {
        let mut bad = vec![];
        for m in games {
            let t = std::time::Instant::now();
            let runs: Vec<W> = (0..8).map(|s| play(m, 0, n, s * 77 + 5)).collect();
            let ms = t.elapsed().as_secs_f32() * 1000.0 / runs.iter().map(|w| w.t + READY).sum::<i32>() as f32;
            let long = runs.iter().map(|w| w.end.unwrap() / HZ).sum::<i32>() / 8;
            let firsts: Vec<Vec<usize>> = runs.iter().map(|w| (0..n).filter(|i| w.place(*i) == 1).collect()).collect();
            let alone = firsts.iter().filter(|f| f.len() == 1).count();
            let mut who: Vec<usize> = firsts.concat();
            who.sort();
            who.dedup();
            let detail: Vec<String> = runs.iter().take(2).map(|w| w.h.iter().map(|h| match m.goal { Goal::Last => h.out.map_or("-".into(), |t| (t / HZ).to_string()), Goal::First => h.fin.map_or(format!("({:.0})", h.far), |t| (t / HZ).to_string()), Goal::Most => h.score.to_string() }).collect::<Vec<_>>().join(" ")).collect();
            let team = matches!(m.id, "football" | "tug");
            // Among many, a few may be first in the same moment.
            let shared = firsts.iter().map(|f| f.len()).sum::<usize>() <= 8 * n.div_ceil(8);
            let ok = long >= if n > 6 { 5 } else { 8 } && (alone >= 3 || team || n > 6 && alone > 0 && shared) && who.len() > 1 && !(m.goal != Goal::Most && long >= m.secs - 1);
            println!("{} {n:2} {:10} {long:3}/{:3} s, {ms:.2} ms, alone {alone}/8, winners {who:?}: {}", if ok { "  " } else { "!!" }, m.id, m.secs, detail.join(" | "));
            if !ok {
                bad.push(m.id);
            }
        }
        assert!(bad.is_empty(), "{n}: {bad:?}");
    }
    #[test]
    fn every_game_can_be_won() {
        [&last::ALL[..], &most::ALL, &race::ALL, &skill::ALL].into_iter().for_each(|g| can_be_won(4, g));
    }
    /// Two easy ones against two hard ones: who is ahead? A half would be luck, as with the plates.
    #[test]
    fn hard_ones_are_better() {
        let (mut bad, mut sum, mut n) = (vec![], 0.0, 0.0);
        for m in all().filter(|m| !matches!(m.id, "football" | "tug" | "plates")) {
            let mut won = 0.0;
            for seed in 0..24 {
                let mut w = W::new(m, 0, 4, Level::Normal, seed * 31 + 3);
                for i in 0..4 {
                    // Not always the same places.
                    let hard = (i + seed as usize) % 2 == 0;
                    w.h[i].skill = if hard { 0.88 + i as f32 * 0.03 } else { 0.02 + i as f32 * 0.05 };
                }
                while !w.over_for_good() {
                    w.step();
                }
                for i in 0..4 {
                    for j in (0..4).filter(|j| (i + seed as usize) % 2 == 0 && (j + seed as usize) % 2 == 1) {
                        won += match w.place(i).cmp(&w.place(j)) { std::cmp::Ordering::Less => 1.0, std::cmp::Ordering::Equal => 0.5, _ => 0.0 } / 96.0;
                    }
                }
            }
            println!("level {:10} {:.0}%", m.id, won * 100.0);
            (sum, n) = (sum + won, n + 1.0);
            if won < 0.55 { bad.push(m.id) }
        }
        println!("level all {:.0}%", sum / n * 100.0);
        assert!(sum / n > 0.75 && bad.is_empty(), "{bad:?}");
    }
    /// Two extreme ones against two insane ones.
    #[test]
    fn insane_ones_are_the_best() {
        let (mut bad, mut sum, mut n) = (vec![], 0.0, 0.0);
        for m in all().filter(|m| !matches!(m.id, "football" | "tug" | "plates")) {
            let mut won = 0.0;
            for seed in 0..72 {
                let mut w = W::new(m, 0, 4, Level::Extreme, seed * 31 + 3);
                for i in (0..4).filter(|i| (i + seed as usize) % 2 == 0) {
                    (w.h[i].skill, w.h[i].insane) = (1.09 + i as f32 * 0.01, !matches!(m.id, "road" | "cannons" | "bombers"));
                }
                while !w.over_for_good() {
                    w.step();
                }
                for i in 0..4 {
                    for j in (0..4).filter(|j| (i + seed as usize) % 2 == 0 && (j + seed as usize) % 2 == 1) {
                        won += match w.place(i).cmp(&w.place(j)) { std::cmp::Ordering::Less => 1.0, std::cmp::Ordering::Equal => 0.5, _ => 0.0 } / 288.0;
                    }
                }
            }
            println!("insane {:10} {:.0}%", m.id, won * 100.0);
            (sum, n) = (sum + won, n + 1.0);
            if won < 0.4 { bad.push(m.id) }
        }
        println!("insane all {:.0}%", sum / n * 100.0);
        assert!(sum / n > 0.58 && bad.is_empty(), "{bad:?}");
    }
    /// Also with only easy or only hard ones, every game comes to its end.
    #[test]
    fn all_levels_play() {
        for m in all() {
            for level in Level::ALL {
                let mut w = W::new(m, 0, 5, level, 8);
                while !w.over_for_good() {
                    w.step();
                    assert!(w.t < m.secs * HZ + 200, "{} does not end", m.id);
                }
            }
        }
    }
    #[test]
    fn a_dozen_can_stay_in_or_collect() {
        can_be_won(12, &last::ALL);
        can_be_won(12, &most::ALL);
    }
    #[test]
    fn a_dozen_can_race_and_aim() {
        can_be_won(12, &race::ALL);
        can_be_won(12, &skill::ALL);
    }
    #[test]
    fn thirty_two_can_stay_in() {
        can_be_won(32, &last::ALL);
    }
    #[test]
    fn thirty_two_can_collect() {
        can_be_won(32, &most::ALL);
    }
    #[test]
    fn thirty_two_can_race() {
        can_be_won(32, &race::ALL);
    }
    #[test]
    fn thirty_two_can_aim() {
        can_be_won(32, &skill::ALL);
    }
    #[test]
    fn the_same_steps_make_the_same_world() {
        for m in all() {
            for (people, robots) in [(0, 4), (2, 2), (6, 0), (3, 29), (32, 0)] {
                let run = || {
                    let mut w = W::new(m, people, robots, Level::Mixed, 99);
                    let mut r = crate::rng::Rng::new(3);
                    for _ in 0..READY + 500 {
                        for i in 0..people {
                            if r.below(6) == 0 {
                                w.set(i, stick(r.below(17) as i64), r.below(2) == 0);
                            }
                        }
                        w.step();
                        // Drawing must not change anything, and must not fail.
                        if w.t % 40 == 0 {
                            draw(&w);
                        }
                    }
                    w.sum()
                };
                assert_eq!(run(), run(), "{}", m.id);
            }
        }
    }
    #[test]
    fn a_party_counts_the_points() {
        let mut a = make("party5", 2, None, Level::Normal, 4).unwrap();
        let mut n = 0;
        while !a.over() {
            a.apply(None, &json!({"t": 8}), 0.0);
            n += 1;
            assert!(n < 5 * 120 * HZ);
        }
        let p = a.points().unwrap();
        assert!(p.iter().sum::<i32>() >= 5 * 20, "{p:?}");
        assert!(a.line(&["Ann".into(), "Bob".into()], Some(0)).contains("win") || a.line(&["Ann".into(), "Bob".into()], Some(0)).contains("draw"));
    }
}
