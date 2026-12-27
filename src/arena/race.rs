//! Races. Most of them lead away from the viewer, along -z.

use super::math::*;
use super::render::Shape;
use super::world::{Body, DT, Floor, Goal::{First, Last}, Mini, W, ball, body, cube};
use crate::theme::*;

/// A straight track with a line at its end. The picture follows.
fn track(w: &mut W, wide: f32, long: f32, theme: usize) {
    (w.floor, w.theme, w.push) = (Floor::None, theme, false);
    let half = long / 2.0;
    w.add(cube(5, v(0.0, -0.3, -half + 2.0), v(wide * 2.0, 0.6, long + 8.0), WORLDS[theme][2]));
    for k in 0..(long / 4.0) as i32 {
        w.add(cube(5, v(0.0, 0.01, -4.0 * k as f32), v(wide * 2.0, 0.03, 0.14), WORLDS[theme][3]));
    }
    for k in 0..(wide * 2.0) as i32 {
        w.add(cube(5, v(k as f32 - wide + 0.5, 0.03, -long), v(0.98, 0.06, 0.9), if k % 2 == 0 { WHITE } else { COAL }));
    }
    [-1.0, 1.0].into_iter().for_each(|s| w.add(cube(5, v(s * wide, 1.6, -long), v(0.3, 3.2, 0.3), RED)));
    w.add(cube(5, v(0.0, 3.2, -long), v(wide * 2.0 + 0.3, 0.6, 0.3), RED));
    // Of a very wide track only the part around the own hero can be seen.
    w.view(v(0.0, 0.6, -4.0), v(wide.min(7.0) + 0.8, 1.2, 6.5), 0.62);
    w.follow = v((wide > 7.0) as i32 as f32, 0.0, 1.0);
    w.s[7] = long;
}
/// Who has come far enough?
fn line(w: &mut W) {
    for i in w.live() {
        w.h[i].far = -w.h[i].p.z;
        if w.h[i].far >= w.s[7] {
            w.done(i);
        }
    }
}
const RX: f32 = 10.0;
const RZ: f32 = 6.0;
/// Points around the race course.
fn bend(k: i32) -> V3 {
    let a = k as f32 / 16.0 * TAU;
    v(sin(a) * RX, 0.0, cos(a) * RZ + sin(a * 2.0) * 1.3)
}

pub const ALL: [Mini; 17] = [
    Mini {
        id: "sprint", name: "Button sprint", about: "As fast as your finger", how: "Press the button as fast as you can.", goal: First, secs: 40,
        start: |w| {
            w.row(0.0, 1.5);
            track(w, w.n() as f32 * 0.8, 60.0, 0);
        },
        tick: |w| {
            for i in w.live() {
                let push = w.hit(i);
                let h = &mut w.h[i];
                h.v.z = h.v.z * 0.955 - if push { 0.95 } else { 0.0 };
                h.p.z += h.v.z * DT;
                h.face = v(0.0, 0.0, -1.0);
            }
            line(w);
        },
        bot: |w, i| (O, w.mash(i, 6.3)),
    },
    Mini {
        id: "hurdles", name: "Hurdles", about: "Do not touch them", how: "You run by yourself. Button: jump. The later you jump, the faster you get.", goal: First, secs: 45,
        start: |w| {
            w.row(0.0, 1.6);
            track(w, w.n() as f32 * 0.85, 85.0, 4);
            let wide = w.n() as f32 * 1.6;
            let mut z = -9.0;
            while z > -80.0 {
                let high = 0.55 + w.rnd() * 0.25;
                w.add(cube(1, v(0.0, high, z), v(wide, 0.16, 0.16), RED).a(high));
                z -= 4.8 + w.rnd() * 3.2;
            }
            (w.jump, w.gravity) = (6.4, 19.0);
        },
        tick: |w| {
            for i in w.live() {
                let jump = w.hit(i) && w.h[i].on;
                let slow = w.h[i].stun > 0;
                let z = w.h[i].p.z;
                let next = w.of(1).map(|t| z - t.p.z).filter(|d| *d > 0.0).fold(99.0, f32::min);
                let h = &mut w.h[i];
                h.v.z += (if slow { -2.6 } else { -7.4 } - h.v.z) * 0.12;
                if jump {
                    h.v.y = w.jump;
                    h.v.z -= (1.9 - next).clamp(0.0, 1.2) * 1.1;
                }
                h.v.y -= w.gravity * DT;
                let was = h.p;
                h.p += h.v * DT;
                h.on = h.p.y <= 0.0;
                if h.on { (h.p.y, h.v.y) = (0.0, 0.0) }
                h.face = v(0.0, 0.0, -1.0);
                let p = h.p;
                if let Some(t) = w.get(1, |t| t.p.z <= was.z && t.p.z > p.z && p.y < t.a) {
                    w.stun(i, 26);
                    w.burst(v(p.x, t.a, t.p.z), RED);
                }
            }
            line(w);
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let next = w.of(1).map(|t| p.z - t.p.z).filter(|d| *d > 0.0).fold(99.0, f32::min);
            (O, next < 1.7 && next > 0.7 && w.chance(0.3 + 0.35 * w.h[i].skill))
        },
    },
    Mini {
        id: "obstacles", name: "Obstacle run", about: "Left, right, and through", how: "You run by yourself. Steer around things; green strips make you faster.", goal: First, secs: 45,
        start: |w| {
            w.crowd(0.0, 1.2, 3.9, 0.95);
            track(w, 4.5, 95.0, 5);
            let mut z = -8.0;
            while z > -88.0 {
                for _ in 0..2 + w.pick(2) {
                    let (x, c) = (w.both(3.9), [BLUE, VIOLET, ORANGE][w.pick(3)]);
                    w.add(cube(1, v(x, 0.6, z), v(1.3, 1.2, 1.0), c));
                }
                let x = w.both(3.6);
                w.add(cube(2, v(x, 0.05, z - 2.2), v(1.3, 0.08, 1.8), GREEN));
                z -= 4.6;
            }
            w.push = true;
        },
        tick: |w| {
            for i in w.live() {
                let h = &mut w.h[i];
                h.b -= 1.0;
                let s = if h.b > 0.0 { -10.5 } else if h.stun > 0 { -2.0 } else { -6.6 };
                h.v.z += (s - h.v.z) * 0.12;
                h.v.x += (h.i.d.x * 5.5 - h.v.x) * 0.25;
                h.p += h.v * DT;
                h.p.x = h.p.x.clamp(-4.2, 4.2);
                h.face = v(h.v.x * 0.1, 0.0, -1.0).unit();
                let p = h.p;
                if w.of(2).any(|t| (t.p.x - p.x).abs() < 0.9 && (t.p.z - p.z).abs() < 0.9) {
                    w.h[i].b = 18.0;
                }
                if let Some(t) = w.get(1, |t| (t.p.x - p.x).abs() < 0.98 && (t.p.z - p.z).abs() < 0.85) {
                    // Off to the nearer side.
                    let s = if p.x > t.p.x { 1.0 } else { -1.0 };
                    if p.z > t.p.z + 0.5 && w.h[i].stun <= 0 {
                        w.stun(i, 16);
                        w.burst(p + v(0.0, 0.6, -0.5), WHITE);
                        w.h[i].v.z = 1.5;
                    }
                    w.h[i].p.x += s * 0.14;
                    w.h[i].p.z = w.h[i].p.z.max(t.p.z + 0.85);
                    if (w.h[i].p.x - t.p.x).abs() > 0.9 { w.h[i].p.z = p.z }
                }
            }
            w.shove();
            line(w);
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let sight = 1.5 + 4.0 * w.h[i].skill;
            let clear = |x: f32| !w.of(1).any(|t| (t.p.x - x).abs() < 1.15 && p.z - t.p.z > -0.8 && p.z - t.p.z < sight);
            let boost = w.of(2).filter(|t| p.z - t.p.z > 0.0 && p.z - t.p.z < sight).map(|t| t.p.x).next().unwrap_or(p.x);
            let x = (0..19).map(|k| k as f32 * 0.45 - 4.05).filter(|x| clear(*x)).min_by(|a, b| ((a - p.x).abs() + (a - boost).abs() * 0.4).total_cmp(&((b - p.x).abs() + (b - boost).abs() * 0.4))).unwrap_or(p.x);
            (if (x - p.x).abs() < 0.2 { O } else { v((x - p.x).signum(), 0.0, 0.0) }, false)
        },
    },
    Mini {
        id: "tower", name: "Tower climb", about: "Up from ledge to ledge", how: "Left and right, button: jump. First at the flag wins.", goal: First, secs: 70,
        start: |w| {
            (w.floor, w.push, w.theme, w.jump, w.back, w.speed) = (Floor::None, false, 6, 10.2, false, 5.2);
            w.squeeze(0.0, 1.0, 4.2);
            w.add(cube(1, v(0.0, -0.25, 0.0), v(9.0, 0.5, 1.8), STONE).solid());
            let mut x = 0.0f32;
            for k in 1..15 {
                let step = 1.9 + w.rnd() * 1.6;
                x += if x > 1.5 || (x > -1.5 && w.chance(0.5)) { -step } else { step };
                let moving = k > 3 && w.chance(0.35);
                let t = cube(1, v(x, k as f32 * 1.9 - 0.2, 0.0), v(if k == 14 { 4.0 } else { 2.2 }, 0.4, 1.6), if moving { ORANGE } else { WOOD }).solid().a(x);
                w.add(if moving && k < 14 { t.v(v(1.2, 0.0, 0.0)) } else { t });
            }
            w.add(cube(5, v(x, 27.6, 0.0), v(0.1, 2.2, 0.1), WHITE));
            w.add(cube(5, v(x + 0.6, 28.3, 0.0), v(1.1, 0.7, 0.08), RED));
            w.s[7] = 14.0 * 1.9 - 0.2;
            w.view(v(0.0, 2.6, 0.0), v(5.2, 4.2, 0.8), 0.18);
            w.follow = v(0.0, 1.0, 0.0);
        },
        tick: |w| {
            for t in w.things.iter_mut().filter(|t| t.k == 1 && t.v.x != 0.0) {
                if (t.p.x - t.a).abs() > 1.2 { t.v.x = 1.2 * if t.p.x > t.a { -1.0 } else { 1.0 } }
            }
            w.h.iter_mut().for_each(|h| h.i.d.z = 0.0);
            w.walk();
            for i in w.live() {
                let h = &mut w.h[i];
                (h.p.z, h.p.x) = (0.0, h.p.x.clamp(-4.6, 4.6));
                h.far = h.p.y;
                if h.on && h.p.y >= w.s[7] - 0.1 { w.done(i) }
            }
        },
        bot: |w, i| {
            let (p, on) = (w.h[i].p, w.h[i].on);
            // In the air it keeps to the ledge that it chose.
            let near = w.of(1).filter(|t| t.p.y + 0.2 > p.y + 0.5).min_by(|a, b| a.p.y.total_cmp(&b.p.y)).map(|t| t.id);
            let want = if on { near } else { Some(w.h[i].k as u32) };
            w.h[i].k = want.unwrap_or(0) as i32;
            let Some(t) = w.get(1, |t| Some(t.id) == want) else { return (O, false) };
            let dx = t.p.x + t.v.x * 0.3 - p.x;
            // It walks off to the side that leads there, then jumps.
            let ready = dx.abs() < 3.1;
            let d = if dx.abs() < 0.25 { O } else { v(dx.signum(), 0.0, 0.0) };
            let go = on && ready && w.chance(0.03 + 0.12 * w.h[i].skill);
            (if on && !go { d * 0.25 } else { d }, go)
        },
    },
    Mini {
        id: "ski", name: "Downhill slalom", about: "Between the flags", how: "Left and right. Go through every gate; a missed one slows you down.", goal: First, secs: 50,
        start: |w| {
            w.crowd(0.0, 1.1, 5.2, 0.9);
            track(w, 6.0, 130.0, 1);
            let mut x = 0.0;
            for k in 1..16 {
                x = (x + w.both(4.2) as f32).clamp(-4.3, 4.3);
                let c = if k % 2 == 0 { RED } else { BLUE };
                for s in [-1.0, 1.0] {
                    w.add(cube(5, v(x + s * 1.35, 0.8, -8.0 * k as f32), v(0.12, 1.6, 0.12), c));
                    w.add(cube(5, v(x + s * 1.35, 1.4, -8.0 * k as f32), v(0.7, 0.45, 0.06), c));
                }
                w.add(cube(1, v(x, -5.0, -8.0 * k as f32), O, c).n(k));
            }
            w.view(v(0.0, 0.6, -5.5), v(6.4, 1.2, 8.0), 0.62);
        },
        tick: |w| {
            for i in w.live() {
                let h = &mut w.h[i];
                let steer = h.i.d.x;
                let top = if h.stun > 0 { -4.5 } else { -11.0 + steer.abs() * 1.4 };
                h.v.z += (top - h.v.z) * 0.035;
                h.v.x += (steer * 7.0 - h.v.x) * 0.09;
                let was = h.p.z;
                h.p += h.v * DT;
                h.p.x = h.p.x.clamp(-5.7, 5.7);
                h.face = v(h.v.x, 0.0, h.v.z).unit();
                let p = h.p;
                if let Some(g) = w.get(1, |g| g.p.z <= was && g.p.z > p.z) {
                    if (g.p.x - p.x).abs() > 1.4 {
                        w.stun(i, 34);
                        w.burst(p + v(0.0, 0.5, 0.0), WHITE);
                    } else {
                        w.h[i].k += 1;
                    }
                }
            }
            line(w);
        },
        bot: |w, i| {
            let (p, h) = (w.h[i].p, &w.h[i]);
            let Some(g) = w.of(1).filter(|g| g.p.z < p.z).max_by(|a, b| a.p.z.total_cmp(&b.p.z)) else { return (O, false) };
            let due = (p.z - g.p.z) / 10.0;
            let e = g.p.x - (p.x + h.v.x * (0.25 + due * 0.3)) + (1.0 - h.skill) * sin(w.t as f32 * 0.05 + i as f32) * 1.6;
            (if e.abs() < 0.3 { O } else { v(e.signum(), 0.0, 0.0) }, false)
        },
    },
    Mini {
        id: "karts", name: "Kart race", about: "Three laps around", how: "Steer with the stick. Button: turbo, three times. Grass is slow.", goal: First, secs: 90,
        start: |w| {
            (w.floor, w.theme, w.look, w.r, w.speed, w.grip, w.bounce) = (Floor::Rect(13.5, 9.5), 0, Body::Car, 0.55, 8.2, 0.06, 0.5);
            w.fence = Some((13.0, 9.0));
            // The road, in short pieces.
            for k in 0..64 {
                let (a, b) = (k as f32 / 4.0, (k + 1) as f32 / 4.0);
                let at = |x: f32| { let a = x / 16.0 * TAU; v(sin(a) * RX, 0.0, cos(a) * RZ + sin(a * 2.0) * 1.3) };
                let (p, q) = (at(a), at(b));
                let y = 0.012 + 0.004 * (k % 3) as f32;
                w.add(body(5, Shape::Tube, ((p + q) * 0.5).at(y), v(3.8, 0.03, 3.8), ROAD));
            }
            w.add(cube(5, v(0.4, 0.05, RZ), v(0.6, 0.04, 3.6), WHITE));
            for i in 0..w.n() {
                w.h[i].p = v(-0.8 - (i / 2) as f32 * 1.3, 0.0, RZ + if i % 2 == 0 { -0.8 } else { 0.8 });
                (w.h[i].face, w.h[i].k, w.h[i].a) = (v(1.0, 0.0, 0.0), 1, 3.0);
                if w.n() > 6 {
                    // Three next to each other, back along the road.
                    let at = |x: f32| { let a = x / 16.0 * TAU; v(sin(a) * RX, 0.0, cos(a) * RZ + sin(a * 2.0) * 1.3) };
                    let x = -0.25 - (i / 3) as f32 * 0.36;
                    let f = (at(x + 0.1) - at(x)).unit();
                    w.h[i].p = at(x) + f.side() * ((i % 3) as f32 * 1.25 - 1.25);
                    w.h[i].face = f;
                }
            }
            w.view(v(0.0, 0.0, 0.3), v(13.0, 0.8, 9.0), 1.0);
        },
        tick: |w| {
            for i in w.live() {
                let p = w.h[i].p;
                let off = !w.of(5).any(|t| t.s == Shape::Tube && (t.p - p).flat().len() < 1.95);
                let h = &mut w.h[i];
                h.b -= 1.0;
                if h.tap && h.a > 0.0 && h.b < 0.0 {
                    (h.a, h.b) = (h.a - 1.0, 35.0);
                }
                h.i.d = h.i.d * if off { 0.42 } else if h.b > 0.0 { 1.5 } else { 1.0 };
                h.tag = format!("{}/3 {}", (1 + (h.k - 1) / 16).min(3), "▲".repeat(h.a as usize));
                let to = bend(h.k);
                h.far = h.k as f32 * 4.0 - (to - p).flat().len();
                // Past the next point, which lies across the road.
                if (p - to).flat().len() < 2.7 {
                    h.k += 1;
                    if h.k > 48 { w.done(i) }
                }
            }
            w.walk();
        },
        bot: |w, i| {
            let h = &w.h[i];
            let k = h.skill;
            let ahead = bend(h.k + (k > 0.6) as i32) + dir(i as f32 * 1.3) * (1.1 * (1.0 - k) + 0.2);
            let d = w.to(i, ahead - h.v * 0.16);
            let straight = h.v.unit().dot(d) > 0.96;
            (d * (0.8 + 0.18 * k), straight && w.chance(0.01))
        },
    },
    Mini {
        id: "rowing", name: "Rowing", about: "Left, right, left, right", how: "Push the stick left and right in turns. Twice the same side costs time.", goal: First, secs: 50,
        start: |w| {
            w.row(0.0, 2.0);
            track(w, w.n() as f32 * 1.05, 60.0, 4);
            w.look = Body::Boat;
            w.things.iter_mut().filter(|t| t.d.y < 0.7 && t.d.z > 8.0).for_each(|t| t.c = WATER);
        },
        tick: |w| {
            for i in w.live() {
                let h = &mut w.h[i];
                if let Some(f) = h.flick.filter(|f| *f < 2) {
                    if h.k == f as i32 + 1 {
                        h.v.z *= 0.75;
                    } else {
                        h.v.z -= 1.5;
                    }
                    h.k = f as i32 + 1;
                    h.a = 1.0;
                }
                h.a *= 0.85;
                h.v.z *= 0.962;
                h.p.z += h.v.z * DT;
                h.face = v(0.0, 0.0, -1.0);
            }
            line(w);
        },
        bot: |w, i| {
            if w.h[i].wait <= 0 {
                w.h[i].wait = 6 + ((1.0 - w.h[i].skill) * 6.0) as i32 + w.pick(3) as i32;
                w.h[i].b = if w.h[i].b > 0.0 && !w.chance(0.04) { -1.0 } else { 1.0 };
            }
            (v(w.h[i].b, 0.0, 0.0), false)
        },
    },
    Mini {
        id: "lights", name: "Red light, green light", about: "Nobody moves!", how: "Walk while it is green. If you move on red, you start again.", goal: First, secs: 75,
        start: |w| {
            w.crowd(0.0, 1.5, 4.5, 0.9);
            track(w, w.n().min(6) as f32 * 0.8, 42.0, 7);
            w.floor = Floor::Rect(6.0, 60.0);
            w.fence = Some((5.0, 59.0));
            w.speed = 4.0;
            w.s[0] = 60.0;
            w.add(ball(1, v(0.0, 4.6, -42.0), 0.9, GREEN));
            // The light is also above the group.
            w.add(ball(1, v(0.0, 3.4, -7.0), 0.55, GREEN).n(1));
        },
        tick: |w| {
            w.s[0] -= 1.0;
            if w.s[0] <= 0.0 {
                w.s[1] = (w.s[1] + 1.0) % 3.0;
                w.s[0] = match w.s[1] as i32 { 0 => 28.0 + w.rnd() * 65.0, 1 => 9.0 + w.rnd() * 9.0, _ => 40.0 + w.rnd() * 25.0 };
                w.text = ["GO", "…", "STOP"][w.s[1] as usize].into();
            }
            let c = [GREEN, GOLD, RED][w.s[1] as usize];
            let lead = w.live().iter().map(|i| w.h[*i].p.z).fold(0.0, f32::min);
            w.things.iter_mut().filter(|t| t.k == 1).for_each(|t| {
                t.c = c;
                if t.n == 1 { t.p.z = lead - 6.0 }
            });
            w.walk();
            if w.s[1] == 2.0 && w.s[0] > 1.0 {
                for i in w.live() {
                    w.h[i].b = if w.h[i].i.d == O { 0.0 } else { w.h[i].b + 1.0 };
                    if w.h[i].b > 7.0 && w.h[i].p.z < -0.5 {
                        w.burst(w.h[i].p, RED);
                        w.again(i);
                        w.h[i].b = 0.0;
                    }
                }
            } else {
                w.h.iter_mut().for_each(|h| h.b = 0.0);
            }
            line(w);
        },
        bot: |w, i| {
            let k = w.h[i].skill;
            let go = v(0.0, 0.0, -1.0);
            (match w.s[1] as i32 { 0 => go, 1 => if k < 0.55 { go } else { O }, _ => if w.h[i].b < 9.0 * (1.0 - k) + w.pick(3) as f32 && w.h[i].b > 0.0 { go } else { O } }, false)
        },
    },
    Mini {
        id: "flap", name: "Flap", about: "Through the gaps", how: "Button: one flap upwards. Do not touch the pillars.", goal: Last, secs: 75,
        start: |w| {
            (w.floor, w.push, w.theme) = (Floor::None, false, 0);
            for i in 0..w.n() {
                let (k, row) = ((i % 6) as f32, (i / 6) as f32);
                w.h[i].p = v(-4.0 + k * 0.55 - row * 0.09, 4.0 + row * 0.12, 1.0 - k * 0.35 - row * 0.05);
                w.h[i].face = v(1.0, 0.0, 0.3);
            }
            w.view(v(0.0, 4.0, 0.0), v(7.4, 4.2, 1.4), 0.12);
            w.add(cube(5, v(0.0, -0.6, 0.0), v(40.0, 1.0, 5.0), WORLDS[0][2]));
        },
        tick: |w| {
            w.s[0] -= 1.0;
            let s = 3.6 + w.secs() * 0.045;
            if w.s[0] <= 0.0 {
                w.s[0] = 100.0 / s * 1.25;
                let (gap, y) = ((2.9 - w.secs() * 0.018).max(1.9), 2.2 + w.rnd() * 3.6);
                w.add(cube(1, v(10.0, (y - gap / 2.0) / 2.0, 0.0), v(1.2, y - gap / 2.0, 3.2), GREEN).v(v(-s, 0.0, 0.0)).a(y).n(1));
                let top = y + gap / 2.0;
                w.add(cube(1, v(10.0, (top + 9.0) / 2.0, 0.0), v(1.2, 9.0 - top, 3.2), GREEN).v(v(-s, 0.0, 0.0)).a(y));
            }
            w.things.iter_mut().for_each(|t| t.gone = t.p.x < -11.0);
            for i in w.live() {
                let flap = w.hit(i);
                let h = &mut w.h[i];
                if flap { (h.v.y, h.a) = (5.6, 1.0) }
                h.a *= 0.85;
                h.v.y -= 15.0 * DT;
                h.p.y += h.v.y * DT;
                h.on = false;
                let p = h.p + v(0.0, 0.5, 0.0);
                if p.y < 0.4 || p.y > 9.0 || w.of(1).any(|t| (t.p.x - p.x).abs() < 0.9 && (t.p.y - p.y).abs() < t.d.y / 2.0 + 0.3) {
                    w.out(i);
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let gate = w.of(1).filter(|t| t.p.x > p.x - 1.0).min_by(|a, b| a.p.x.total_cmp(&b.p.x)).map_or(4.0, |t| t.a);
            let slip = w.both(0.55 * (1.0 - w.h[i].skill));
            (O, p.y + 0.5 < gate - 0.35 + slip && w.h[i].v.y < 0.5 && w.chance(0.8))
        },
    },
    Mini {
        id: "bridge", name: "Invisible bridge", about: "Remember the way", how: "The way is shown for a moment. Wrong tiles let you fall.", goal: First, secs: 75,
        start: |w| {
            w.tiles(7, 12, 1.4, 40);
            (w.theme, w.back, w.push, w.speed) = (3, true, false, 4.0);
            // From the front row to the back row.
            let mut x = 3i32;
            for z in (1..11).rev() {
                let to = (x + w.pick(5) as i32 - 2).clamp(0, 6);
                for k in x.min(to)..=x.max(to) {
                    w.grid[k as usize + z * 7] = 41;
                }
                x = to;
            }
            (0..7).for_each(|k| (w.grid[k], w.grid[77 + k]) = (42, 42));
            w.squeeze(7.6, 1.4, 4.2);
            w.q = w.grid.clone();
            w.s[0] = 1.0;
            w.view(v(0.0, 0.0, 0.0), v(5.4, 0.6, 8.6), 0.95);
        },
        tick: |w| {
            // 43 is what nobody can tell apart.
            let show = w.t < 85 || w.t % 260 < 28;
            for c in 7..77 {
                w.grid[c] = if show { w.q[c] } else if w.s[0] < 0.0 { 41 } else { 43 };
            }
            for i in w.live() {
                if w.t < 85 {
                    w.h[i].i.d = O;
                }
                if w.h[i].on && let Some(c) = w.cell(w.h[i].p) && w.q[c] == 40 {
                    // Through the floor, back to the start.
                    w.burst(w.h[i].p, VIOLET);
                    w.again(i);
                    w.stun(i, 24);
                }
                w.h[i].far = -w.h[i].p.z;
                if w.h[i].p.z < -7.0 {
                    w.done(i);
                }
            }
            w.walk();
            if w.t == 85 { w.text = "GO!".into() }
            if w.t == 115 { w.text.clear() }
        },
        bot: |w, i| {
            if w.t < 86 {
                return (O, false);
            }
            let at = w.cell(w.h[i].p).unwrap_or(80);
            if w.h[i].wait > 0 && (w.h[i].aim - w.h[i].p).flat().len() > 0.25 {
                return (w.to(i, w.h[i].aim), false);
            }
            // Sometimes it remembers wrongly.
            let next = if w.chance(0.09 * (1.0 - w.h[i].skill)) { let l = w.next_to(at); Some(l[w.pick(l.len())]) } else { w.route(at, |c| w.q[c] != 40, |c| c < 7) };
            w.h[i].aim = next.map_or(O, |c| w.mid(c));
            w.h[i].wait = 12 + ((1.0 - w.h[i].skill) * 22.0) as i32;
            (w.to(i, w.h[i].aim), false)
        },
    },
    Mini {
        id: "doors", name: "Which door?", about: "Some are only painted on", how: "Run through the doors. Real ones break open for everybody.", goal: First, secs: 60,
        start: |w| {
            w.crowd(0.0, 1.3, 4.3, 0.9);
            track(w, 5.0, 48.0, 5);
            w.floor = Floor::Rect(5.0, 60.0);
            (w.fence, w.speed) = (Some((4.7, 59.0)), 5.6);
            for r in 0..7 {
                let good = w.pick(5);
                let too = w.pick(5);
                for k in 0..5 {
                    let real = k == good || (k == too && r < 4);
                    w.add(cube(1, v(k as f32 * 2.0 - 4.0, 1.0, -6.0 * (r + 1) as f32), v(1.9, 2.0, 0.35), [RED, GOLD, GREEN, BLUE, VIOLET][k]).n(real as i32));
                }
            }
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                let p = w.h[i].p;
                if let Some(n) = (0..w.things.len()).find(|n| { let t = &w.things[*n]; t.k == 1 && !t.gone && (t.p.x - p.x).abs() < 1.0 && (t.p.z - p.z).abs() < 0.6 }) {
                    if w.things[n].n == 1 {
                        w.things[n].gone = true;
                        w.burst(w.things[n].p, w.things[n].c);
                    } else {
                        let z = w.things[n].p.z;
                        w.h[i].p.z = z + if p.z > z { 0.61 } else { -0.61 };
                        w.h[i].v = v(0.0, 0.0, 5.0);
                        w.stun(i, 16);
                        // Everybody can see that this one is false.
                        (w.things[n].c, w.things[n].n) = (STONE, 2);
                    }
                }
            }
            line(w);
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let row = -6.0 * ((-p.z + 0.3) / 6.0).floor() - 6.0;
            let open = |x: f32| !w.of(1).any(|t| (t.p.z - row).abs() < 1.0 && (t.p.x - x).abs() < 0.5);
            let xs: Vec<f32> = (0..5).map(|k| k as f32 * 2.0 - 4.0).collect();
            if let Some(x) = xs.iter().copied().filter(|x| open(*x)).min_by(|a, b| (a - p.x).abs().total_cmp(&(b - p.x).abs())) {
                let near = (x - p.x).abs() < 0.5;
                return (w.to(i, v(x, 0.0, if near || row < -46.0 { p.z - 3.0 } else { row + 1.6 })), false);
            }
            let known = |w: &W, x: f32| w.of(1).any(|t| t.n == 2 && (t.p.z - row).abs() < 1.0 && (t.p.x - x).abs() < 0.5);
            if w.h[i].a != row || known(w, w.h[i].b) {
                let ok: Vec<f32> = xs.into_iter().filter(|x| !known(w, *x)).collect();
                let k = w.pick(ok.len());
                (w.h[i].a, w.h[i].b) = (row, ok.get(k).copied().unwrap_or(0.0));
            }
            let near = (w.h[i].b - p.x).abs() < 0.6;
            (w.to(i, v(w.h[i].b, 0.0, if near { row } else { row + 1.6 })), false)
        },
    },
    Mini {
        id: "maze", name: "Maze race", about: "Find the golden middle", how: "Everybody starts in a corner. First at the gold wins.", goal: First, secs: 75,
        start: |w| {
            super::most::maze(w, 25, 19, 0.7, 0.07);
            w.tall = |g| g as f32 * 0.5;
            (w.theme, w.push, w.r, w.speed) = (0, false, 0.26, 3.0);
            // More than six share the corners.
            for i in 0..w.n() {
                let c = [26, 448, 48, 426, 36, 438][i % 6];
                w.grid[c] = 0;
                w.h[i].p = w.mid(c);
                // Out of the corner in any case.
                let free = w.next_to(c).into_iter().any(|n| w.grid[n] == 0);
                if !free { w.grid[c + 1] = 0 }
            }
            // The middle, with a way in from every side.
            let m = 12 + 9 * 25;
            for c in [m, m - 1, m + 1, m - 25, m + 25] { w.grid[c] = 0 }
            let p = w.mid(m);
            w.add(body(1, Shape::Cone, p.at(0.5), v(0.8, 1.0, 0.8), GOLD));
            w.view(v(0.0, 0.0, 0.2), v(8.8, 0.7, 6.8), 1.1);
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                let d = (w.h[i].p - w.things[0].p).flat().len();
                w.h[i].far = -d;
                if d < 0.65 { w.done(i) }
            }
        },
        bot: |w, i| {
            let Some(at) = w.cell(w.h[i].p) else { return (O, false) };
            if (w.h[i].aim - w.h[i].p).flat().len() > 0.2 && w.h[i].wait > 0 {
                return (w.to(i, w.h[i].aim), false);
            }
            let lost = w.chance(0.34 * (1.0 - w.h[i].skill));
            let gold = w.cell(w.things[0].p);
            let next = if lost { let l: Vec<usize> = w.next_to(at).into_iter().filter(|c| w.grid[*c] == 0).collect(); l.get(w.pick(l.len())).copied() } else { w.route(at, |c| w.grid[c] == 0, |c| Some(c) == gold) };
            w.h[i].aim = w.mid(next.unwrap_or(at));
            w.h[i].wait = 16 + ((1.0 - w.h[i].skill) * 14.0) as i32;
            (w.to(i, w.h[i].aim), false)
        },
    },
    Mini {
        id: "logs", name: "River crossing", about: "From log to log", how: "Button: jump. Fall into the water and you start again.", goal: First, secs: 75,
        start: |w| {
            (w.floor, w.theme, w.push, w.jump, w.back, w.speed) = (Floor::None, 0, false, 6.8, true, 4.4);
            w.add(cube(5, v(0.0, -0.75, 0.0), v(40.0, 0.2, 40.0), WATER));
            w.add(cube(6, v(0.0, -0.3, 8.0), v(16.0, 0.6, 2.4), GREEN).solid());
            w.add(cube(6, v(0.0, -0.3, -8.0), v(16.0, 0.6, 2.4), GREEN).solid());
            w.crowd(7.8, 1.6, 7.0, 0.8);
            for r in 0..6 {
                let s = [1.7, -2.1, 1.4, -2.6, 2.0, -1.6][r];
                for k in 0..4 {
                    w.add(cube(1, v(k as f32 * 4.8 - 8.0 + r as f32, -0.2, 5.5 - 2.2 * r as f32), v(2.9 - 0.12 * r as f32, 0.45, 1.25), WOOD).solid().v(v(s, 0.0, 0.0)));
                }
            }
            w.view(v(0.0, 0.0, 0.2), v(7.6, 0.8, 8.8), 0.95);
        },
        tick: |w| {
            for t in w.things.iter_mut().filter(|t| t.k == 1) {
                if t.p.x.abs() > 9.6 { t.p.x = -9.55 * t.p.x.signum() }
            }
            w.walk();
            for i in w.live() {
                let p = w.h[i].p;
                w.h[i].far = -p.z;
                if p.y < -0.45 {
                    w.burst(p, WHITE);
                    w.again(i);
                } else if p.z < -7.0 && w.h[i].on {
                    w.done(i);
                }
            }
        },
        bot: |w, i| {
            let (p, on) = (w.h[i].p, w.h[i].on);
            if !on {
                // Over the log it wants, and with it.
                let z = w.h[i].aim.z;
                let x = w.of(1).filter(|t| (t.p.z - z).abs() < 0.8).map(|t| t.p.x + t.v.x * 0.2).min_by(|a, b| (a - p.x).abs().total_cmp(&(b - p.x).abs())).unwrap_or(p.x);
                let q = v(if (x - p.x).abs() > 0.7 { x - p.x } else { 0.0 }, 0.0, z - w.h[i].v.z * 0.12 - p.z);
                return (if q.len() < 0.15 { O } else { q.unit() }, false);
            }
            let next = if p.z > 6.6 { 5.5 } else { p.z - 2.2 };
            let edge = if p.z > 6.6 && p.z > 7.15 { v(0.0, 0.0, -1.0) } else { O };
            let under = w.things.iter().find(|t| t.solid && (t.p.z - p.z).abs() < 0.9 && (t.p.x - p.x).abs() < t.d.x / 2.0 + 0.2).map_or((p.x, 0.0), |t| (t.p.x, t.v.x));
            let land = next < -6.0 || w.of(1).any(|t| (t.p.z - next).abs() < 0.8 && (t.p.x + t.v.x * 0.55 - p.x - under.1 * 0.3).abs() < 1.0);
            let go = land && edge == O && w.chance(0.08 + 0.3 * w.h[i].skill);
            if go { w.h[i].aim = v(0.0, 0.0, if next < -6.0 { -7.6 } else { next }) }
            let back = if p.z < 6.6 && (under.0 - p.x).abs() > 0.5 { v((under.0 - p.x).signum() * 0.6, 0.0, 0.0) } else { O };
            (if go { v(0.0, 0.0, -1.0) } else if edge != O { edge } else { back }, go)
        },
    },
    Mini {
        id: "wire", name: "High wire", about: "Keep your balance", how: "Left and right against the leaning. The straighter you are, the faster you walk.", goal: First, secs: 60,
        start: |w| {
            w.row(0.0, 1.7);
            (w.floor, w.push, w.theme) = (Floor::None, false, 7);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.add(cube(5, v(x, -0.06, -15.0), v(0.1, 0.1, 32.0), COAL));
            }
            [1.0, -31.0].into_iter().for_each(|z| w.add(cube(5, v(0.0, -2.0, z), v(w.n() as f32 * 2.0, 4.0, 2.0), WOOD)));
            let x = w.wide(1.7);
            w.view(v(0.0, 0.6, -2.0), v(x + 0.5, 1.4, 4.0), 0.5);
            w.follow.z = 1.0;
            w.s[7] = 30.0;
        },
        tick: |w| {
            if w.t % 25 == 0 {
                for i in 0..w.n() { w.h[i].c = w.both(1.5) }
            }
            for i in w.live() {
                let slow = w.h[i].stun > 0;
                let h = &mut w.h[i];
                if slow { continue }
                // `a` is the leaning, `b` how it changes.
                h.b += (h.a * 4.2 + h.c + h.i.d.x * 6.0) * DT;
                h.b *= 0.985;
                h.a += h.b * DT;
                h.p.z -= (2.3 * (1.0 - h.a.abs() * 0.75)).max(0.3) * DT;
                h.face = v(0.0, 0.0, -1.0);
                if h.a.abs() > 1.0 {
                    (h.a, h.b) = (0.0, 0.0);
                    h.p.z = (h.p.z + 2.5).min(0.0);
                    w.burst(w.h[i].p, WHITE);
                    w.stun(i, 45);
                }
            }
            line(w);
        },
        bot: |w, i| {
            let h = &w.h[i];
            let e = h.a + h.b * (0.25 + 0.45 * h.skill);
            (if e.abs() < 0.06 + 0.22 * (1.0 - h.skill) { O } else { v(-e.signum(), 0.0, 0.0) }, false)
        },
    },
    Mini {
        id: "moon", name: "Moon landing", about: "Gently, please", how: "Land gently three times. Hold the button to brake. Too fast and you bounce up again.", goal: First, secs: 60,
        start: |w| {
            w.row(0.0, 2.2);
            (w.floor, w.push, w.theme, w.look) = (Floor::None, false, 3, Body::Ship);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.h[i].p.y = 13.0;
                w.h[i].face = v(0.0, 0.0, -1.0);
                w.add(body(5, Shape::Tube, v(x, -0.1, 0.0), v(1.9, 0.2, 1.9), SEATS[i]));
            }
            w.add(cube(5, v(0.0, -0.7, 0.0), v(w.n() as f32 * 2.2 + 28.0, 1.0, 14.0), STONE));
            let x = w.wide(2.2);
            w.view(v(0.0, 6.6, 0.0), v(x.max(6.4), 7.4, 1.2), 0.2);
        },
        tick: |w| {
            for i in w.live() {
                let h = &mut w.h[i];
                // The tank empties, so nobody can hover for long.
                let burn = h.i.a && h.b < 1.0;
                h.b = (h.b + if burn { 0.009 } else { -0.006 }).clamp(0.0, 1.0);
                h.a = burn as i32 as f32;
                h.v.y += if burn { 10.5 } else { -5.5 } * DT;
                h.p.y += h.v.y * DT;
                h.far = h.k as f32 * 30.0 - h.p.y;
                h.tag = format!("{:.0}  {}", h.v.y.abs() * 10.0, "●".repeat(h.k as usize));
                if h.p.y > 14.0 { (h.p.y, h.v.y) = (14.0, 0.0) }
                if h.p.y <= 0.0 {
                    h.p.y = 0.0;
                    if h.v.y > -2.0 {
                        h.k += 1;
                        if h.k >= 3 {
                            w.done(i);
                        } else {
                            h.v.y = 10.5;
                            w.burst(w.h[i].p, GOLD);
                        }
                    } else {
                        h.v.y = 8.0;
                        w.burst(w.h[i].p, ORANGE);
                    }
                }
            }
        },
        bot: |w, i| {
            let h = &w.h[i];
            let ok = (2.0 * 4.6 * h.p.y + 3.0).sqrt() * (0.5 + 0.46 * h.skill) + (1.0 - h.skill) * sin(w.t as f32 * 0.07 + i as f32) * 0.8;
            (O, -h.v.y > ok)
        },
    },
    Mini {
        id: "coconuts", name: "Coconut climb", about: "Up the palm tree", how: "You climb by yourself. Left and right: change sides before a coconut hits.", goal: First, secs: 60,
        start: |w| {
            w.row(0.0, 2.3);
            (w.floor, w.push, w.theme) = (Floor::None, false, 4);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.add(body(5, Shape::Tube, v(x, 14.0, 0.0), v(0.45, 32.0, 0.45), WOOD));
                (0..5).for_each(|k| { let d = dir(k as f32 * 1.256); w.add(body(5, Shape::Ball, v(x, 30.2, 0.0) + d * 0.8, v(1.7, 0.25, 1.7), GREEN)) });
                w.h[i].k = 1;
                w.h[i].home = v(x, 0.0, 0.0);
            }
            w.add(cube(5, v(0.0, -1.2, 0.0), v(w.n() as f32 * 2.3 + 18.0, 1.0, 8.0), WORLDS[4][2]));
            let x = w.wide(2.3);
            w.view(v(0.0, 2.4, 0.0), v(x.max(6.8), 4.2, 0.6), 0.1);
            w.follow.y = 1.0;
            w.s[7] = 28.0;
        },
        tick: |w| {
            for i in w.live() {
                let gap = (17.0 - w.secs() * 0.3).max(8.0) as usize;
                if w.pick(gap) == 0 && w.t > 25 && w.of(1).filter(|t| t.o == i && t.p.y > w.h[i].p.y + 4.0).count() == 0 {
                    let s = if w.chance(0.65) { w.h[i].k as f32 } else { -w.h[i].k as f32 };
                    let p = v(w.h[i].home.x + s * 0.55, w.h[i].p.y + 8.5, 0.0);
                    w.add(ball(1, p, 0.28, COAL).o(i).v(v(0.0, -7.5 - w.secs() * 0.1, 0.0)));
                }
                let h = &mut w.h[i];
                if h.i.d.x.abs() > 0.4 { h.k = h.i.d.x.signum() as i32 }
                h.p.y += if h.stun > 0 { -3.4 } else { 1.65 } * DT;
                h.p.y = h.p.y.max(0.0);
                h.a += (h.k as f32 - h.a) * 0.45;
                h.p.x = h.home.x + h.a * 0.55;
                h.face = v(-h.a, 0.0, 0.4).unit();
                h.far = h.p.y;
                let p = h.p + v(0.0, 0.6, 0.0);
                if h.stun <= 0 && let Some(n) = (0..w.things.len()).find(|n| { let t = &w.things[*n]; t.k == 1 && t.o == i && !t.gone && (t.p - p).len() < 0.7 }) {
                    w.things[n].gone = true;
                    w.burst(p, WOOD);
                    w.stun(i, 26);
                }
                if w.h[i].p.y >= w.s[7] { w.done(i) }
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.k == 1 && t.p.y < 0.0);
        },
        bot: |w, i| {
            let h = &w.h[i];
            let see = 1.0 + 2.6 * h.skill;
            let side = |s: f32| w.of(1).any(|t| t.o == i && t.p.y > h.p.y && t.p.y < h.p.y + see && (t.p.x - h.home.x) * s > 0.0);
            let k = h.k as f32;
            (if side(k) && !side(-k) && w.chance(0.25) { v(-k, 0.0, 0.0) } else { O }, false)
        },
    },
    Mini {
        id: "hops", name: "One or two?", about: "Think, then hop", how: "Left: one stone. Right: two stones. Look at the next one!", goal: First, secs: 45,
        start: |w| {
            w.row(0.0, 1.6);
            (w.floor, w.push, w.theme) = (Floor::None, false, 4);
            w.add(cube(5, v(0.0, -0.8, -30.0), v(w.n() as f32 * 1.6 + 32.0, 0.2, 90.0), WATER));
            // `q` are the stones that are there.
            let mut z = 0;
            w.q = vec![0];
            while z < 44 {
                z += if w.chance(0.45) { 2 } else { 1 };
                w.q.push(z);
            }
            for i in 0..w.n() {
                for z in w.q.clone() {
                    w.add(body(5, Shape::Tube, v(w.h[i].p.x, -0.15, -1.3 * z as f32), v(1.1, 0.3, 1.1), if z == *w.q.last().unwrap() { GOLD } else { STONE }));
                }
            }
            let x = w.wide(1.6);
            w.view(v(0.0, 0.4, -3.4), v(x.max(5.4), 1.2, 5.0), 0.7);
            w.follow.z = 1.0;
        },
        tick: |w| {
            for i in w.live() {
                let f = w.h[i].flick;
                if w.h[i].stun <= 0 && w.h[i].b <= 0.0 && let Some(f) = f.filter(|f| *f < 2) {
                    let to = w.h[i].k + 1 + f as i32;
                    w.h[i].b = 5.0;
                    if w.q.contains(&to) {
                        w.h[i].k = to;
                    } else {
                        w.stun(i, 30);
                        w.burst(w.h[i].p, WHITE);
                    }
                }
                let last = *w.q.last().unwrap_or(&0);
                let h = &mut w.h[i];
                h.b -= 1.0;
                let z = -1.3 * h.k as f32;
                h.p.z += (z - h.p.z) * 0.4;
                h.p.y = if h.stun > 8 { -0.7 } else { ((h.p.z - z).abs() * 0.8).min(0.7) };
                h.face = v(0.0, 0.0, -1.0);
                h.far = h.k as f32;
                if h.k >= last { w.done(i) }
            }
        },
        bot: |w, i| {
            if w.h[i].wait > 0 || w.h[i].stun > 0 {
                return (O, false);
            }
            w.h[i].wait = 9 + ((1.0 - w.h[i].skill) * 13.0) as i32 + w.pick(4) as i32;
            let one = w.q.contains(&(w.h[i].k + 1)) != w.chance(0.1 * (1.0 - w.h[i].skill));
            (v(if one { -1.0 } else { 1.0 }, 0.0, 0.0), false)
        },
    },
];
