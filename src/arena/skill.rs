//! Games of timing, aiming, memory and nerve. Everybody has a place of their own.

use super::math::*;
use super::render::Shape;
use super::world::{Body, DT, Floor, Goal::{Last, Most}, HZ, Mini, W, ball, body, cube};
use crate::theme::*;

/// A stage with everybody in a row, and something of their own in front of each.
fn stage(w: &mut W, theme: usize, high: f32, back: f32) {
    w.row(1.2, 2.2);
    (w.floor, w.push, w.theme) = (Floor::Rect(w.n() as f32 * 1.1 + 0.6, 2.6), false, theme);
    let x = w.wide(2.2) + 0.6;
    w.view(v(0.0, high / 2.0, -back / 2.0), v(x, high / 2.0 + 0.3, 2.2 + back / 2.0), 0.35);
}
/// A stage where all look at the same: many stand in several rows.
fn hall(w: &mut W, theme: usize, high: f32, back: f32) {
    if w.n() <= 8 {
        return stage(w, theme, high, back);
    }
    let x = 9.4;
    w.crowd(0.4, 2.2, 8.6, 0.95);
    (w.floor, w.push, w.theme) = (Floor::Rect(x, 2.6), false, theme);
    w.view(v(0.0, high / 2.0, -back / 2.0), v(x, high / 2.0 + 0.3, 2.2 + back / 2.0), 0.35);
}
/// Shows a direction as an arrow. 0 left, 1 right, 2 up, 3 down.
const WAYS: [&str; 4] = ["◄", "►", "▲", "▼"];
fn way(k: usize) -> V3 {
    [v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, 0.0, 1.0)][k % 4]
}
/// How far a bowling lane or a sheet of ice goes.
const LANE: f32 = 13.0;

pub const ALL: [Mini; 17] = [
    Mini {
        id: "clock", name: "Stop the clock", about: "Count in your head", how: "The clock goes dark. Press the button at exactly the time that is asked for.", goal: Most, secs: 45,
        start: |w| {
            hall(w, 6, 3.0, 1.0);
            w.s[0] = 6.0 + w.pick(5) as f32;
        },
        tick: |w| {
            // Three rounds; `s[1]` is when this one began.
            let t = (w.t as f32 - w.s[1]) * DT;
            let goal = w.s[0];
            w.text = if t < 3.0 { format!("{t:.1}   Stop at {goal:.0}") } else if t < goal + 2.0 { format!("?   Stop at {goal:.0}") } else { "…".into() };
            for i in w.live() {
                if w.hit(i) && w.h[i].k == 0 && t > 1.0 {
                    w.h[i].k = 1;
                    w.h[i].a = t;
                    w.h[i].tag = "✔".into();
                }
            }
            let all = w.h.iter().all(|h| h.k > 0);
            if (t > goal + 2.0 || all && t > goal) && w.s[2] == 0.0 {
                w.s[2] = w.t as f32;
                for i in 0..w.n() {
                    let e = if w.h[i].k > 0 { (w.h[i].a - goal).abs() } else { 9.0 };
                    let k = (10.0 - e * 10.0).max(0.0) as i32;
                    w.h[i].tag = if w.h[i].k > 0 { format!("{:.2}", w.h[i].a) } else { "–".into() };
                    w.score(i, k);
                }
            }
            if w.s[2] > 0.0 && w.t as f32 > w.s[2] + 75.0 {
                w.s[3] += 1.0;
                if w.s[3] >= 3.0 { w.stop = true }
                (w.s[1], w.s[2], w.s[0]) = (w.t as f32, 0.0, 4.0 + w.pick(6) as f32);
                w.h.iter_mut().for_each(|h| (h.k, h.tag) = (0, String::new()));
            }
        },
        bot: |w, i| {
            let t = (w.t as f32 - w.s[1]) * DT;
            if t < 0.05 || w.h[i].b == 0.0 { w.h[i].b = w.s[0] + w.both(1.3 * (1.0 - w.h[i].skill) + 0.1) }
            (O, t > w.h[i].b && w.h[i].k == 0)
        },
    },
    Mini {
        id: "striker", name: "High striker", about: "Hit it at the top", how: "Button: stop the light as high as you can. Five tries.", goal: Most, secs: 40,
        start: |w| {
            stage(w, 5, 5.4, 1.0);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.add(cube(5, v(x, 2.4, -0.6), v(0.7, 4.8, 0.2), COAL));
                w.add(cube(5, v(x, 4.72, -0.55), v(0.9, 0.3, 0.3), GOLD));
                w.add(ball(1, v(x, 0.3, -0.35), 0.3, RED).o(i));
            }
        },
        tick: |w| {
            for i in w.live() {
                let quick = 0.75 + 0.22 * w.h[i].k as f32;
                if w.h[i].b > 0.0 {
                    w.h[i].b -= 1.0;
                    if w.h[i].b == 0.0 { w.h[i].tag.clear() }
                } else if w.h[i].k < 5 {
                    w.h[i].a += quick * DT;
                    // Slow at the bottom, quick at the top.
                    let k = swing(w.h[i].a);
                    w.h[i].c = k * k * (3.0 - 2.0 * k) * 0.3 + k * k * 0.7;
                    if w.hit(i) {
                        w.h[i].k += 1;
                        w.h[i].b = 30.0;
                        let n = (w.h[i].c * 100.0) as i32;
                        w.h[i].tag = n.to_string();
                        w.score(i, n / 10 + if n > 96 { 3 } else { 0 });
                    }
                }
            }
            if w.h.iter().all(|h| h.k >= 5 && h.b <= 0.0) { w.stop = true }
            let y: Vec<f32> = w.h.iter().map(|h| 0.3 + h.c * 4.3).collect();
            w.things.iter_mut().filter(|t| t.k == 1).for_each(|t| t.p.y = y[t.o]);
        },
        bot: |w, i| {
            let ok = 0.72 + 0.22 * w.h[i].skill;
            (O, w.h[i].b <= 0.0 && w.h[i].c > ok && w.chance(0.45))
        },
    },
    Mini {
        id: "burst", name: "One more breath", about: "Bigger, but not too big", how: "Button: blow up your balloon. The biggest that does not burst wins the round.", goal: Most, secs: 50,
        start: |w| {
            stage(w, 5, 4.6, 0.6);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.add(ball(1, v(x, 2.0, 0.6), 0.2, SEATS[i]).o(i));
            }
            w.s[0] = 0.55 + w.rnd() * 0.45;
        },
        tick: |w| {
            let long = 11 * HZ;
            let t = w.t % (long + 50);
            if t < long {
                w.text = format!("{}", (long - t) / HZ + 1);
                for i in w.live() {
                    if w.hit(i) && w.h[i].k == 0 {
                        w.h[i].a += 0.02 + w.rnd() * 0.035;
                        // The same limit for all, and nobody knows it.
                        if w.h[i].a > w.s[0] {
                            w.h[i].k = 1;
                            w.h[i].a = 0.0;
                            let p = w.h[i].p + v(0.0, 2.0, 0.0);
                            w.burst(p, SEATS[i]);
                            w.stun(i, 30);
                        }
                    }
                }
            } else if t == long {
                w.text.clear();
                let mut order: Vec<usize> = (0..w.n()).filter(|i| w.h[*i].k == 0 && w.h[*i].a > 0.0).collect();
                order.sort_by(|a, b| w.h[*b].a.total_cmp(&w.h[*a].a));
                for (n, i) in order.into_iter().enumerate() {
                    w.score(i, [5, 3, 2, 1, 1, 1][n.min(5)]);
                }
            } else if t == long + 49 {
                w.s[0] = 0.4 + w.rnd() * 0.6;
                w.h.iter_mut().for_each(|h| (h.k, h.a, h.b) = (0, 0.0, 0.0));
            }
            let a: Vec<f32> = w.h.iter().map(|h| h.a).collect();
            for t in w.things.iter_mut() {
                let r = 0.3 + a[t.o] * 1.9;
                (t.d, t.p.y) = (v(r, r * 1.15, r), 1.5 + r / 2.0);
            }
        },
        bot: |w, i| {
            if w.h[i].b == 0.0 { w.h[i].b = (0.5 + w.both(0.08 + 0.42 * (1.0 - w.h[i].skill))).max(0.1) }
            (O, w.h[i].a < w.h[i].b && w.mash(i, 2.2))
        },
    },
    Mini {
        id: "copy", name: "Copy the dance", about: "One step more each time", how: "Look at the arrows, then repeat them with the stick.", goal: Last, secs: 110,
        start: |w| {
            hall(w, 7, 3.4, 0.6);
            (0..3).for_each(|_| { let k = w.pick(4) as i32; w.q.push(k) });
        },
        tick: |w| {
            // `s[0]` is when this round began, `s[1]` whether it is shown or repeated.
            let t = w.t - w.s[0] as i32;
            let step = (22 - w.q.len() as i32).max(11);
            if w.s[1] == 0.0 {
                let k = (t - 10) / step;
                w.text = if t < 10 || (t - 10) % step > step - 4 { String::new() } else { w.q.get(k as usize).map_or(String::new(), |q| WAYS[*q as usize].into()) };
                if t > 10 + step * w.q.len() as i32 {
                    (w.s[0], w.s[1]) = (w.t as f32, 1.0);
                    w.h.iter_mut().for_each(|h| (h.k, h.tag) = (0, String::new()));
                    w.text = "Now you!".into();
                }
                return;
            }
            let n = w.q.len() as i32;
            for i in w.live() {
                if let Some(f) = w.h[i].flick && w.h[i].k < n {
                    if w.q[w.h[i].k as usize] == f as i32 {
                        w.h[i].k += 1;
                        w.h[i].face = way(f);
                        w.h[i].v.y = 1.0;
                        w.h[i].tag = if w.h[i].k == n { "✔".into() } else { WAYS[f].into() };
                    } else {
                        w.out(i);
                    }
                }
            }
            let late = t > 40 + 24 * n;
            if late || w.live().iter().all(|i| w.h[*i].k == n) {
                if late {
                    let slow: Vec<usize> = w.live().into_iter().filter(|i| w.h[*i].k < n).collect();
                    slow.into_iter().for_each(|i| w.out(i));
                }
                let k = w.pick(4) as i32;
                w.q.push(k);
                if w.q.len() > 6 { let k = w.pick(4) as i32; w.q.push(k) }
                (w.s[0], w.s[1]) = (w.t as f32, 0.0);
                w.h.iter_mut().for_each(|h| h.tag.clear());
            }
        },
        bot: |w, i| {
            if w.s[1] == 0.0 || w.h[i].k as usize >= w.q.len() || w.h[i].wait > 0 {
                return (O, false);
            }
            w.h[i].wait = 9 + ((1.0 - w.h[i].skill) * 10.0) as i32;
            let miss = (w.q.len() as f32 - 2.0) * 0.016 * (1.3 - w.h[i].skill);
            let k = w.q[w.h[i].k as usize] as usize + w.chance(miss) as usize;
            (way(k), false)
        },
    },
    Mini {
        id: "quickdraw", name: "Quick draw", about: "Wait for it…", how: "Press the button as soon as it says NOW. Too early costs a point.", goal: Most, secs: 60,
        start: |w| {
            hall(w, 4, 2.6, 0.6);
            w.s[0] = 70.0 + w.rnd() * 100.0;
        },
        tick: |w| {
            w.s[0] -= 1.0;
            let now = w.s[0] <= 0.0;
            if w.s[0] == 0.0 || (now && w.s[1] == 0.0) {
                (w.s[1], w.text) = (1.0, "NOW!".into());
            } else if !now {
                w.text = if w.s[0] < 60.0 && (w.s[2] as i32 + w.s[0] as i32 / 9) % 5 == 0 { "NOT YET".into() } else { "Wait…".into() };
            }
            for i in w.live() {
                if w.h[i].tap && w.h[i].k == 0 {
                    if now {
                        w.s[3] += 1.0;
                        let n = [5, 3, 2, 1, 1, 1][(w.s[3] as usize - 1).min(5)];
                        w.score(i, n);
                        w.h[i].k = 1;
                    } else {
                        w.score(i, -1);
                        w.h[i].k = 2;
                        w.h[i].tag = "✖".into();
                    }
                }
            }
            if w.s[0] < -45.0 {
                w.s[2] += 1.0;
                if w.s[2] >= 6.0 { w.stop = true }
                (w.s[0], w.s[1], w.s[3]) = (55.0 + w.rnd() * 130.0, 0.0, 0.0);
                w.h.iter_mut().for_each(|h| (h.k, h.a, h.tag) = (0, 0.0, String::new()));
            }
        },
        bot: |w, i| {
            if w.h[i].a == 0.0 { w.h[i].a = 5.0 + (1.0 - w.h[i].skill) * 11.0 + w.pick(5) as f32 }
            let fooled = w.text == "NOT YET" && w.chance(0.012 * (1.0 - w.h[i].skill));
            (O, fooled || w.s[0] < -w.h[i].a && w.h[i].k == 0)
        },
    },
    Mini {
        id: "beat", name: "Arrow beat", about: "In time with the music", how: "Push the stick the way of the arrow when it is on the white line.", goal: Most, secs: 40,
        start: |w| {
            stage(w, 3, 3.0, 7.0);
            w.add(cube(5, v(0.0, 0.05, -0.8), v(w.n() as f32 * 2.2, 0.06, 0.25), WHITE));
        },
        tick: |w| {
            let gap = (24 - w.t / 100).max(12);
            if w.t % gap == 0 && w.t < 35 * HZ {
                // The same for everybody.
                let k = w.pick(4);
                for i in 0..w.n() {
                    let p = v(w.h[i].home.x, 0.4, -9.0);
                    let yaw = [-PI / 2.0, PI / 2.0, PI, 0.0][k];
                    w.add(body(1, Shape::Cone, p, v(0.75, 1.0, 0.35), [RED, BLUE, GOLD, GREEN][k]).n(k as i32).o(i).yaw(yaw).v(v(0.0, 0.0, 5.6)));
                }
            }
            for i in w.live() {
                if let Some(f) = w.h[i].flick {
                    w.h[i].face = way(f);
                    let near = (0..w.things.len()).filter(|n| w.things[*n].k == 1 && w.things[*n].o == i && !w.things[*n].gone).min_by(|a, b| (w.things[*a].p.z + 0.8).abs().total_cmp(&(w.things[*b].p.z + 0.8).abs()));
                    if let Some(n) = near {
                        let e = (w.things[n].p.z + 0.8).abs();
                        if e < 1.2 {
                            w.things[n].gone = true;
                            let ok = w.things[n].n == f as i32;
                            w.score(i, if !ok { -1 } else if e < 0.4 { 3 } else if e < 0.75 { 2 } else { 1 });
                        }
                    }
                }
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.p.z > 0.6);
        },
        bot: |w, i| {
            let Some(t) = w.of(1).filter(|t| t.o == i).max_by(|a, b| a.p.z.total_cmp(&b.p.z)) else { return (O, false) };
            let (z, n) = (t.p.z, t.n as usize);
            let slip = w.both(1.1 * (1.0 - w.h[i].skill));
            if (z + 0.9 + slip).abs() < 0.22 { (way(if w.chance(0.06 * (1.0 - w.h[i].skill)) { n + 1 } else { n }), false) } else { (O, false) }
        },
    },
    Mini {
        id: "stack", name: "Block tower", about: "Straight up", how: "Button: drop the block. What sticks out falls off.", goal: Most, secs: 45,
        start: |w| {
            stage(w, 6, 3.4, 1.0);
            w.h.iter_mut().for_each(|h| (h.a, h.b) = (1.5, 0.0));
            for i in 0..w.n() {
                w.h[i].p.z = 1.9;
                let x = w.h[i].home.x;
                let x = if x == 0.0 { w.h[i].p.x } else { x };
                w.add(cube(1, v(x, 0.0, -0.4), v(1.5, 0.36, 1.2), SEATS[i]).o(i));
            }
            let x = w.wide(2.2);
            w.view(v(0.0, 2.2, 0.0), v(x + 0.6, 2.6, 1.6), 0.25);
        },
        tick: |w| {
            for i in w.live() {
                if w.h[i].k < 0 {
                    continue;
                }
                // `a` is the width that is left, `b` the middle of the tower, `c` where the block swings.
                let speed = 0.55 + 0.02 * w.h[i].score as f32;
                w.h[i].far += speed * DT;
                w.h[i].c = (swing(w.h[i].far) * 2.0 - 1.0) * 1.05;
                if w.hit(i) {
                    let off = w.h[i].c - w.h[i].b;
                    let left = w.h[i].a - off.abs();
                    let y = 0.36 * (w.h[i].score + 1) as f32;
                    let x = w.h[i].home.x;
                    if left <= 0.05 {
                        w.h[i].k = -1;
                        w.h[i].tag = "✖".into();
                        w.add(cube(2, v(x + w.h[i].c, y, -0.4), v(w.h[i].a, 0.34, 1.2), STONE).g(20.0));
                    } else {
                        if off.abs() < 0.07 {
                            w.burst(v(x + w.h[i].b, y, 0.2), WHITE);
                        } else {
                            let cut = w.h[i].b + off + off.signum() * left / 2.0;
                            w.add(cube(2, v(x + cut, y, -0.4), v(off.abs(), 0.34, 1.2), STONE).g(20.0));
                            w.h[i].a = left;
                            w.h[i].b += off / 2.0;
                        }
                        w.h[i].score += 1;
                        let (a, b) = (w.h[i].a, w.h[i].b);
                        let c = if w.h[i].score % 2 == 0 { SEATS[i] } else { SEATS[i].gamma_multiply(0.75).to_opaque() };
                        w.add(cube(1, v(x + b, y, -0.4), v(a, 0.36, 1.2), c).o(i));
                    }
                }
            }
            if w.h.iter().all(|h| h.k < 0) { w.stop = true }
            // The blocks that swing.
            w.things.iter_mut().filter(|t| t.k == 3).for_each(|t| t.gone = true);
            for i in 0..w.n() {
                if w.h[i].k >= 0 {
                    let p = v(w.h[i].home.x + w.h[i].c, 0.36 * (w.h[i].score + 1) as f32 + 0.05, -0.4);
                    w.add(cube(3, p, v(w.h[i].a, 0.36, 1.2), GOLD));
                }
            }
            // The picture goes up with the towers.
            let top = w.h.iter().map(|h| h.score).max().unwrap_or(0) as f32 * 0.36;
            w.cam.c.y += ((top - 1.0).max(2.2) - w.cam.c.y) * 0.08;
        },
        bot: |w, i| {
            let e = (w.h[i].c - w.h[i].b).abs();
            let slip = 0.04 + 0.2 * (1.0 - w.h[i].skill);
            (O, e < slip && w.chance(0.35))
        },
    },
    Mini {
        id: "hoops", name: "Hoops", about: "How much strength?", how: "Hold the button, let go to throw. The basket moves after each hit.", goal: Most, secs: 45,
        start: |w| {
            stage(w, 7, 4.6, 7.5);
            for i in 0..w.n() {
                w.h[i].a = 3.0 + w.pick(4) as f32 * 0.9;
                let p = v(w.h[i].p.x, 2.6, 0.8 - w.h[i].a);
                w.add(body(1, Shape::Ring, p, v(1.3, 1.6, 1.3), ORANGE).o(i));
                w.add(cube(2, p + v(0.0, 0.55, -0.7), v(1.5, 1.1, 0.1), WHITE).o(i));
            }
        },
        tick: |w| {
            for i in w.live() {
                if w.h[i].stun <= 0 && w.h[i].i.a && w.h[i].k == 0 {
                    w.h[i].b = (w.h[i].b + 0.022).min(1.0);
                } else if w.h[i].b > 0.0 {
                    let far = 1.5 + w.h[i].b * 6.5;
                    // One second in the air, right through the height of the basket.
                    let p = w.h[i].p + v(0.0, 1.3, -0.4);
                    w.add(ball(3, p, 0.3, ORANGE).o(i).g(12.0).v(v(0.0, 7.3, -far)));
                    (w.h[i].b, w.h[i].k) = (0.0, 32);
                }
                w.h[i].k = (w.h[i].k - 1).max(0);
                w.h[i].tag = "●".repeat((w.h[i].b * 10.0) as usize);
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.k != 3 { continue }
                w.things[n].gone = t.p.y < 0.2;
                let Some(m) = (0..w.things.len()).find(|m| w.things[*m].k == 1 && w.things[*m].o == t.o) else { continue };
                let q = t.p - w.things[m].p;
                if t.v.y < 0.0 && q.y < 0.1 && q.y > -0.4 && q.flat().len() < 0.55 {
                    w.things[n].gone = true;
                    w.burst(t.p, GOLD);
                    w.score(t.o, if q.flat().len() < 0.2 { 3 } else { 2 });
                    let was = w.h[t.o].a;
                    while (w.h[t.o].a - was).abs() < 0.5 { w.h[t.o].a = 3.0 + w.pick(6) as f32 * 0.7 }
                    let z = 0.8 - w.h[t.o].a;
                    for b in w.things.iter_mut().filter(|b| b.o == t.o && (b.k == 1 || b.k == 2)) { b.p.z = if b.k == 1 { z } else { z - 0.7 } }
                }
            }
        },
        bot: |w, i| {
            if w.h[i].k > 0 {
                w.h[i].c = 0.0;
                return (O, false);
            }
            if w.h[i].c == 0.0 {
                // Time in the air to the height of the basket is about 0.98 seconds.
                w.h[i].c = ((w.h[i].a) / 1.0 - 1.5) / 6.5 + w.both(0.1 * (1.0 - w.h[i].skill) + 0.02);
            }
            (O, w.h[i].b < w.h[i].c.clamp(0.03, 0.97))
        },
    },
    Mini {
        id: "fishing", name: "Gone fishing", about: "Patience, and then quick", how: "Press the button when your float goes under. Not before.", goal: Most, secs: 45,
        start: |w| {
            stage(w, 4, 2.4, 4.0);
            w.floor = Floor::Rect(w.n() as f32 * 1.1 + 0.6, 2.0);
            w.add(cube(5, v(0.0, -0.4, -6.0), v(w.n() as f32 * 2.2 + 27.0, 0.2, 10.0), WATER));
            for i in 0..w.n() {
                w.add(ball(1, v(w.h[i].p.x, -0.1, -3.2), 0.24, RED).o(i));
                w.h[i].a = 40.0 + w.rnd() * 90.0;
                w.h[i].face = v(0.0, 0.0, -1.0);
            }
        },
        tick: |w| {
            for i in w.live() {
                w.h[i].a -= 1.0;
                let a = w.h[i].a;
                // It twitches before, to fool you.
                if a > 5.0 && w.chance(0.012) { w.h[i].c = 5.0 }
                w.h[i].c -= 1.0;
                let long = 17.0 - w.h[i].k as f32 * 2.0;
                let bite = a <= 0.0 && a > -long;
                if w.hit(i) && w.h[i].b <= 0.0 {
                    if bite {
                        let n = w.h[i].k + 1;
                        w.score(i, n);
                        w.add(ball(2, v(w.h[i].p.x, 0.0, -3.0), 0.2 + 0.1 * n as f32, [BLUE, ORANGE, GOLD][n as usize - 1]).g(14.0).v(v(0.0, 7.0, 4.0)));
                        w.h[i].a = -99.0;
                    } else {
                        w.h[i].b = 45.0;
                        w.h[i].tag = "✖".into();
                    }
                }
                w.h[i].b -= 1.0;
                if w.h[i].b == 0.0 { w.h[i].tag.clear() }
                if a <= -long {
                    w.h[i].a = 35.0 + w.rnd() * 110.0;
                    w.h[i].k = [0, 0, 1, 1, 2][w.pick(5)];
                }
                let y = if bite { -0.75 } else if w.h[i].c > 0.0 { -0.27 } else { -0.1 };
                w.things.iter_mut().filter(|t| t.k == 1 && t.o == i).for_each(|t| t.p.y += (y - t.p.y) * 0.5);
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.k == 2 && t.age > 30);
        },
        bot: |w, i| {
            let slow = 5.0 + 11.0 * (1.0 - w.h[i].skill);
            let fooled = w.h[i].c == 3.0 && w.chance(0.25 * (1.0 - w.h[i].skill));
            (O, fooled || w.h[i].a < -slow && w.h[i].a > -30.0 && w.chance(0.5))
        },
    },
    Mini {
        id: "count", name: "How many?", about: "Count the sheep", how: "Count them, then choose the number with left and right.", goal: Most, secs: 80,
        start: |w| {
            hall(w, 0, 2.4, 8.0);
            w.add(cube(5, v(0.0, -0.3, -6.0), v(30.0, 0.5, 9.0), WORLDS[0][3]));
            w.s[0] = -1.0;
        },
        tick: |w| {
            // 170 steps to look, 110 to choose, 60 for the answer.
            let t = (w.t - 1) % 340;
            let round = (w.t - 1) / 340;
            if t == 0 {
                if round >= 3 { w.stop = true }
                let n = 6 + round as usize * 4 + w.pick(9);
                w.s[1] = n as f32;
                w.things.retain(|t| t.k != 1);
                for _ in 0..n {
                    let s = if w.chance(0.5) { 1.0 } else { -1.0 };
                    let far = 9.0 + w.rnd() * 7.0;
                    let f = 3.4 + w.rnd() * 2.4 + round as f32 * 0.5;
                    let z = -3.0 - w.rnd() * 6.0;
                    // Others run along, but do not count.
                    w.add(ball(1, v(-far * s, 0.35, z), 0.38, WHITE).v(v(s * f, 0.0, 0.0)));
                }
                for _ in 0..2 + round {
                    let z = -3.0 - w.rnd() * 6.0;
                    let far = 9.0 + w.rnd() * 5.0;
                    w.add(ball(1, v(far, 0.3, z), 0.34, WOOD).v(v(-4.0, 0.0, 0.0)));
                }
                w.text = "White sheep only".into();
                w.h.iter_mut().for_each(|h| (h.k, h.tag, h.a) = (10, String::new(), 0.0));
            } else if t == 215 {
                w.text = "How many?".into();
            }
            if (215..300).contains(&t) {
                for i in 0..w.n() {
                    let d = w.h[i].i.d.x;
                    w.h[i].b = if d == 0.0 { 0.0 } else { w.h[i].b + 1.0 };
                    if w.h[i].b == 1.0 || w.h[i].b > 9.0 && w.t % 3 == 0 {
                        w.h[i].k = (w.h[i].k + d.signum() as i32).clamp(0, 40);
                    }
                    w.h[i].tag = w.h[i].k.to_string();
                }
            } else if t == 300 {
                w.text = format!("{}!", w.s[1]);
                for i in 0..w.n() {
                    let e = (w.h[i].k - w.s[1] as i32).abs();
                    w.score(i, (5 - e * if e > 1 { 1 } else { 2 }).max(0));
                }
            }
        },
        bot: |w, i| {
            if w.h[i].a == 0.0 { w.h[i].a = w.s[1] + w.both(4.5 * (1.0 - w.h[i].skill)) + 0.01 }
            let e = (w.h[i].a + 0.5).floor() as i32 - w.h[i].k;
            (if e == 0 || w.t % 6 < 3 { O } else { v(e.signum() as f32, 0.0, 0.0) }, false)
        },
    },
    Mini {
        id: "cups", name: "Three cups", about: "Where is the ball?", how: "Watch the cups, then choose left, middle or right with the stick. The quickest get more.", goal: Most, secs: 80,
        start: |w| {
            hall(w, 7, 3.0, 4.0);
            w.add(cube(5, v(0.0, 0.3, -2.8), v(8.5, 0.6, 1.8), WOOD));
            (0..3).for_each(|k| w.add(body(1, Shape::Cone, v(k as f32 * 2.6 - 2.6, 1.3, -2.8), v(1.4, 1.5, 1.4), RED).n(k)));
            w.add(ball(2, v(0.0, 0.85, -2.8), 0.26, WHITE));
            w.s[1] = -1.0;
        },
        tick: |w| {
            // `s[0]` the place of the ball, `s[1]` steps into the round, `s[2]` rounds.
            w.s[1] += 1.0;
            let t = w.s[1] as i32;
            let r = w.s[2] as i32;
            let step = (17 - 2 * r).max(6);
            let swaps = 5 + 2 * r;
            let go = 45 + step * swaps;
            if t == 0 {
                w.s[0] = w.pick(3) as f32;
                w.things.iter_mut().filter(|t| t.k == 1).enumerate().for_each(|(k, t)| t.n = k as i32);
                w.h.iter_mut().for_each(|h| (h.k, h.tag, h.a) = (0, String::new(), 0.0));
                w.text = "Look!".into();
            }
            if t >= 45 && t < go && (t - 45) % step == 0 {
                w.text.clear();
                // Two change their places.
                let a = w.pick(3) as i32;
                let b = (a + 1 + w.pick(2) as i32) % 3;
                w.things.iter_mut().filter(|t| t.k == 1).for_each(|t| t.n = if t.n == a { b } else if t.n == b { a } else { t.n });
                w.s[0] = if w.s[0] == a as f32 { b as f32 } else if w.s[0] == b as f32 { a as f32 } else { w.s[0] };
            }
            let open = t < 35 || t > go + 90;
            let ball = w.s[0] as i32;
            for c in w.things.iter_mut().filter(|t| t.k == 1) {
                let to = v(c.n as f32 * 2.6 - 2.6, if open && c.n == ball { 2.6 } else { 1.3 }, -2.8);
                let far = to.x - c.p.x;
                c.p.x += far * (0.12 + 0.03 * r as f32).min(0.4).max(3.0 / step as f32 * 0.8);
                c.p.y += (to.y - c.p.y) * 0.25;
                c.p.z = -2.8 + far * 0.35;
            }
            w.things.iter_mut().filter(|t| t.k == 2).for_each(|t| t.p = v(ball as f32 * 2.6 - 2.6, if open { 0.86 } else { -9.0 }, -2.8));
            if t == go { w.text = "Left, middle or right?".into() }
            if t > go && t < go + 90 {
                for i in 0..w.n() {
                    if let Some(f) = w.h[i].flick {
                        w.h[i].k = [1, 3, 2, 2][f];
                        w.h[i].b = t as f32;
                        w.h[i].face = [v(-1.0, 0.0, -0.4), v(1.0, 0.0, -0.4), v(0.0, 0.0, -1.0), v(0.0, 0.0, -1.0)][f].unit();
                        w.h[i].tag = "✔".into();
                    }
                }
            } else if t == go + 92 {
                w.text.clear();
                let mut quick: Vec<usize> = w.live().into_iter().filter(|i| w.h[*i].k - 1 == ball).collect();
                quick.sort_by(|a, b| w.h[*a].b.total_cmp(&w.h[*b].b));
                quick.into_iter().take(3).enumerate().for_each(|(n, i)| w.h[i].score += 3 - n as i32);
                for i in 0..w.n() {
                    let ok = w.h[i].k - 1 == ball;
                    w.h[i].tag = ["–", "◄", "▲", "►"][w.h[i].k as usize].into();
                    if ok { w.score(i, 1 + r) }
                }
            } else if t > go + 150 {
                (w.s[1], w.s[2]) = (-1.0, w.s[2] + 1.0);
                if w.s[2] >= 5.0 { w.stop = true }
            }
        },
        bot: |w, i| {
            if w.text != "Left, middle or right?" || w.h[i].k > 0 {
                return (O, false);
            }
            if !w.chance(0.06) { return (O, false) }
            let sure = w.chance(0.35 + 0.65 * w.h[i].skill - 0.06 * w.s[2]);
            let k = if sure { w.s[0] as usize } else { w.pick(3) };
            ([way(0), way(2), way(1)][k], false)
        },
    },
    Mini {
        id: "bowling", name: "Bowling", about: "Ten pins, four balls", how: "The arrow swings. Button: roll the ball that way.", goal: Most, secs: 50,
        start: |w| {
            stage(w, 6, 1.6, LANE);
            w.floor = Floor::None;
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.h[i].p.z = 1.9;
                w.h[i].face = v(0.0, 0.0, -1.0);
                w.add(cube(5, v(x, -0.1, -4.8), v(2.1, 0.2, LANE + 3.0), WOOD));
                w.add(cube(5, v(x, -0.05, 1.0), v(2.1, 0.12, 0.12), WHITE));
                pins(w, i);
                w.h[i].b = i as f32 * 0.3;
            }
            let x = w.wide(2.2);
            w.view(v(0.0, 0.4, -4.4), v(x + 0.3, 0.8, 6.8), 0.62);
        },
        tick: |w| {
            for i in w.live() {
                let x = w.h[i].home.x;
                // `k` balls rolled, `c` waits, `a` where the arrow points.
                if w.h[i].c > 0.0 {
                    w.h[i].c -= 1.0;
                    if w.h[i].c == 0.0 {
                        w.things.retain(|t| !(t.o == i && (t.k == 1 || t.k == 2)));
                        if w.h[i].k < 4 { pins(w, i) }
                    }
                } else if w.h[i].k < 4 {
                    w.h[i].b += (0.75 + 0.16 * w.h[i].k as f32) * DT;
                    w.h[i].a = swing(w.h[i].b) * 2.0 - 1.0;
                    if w.hit(i) {
                        w.h[i].k += 1;
                        w.h[i].c = 72.0;
                        let d = v(w.h[i].a * 0.125, 0.0, -1.0).unit();
                        w.add(ball(1, v(x, 0.28, 0.8), 0.28, SEATS[i]).o(i).v(d * 10.5));
                    }
                }
            }
            for n in 0..w.things.len() {
                let b = w.things[n].clone();
                if b.k != 1 && !(b.k == 2 && b.n == 1 && b.v.flat().len() > 2.0) { continue }
                for m in 0..w.things.len() {
                    let t = &w.things[m];
                    if m == n || t.k != 2 || t.o != b.o || t.n == 1 { continue }
                    let q = (t.p - b.p).flat();
                    if q.len() < if b.k == 1 { 0.39 } else { 0.31 } {
                        let d = (q.unit() + b.v.unit() * 0.35).unit();
                        let t = &mut w.things[m];
                        (t.n, t.v, t.g) = (1, d * (b.v.flat().len() * 0.55).max(1.5) + v(0.0, 2.2, 0.0), 14.0);
                        w.h[b.o].score += 1;
                    }
                }
                let t = &mut w.things[n];
                if t.k == 2 {
                    t.yaw += 0.3;
                    t.v = t.v.flat() * 0.93 + v(0.0, t.v.y, 0.0);
                }
                if (b.p.x - w.h[b.o].home.x).abs() > 1.05 { t.g = 14.0 }
            }
            if w.h.iter().all(|h| h.k >= 4 && h.c <= 0.0) { w.stop = true }
        },
        bot: |w, i| {
            let e = w.h[i].a.abs();
            (O, w.h[i].c <= 0.0 && w.h[i].k < 4 && e < 0.15 + 0.9 * (1.0 - w.h[i].skill) && w.chance(0.12))
        },
    },
    Mini {
        id: "archery", name: "Archery", about: "The hand is never still", how: "Your sight wanders over your target. Button: shoot. Five arrows.", goal: Most, secs: 45,
        start: |w| {
            stage(w, 0, 3.8, 3.0);
            for i in 0..w.n() {
                let x = w.h[i].p.x;
                w.h[i].p.z = 1.9;
                w.h[i].face = v(0.0, 0.0, -1.0);
                for (k, c) in [WHITE, BLUE, RED, GOLD].into_iter().enumerate() {
                    let r = 1.0 - 0.25 * k as f32;
                    w.add(ball(5, v(x, 2.2, -3.0 + 0.06 * k as f32), 0.0, c).a(r));
                    w.things.last_mut().unwrap().d = v(r * 2.0, r * 2.0, 0.12);
                }
                w.add(ball(1, O, 0.09, COAL).o(i));
                w.h[i].a = w.rnd() * 9.0;
            }
        },
        tick: |w| {
            for i in w.live() {
                let quick = 1.0 + 0.16 * w.h[i].k as f32;
                w.h[i].b -= 1.0;
                if w.h[i].b <= 0.0 && w.h[i].k < 5 {
                    // The stick helps a little against the wandering.
                    let pull = w.h[i].i.d;
                    w.h[i].a += quick * DT * 2.1;
                    let a = w.h[i].a;
                    let to = v(sin(a) * 0.85 + sin(a * 2.7) * 0.25 + pull.x * 0.25, sin(a * 1.61 + 1.0) * 0.85 - pull.z * 0.25, 0.0);
                    w.h[i].aim = to;
                    if w.hit(i) {
                        w.h[i].k += 1;
                        w.h[i].b = 26.0;
                        let e = to.len();
                        let n = if e < 0.25 { 10 } else { (10.0 - e * 8.0).max(0.0) as i32 };
                        w.score(i, n);
                        w.h[i].tag = n.to_string();
                        w.add(cube(6, v(w.h[i].home.x, 2.2, -2.5) + to, v(0.06, 0.06, 0.7), SEATS[i]));
                    }
                }
                let p = v(w.h[i].home.x, 2.2, -2.7) + w.h[i].aim;
                w.things.iter_mut().filter(|t| t.k == 1 && t.o == i).for_each(|t| t.p = p);
            }
            if w.h.iter().all(|h| h.k >= 5 && h.b <= 0.0) { w.stop = true }
        },
        bot: |w, i| {
            // It uses `aim` for the sight, like everybody.
            let ok = w.h[i].aim.len() < 0.2 + 0.5 * (1.0 - w.h[i].skill);
            (O, w.t > 15 && ok && w.h[i].b < -4.0 && w.chance(0.3))
        },
    },
    Mini {
        id: "longjump", name: "Long jump", about: "Speed, and the right moment", how: "Press the button fast to run. Push the stick up to jump, before the red line!", goal: Most, secs: 60,
        start: |w| {
            stage(w, 4, 2.0, 10.0);
            w.floor = Floor::None;
            let x = w.n() as f32 * 1.15;
            w.add(cube(5, v(0.0, -0.1, 2.5), v(x * 2.0, 0.2, 13.0), ORANGE));
            w.add(cube(5, v(0.0, 0.03, -3.9), v(x * 2.0, 0.08, 0.2), RED));
            w.add(cube(5, v(0.0, -0.12, -10.0), v(x * 2.0, 0.2, 12.0), WORLDS[4][2]));
            (1..6).for_each(|k| w.add(cube(5, v(0.0, 0.0, -4.0 - 2.0 * k as f32), v(x * 2.0, 0.04, 0.06), WHITE)));
            w.h.iter_mut().for_each(|h| h.p.z = 8.0);
            let x = w.wide(2.3);
            w.view(v(0.0, 0.8, -3.2), v(x, 1.6, 11.0), 0.7);
        },
        tick: |w| {
            for i in w.live() {
                let push = w.hit(i);
                let up = w.h[i].flick == Some(2);
                let h = &mut w.h[i];
                h.face = v(0.0, 0.0, -1.0);
                h.b -= 1.0;
                if h.b > 0.0 { continue }
                if h.b == 0.0 {
                    (h.p, h.v, h.on) = (h.home, O, true);
                    h.tag.clear();
                }
                if h.k >= 3 { continue }
                if h.on {
                    h.v.z = h.v.z * 0.955 - if push { 0.95 } else { 0.0 };
                    if up && h.p.z < 3.0 {
                        (h.v.y, h.on) = (4.6, false);
                    } else if h.p.z < -4.0 {
                        (h.tag, h.k, h.b) = ("✖".into(), h.k + 1, 45.0);
                        continue;
                    }
                } else {
                    h.v.y -= 11.0 * DT;
                }
                h.p += h.v * DT;
                if !h.on && h.p.y <= 0.0 {
                    h.p.y = 0.0;
                    let far = ((-4.0 - h.p.z) * 10.0).max(0.0) as i32;
                    (h.k, h.b) = (h.k + 1, 45.0);
                    h.tag = format!("{:.1} m", far as f32 / 10.0);
                    // The best of three counts.
                    h.score = h.score.max(far);
                    w.burst(w.h[i].p, GOLD);
                }
            }
            if w.h.iter().all(|h| h.k >= 3 && h.b <= 0.0) { w.stop = true }
        },
        bot: |w, i| {
            if w.h[i].on && w.h[i].b <= 0.0 && w.h[i].a == 0.0 { w.h[i].a = 0.2 + w.rnd() * (2.6 - 2.0 * w.h[i].skill) }
            if !w.h[i].on { w.h[i].a = 0.0 }
            let jump = w.h[i].on && w.h[i].p.z < -4.0 + w.h[i].a + 0.25;
            (if jump { way(2) } else { O }, w.mash(i, 6.0))
        },
    },
    Mini {
        id: "curling", name: "Curling", about: "Close to the middle", how: "Left and right: aim. Hold the button for strength, let go to slide. Three stones.", goal: Most, secs: 60,
        start: |w| {
            (w.floor, w.push, w.theme) = (Floor::None, false, 1);
            w.squeeze(5.6, 1.3, 4.4);
            w.add(cube(5, v(0.0, -0.1, -1.0), v(10.0, 0.2, 16.0), WORLDS[1][2]));
            for (k, c) in [BLUE, WHITE, RED, WHITE].into_iter().enumerate() {
                let r = [2.6, 1.8, 1.0, 0.35][k];
                w.add(body(5, Shape::Tube, v(0.0, 0.01 + 0.012 * k as f32, -5.0), v(r * 2.0, 0.02, r * 2.0), c));
            }
            w.h.iter_mut().for_each(|h| h.face = v(0.0, 0.0, -1.0));
            w.view(v(0.0, 0.2, -0.9), v(5.2, 0.8, 7.6), 0.95);
        },
        tick: |w| {
            for i in w.live() {
                w.h[i].b -= 1.0;
                w.h[i].c = (w.h[i].c + w.h[i].i.d.x * 0.012).clamp(-0.6, 0.6);
                w.h[i].face = v(w.h[i].c, 0.0, -1.0).unit();
                if w.h[i].k < 3 && w.h[i].b <= 0.0 && w.h[i].i.a {
                    w.h[i].a = (w.h[i].a + 0.02).min(1.0);
                } else if w.h[i].a > 0.0 {
                    let d = w.h[i].face * (4.0 + 7.0 * w.h[i].a);
                    let p = w.h[i].p + w.h[i].face * 0.8;
                    w.add(body(1, Shape::Tube, p.at(0.2), v(0.8, 0.34, 0.8), SEATS[i]).o(i).v(d));
                    (w.h[i].a, w.h[i].b) = (0.0, 40.0);
                    w.h[i].k += 1;
                }
                w.h[i].tag = "●".repeat((w.h[i].a * 10.0) as usize);
            }
            for n in 0..w.things.len() {
                if w.things[n].k != 1 { continue }
                let l = w.things[n].v.len();
                w.things[n].v = if l < 0.12 { O } else { w.things[n].v.unit() * (l - 3.6 * DT) };
                let p = w.things[n].p;
                w.things[n].gone = p.x.abs() > 5.0 || p.z < -9.2;
                for m in n + 1..w.things.len() {
                    let q = (w.things[m].p - p).flat();
                    if w.things[m].k == 1 && q.len() < 0.8 {
                        let u = q.unit();
                        let k = (w.things[n].v - w.things[m].v).dot(u);
                        w.things[m].p += u * (0.8 - q.len());
                        if k > 0.0 {
                            w.things[n].v -= u * (k * 0.95);
                            w.things[m].v += u * (k * 0.95);
                        }
                    }
                }
            }
            for i in 0..w.n() {
                w.h[i].score = w.of(1).filter(|t| t.o == i).map(|t| { let r = (t.p - v(0.0, 0.0, -5.0)).flat().len(); if r < 0.4 { 10 } else if r < 1.1 { 5 } else if r < 1.9 { 3 } else if r < 2.8 { 1 } else { 0 } }).sum();
            }
            if w.h.iter().all(|h| h.k >= 3) && w.of(1).all(|t| t.v == O) && w.t > 60 { w.stop = true }
        },
        bot: |w, i| {
            if w.h[i].b > -6.0 && w.h[i].a == 0.0 {
                // What it wants: direction and strength.
                let e = 1.0 - w.h[i].skill;
                w.h[i].aim = v(-w.h[i].p.x / 10.6 + w.both(0.12 * e), 0.62 + w.both(0.16 * e + 0.02), 0.0);
                w.h[i].wait = 15 + w.pick(40) as i32;
            }
            let e = w.h[i].aim.x - w.h[i].c;
            if e.abs() > 0.02 { return (v(e.signum(), 0.0, 0.0), false) }
            (O, w.h[i].k < 3 && w.h[i].wait <= 0 && w.h[i].a < w.h[i].aim.y)
        },
    },
    Mini {
        id: "tug", name: "Tug of war", about: "Two teams, one rope", how: "Press the button as fast as you can. Pull the red knot to your side.", goal: Most, secs: 45,
        start: |w| {
            (w.floor, w.push, w.theme) = (Floor::Rect(8.0, 2.4), false, 0);
            w.view(v(0.0, 0.6, 0.0), v(8.0, 1.0, 2.6), 0.45);
            for i in 0..w.n() {
                let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                // Many stand closer, on both sides of the rope.
                let gap = 1.4f32.min(4.9 / (w.n() / 2) as f32);
                w.h[i].p = v(s * (2.6 + (i / 2) as f32 * gap), 0.0, if w.n() > 6 && i / 2 % 2 == 1 { -0.35 } else { 0.25 });
                w.h[i].face = v(-s, 0.0, 0.0);
            }
            w.add(body(1, Shape::Ball, v(0.0, 0.75, 0.0), v(0.5, 0.5, 0.5), RED));
            w.add(cube(2, v(0.0, 0.7, 0.0), v(13.0, 0.1, 0.1), WOOD));
            [-1.5, 1.5].into_iter().for_each(|x| w.add(cube(5, v(x, 0.02, 0.0), v(0.15, 0.05, 4.6), WHITE)));
        },
        tick: |w| {
            for i in w.live() {
                if w.hit(i) {
                    // A team pulls as strongly as its members do on average.
                    let k = 0.72 / w.h.iter().enumerate().filter(|(j, _)| j % 2 == i % 2).count().max(3) as f32;
                    w.s[1] += if i % 2 == 0 { -k } else { k };
                    w.h[i].k += 1;
                }
            }
            w.s[1] *= 0.94;
            let was = w.s[0];
            w.s[0] += w.s[1] * DT;
            let d = w.s[0] - was;
            let x = w.s[0];
            w.h.iter_mut().for_each(|h| h.p.x += d);
            w.things.iter_mut().filter(|t| t.k < 3).for_each(|t| t.p.x = x);
            if x.abs() > 1.5 || w.t >= w.mini.secs * HZ - 1 {
                let team = (x > 0.0) as usize;
                (0..w.n()).filter(|i| i % 2 == team).for_each(|i| w.score(i, 1));
                w.stop = true;
            }
        },
        bot: |w, i| (O, w.mash(i, 5.6)),
    },
    Mini {
        id: "odd", name: "Odd one out", about: "One is different", how: "Run to the one that is not like the others and press the button.", goal: Most, secs: 60,
        start: |w| {
            (w.floor, w.fence, w.theme, w.look) = (Floor::Rect(7.0, 5.5), Some((6.7, 5.2)), 3, Body::Hero);
            w.ring(if w.n() > 6 { 3.4 } else { 1.0 });
            w.speed = 5.5;
        },
        tick: |w| {
            if w.of(1).count() == 0 {
                w.s[0] -= 1.0;
                if w.s[0] <= 0.0 {
                    let odd = w.pick(20);
                    let r = w.s[1] as i32;
                    let kind = w.pick(3);
                    let c = [BLUE, GREEN, RED, VIOLET][w.pick(4)];
                    for k in 0..20 {
                        let p = v((k % 5) as f32 * 2.8 - 5.6, 0.55, (k / 5) as f32 * 2.9 - 4.35);
                        let other = k == odd;
                        // Smaller differences later.
                        let less = 0.7 + 0.035 * r as f32;
                        let mut t = body(1, Shape::Cube, p, v(1.0, 1.0, 1.0), c).n(other as i32);
                        match kind {
                            0 if other => t.c = c.gamma_multiply(less).to_opaque(),
                            1 if other => t.d = v(less, less, less),
                            2 => t.s = if other { Shape::Hex } else { Shape::Tube },
                            _ => {}
                        }
                        w.add(t);
                    }
                    w.s[2] = w.t as f32;
                }
            }
            w.walk();
            for i in w.live() {
                if !w.hit(i) { continue }
                let p = w.h[i].p;
                if let Some(t) = w.thing(1, p).filter(|t| (t.p - p).flat().len() < 1.35).cloned() {
                    if t.n == 1 {
                        w.score(i, 1);
                        w.burst(t.p, GOLD);
                        w.things.clear();
                        w.s[1] += 1.0;
                        w.s[0] = 25.0;
                        if w.s[1] >= 8.0 { w.stop = true }
                        break;
                    }
                    w.stun(i, 40);
                    w.burst(p, COAL);
                }
            }
        },
        bot: |w, i| {
            let seen = (w.t as f32 - w.s[2]) > 24.0 + 90.0 * (1.0 - w.h[i].skill) + (i % 6 * 7) as f32;
            let Some(t) = w.of(1).find(|t| t.n == 1).cloned() else { return (w.to(i, O), false) };
            if !seen { return (w.stroll(i, 3.0) * 0.5, false) }
            let near = (t.p - w.h[i].p).flat().len() < 1.1;
            (w.to(i, t.p), near && w.chance(0.25))
        },
    },
];

/// Ten pins at the end of a lane.
fn pins(w: &mut W, i: usize) {
    let x = w.h[i].p.x;
    for r in 0..4 {
        for k in 0..=r {
            w.add(body(2, Shape::Tube, v(x + (k as f32 - r as f32 / 2.0) * 0.44, 0.35, -8.6 - 0.4 * r as f32), v(0.22, 0.7, 0.22), WHITE).o(i));
        }
    }
}
