//! Games where you have to stay in.

use super::math::*;
use super::render::Shape;
use super::world::{Body, DT, Floor, Goal::Last, HZ, Mini, W, ball, body, cube};
use crate::theme::*;

/// Moves of a bomb game that a robot must not make: where it will burn soon.
fn danger(w: &W) -> Vec<bool> {
    let mut bad = vec![false; w.grid.len()];
    for b in w.of(1) {
        if let Some(c) = w.cell(b.p) {
            blast(w, c, b.n).into_iter().for_each(|c| bad[c] = true);
        }
    }
    for f in w.of(2) {
        if let Some(c) = w.cell(f.p) {
            bad[c] = true;
        }
    }
    bad
}
fn blast(w: &W, c: usize, far: i32) -> Vec<usize> {
    let mut all = vec![c];
    let (x, z) = ((c % w.gw) as i32, (c / w.gw) as i32);
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for k in 1..=far {
            let (a, b) = (x + dx * k, z + dz * k);
            if a < 0 || b < 0 || a >= w.gw as i32 || b >= w.gh as i32 {
                break;
            }
            let c = a as usize + b as usize * w.gw;
            if w.grid[c] == 2 {
                break;
            }
            all.push(c);
            if w.grid[c] == 1 {
                break;
            }
        }
    }
    all
}
/// Balls that are thrown at others. Returns who was hit by whom.
fn shots(w: &mut W, k: i32) -> Vec<(usize, usize, V3)> {
    let mut hits = vec![];
    for n in 0..w.things.len() {
        let t = w.things[n].clone();
        if t.k != k || t.gone {
            continue;
        }
        for i in w.live() {
            if i != t.o && (w.h[i].p + v(0.0, 0.6, 0.0) - t.p).len() < 0.45 + t.d.x / 2.0 {
                w.things[n].gone = true;
                w.burst(t.p, t.c);
                hits.push((i, t.o, t.v.flat().unit()));
                break;
            }
        }
    }
    hits
}

pub const ALL: [Mini; 23] = [
    Mini {
        id: "bumpers", name: "Ball bash", about: "Bump the others off", how: "Roll into the others and push them off the edge.", goal: Last, secs: 75,
        start: |w| {
            (w.look, w.r, w.grip, w.speed, w.bounce, w.theme) = (Body::OnBall, 0.8, 0.04, 8.0, 1.1, 4);
            let k = w.big();
            w.floor = Floor::Disc(7.0 * k);
            w.view(v(0.0, 0.0, 0.4), v(7.4 * k, 1.0, 7.0 * k), 0.9);
            w.ring(4.5 * k);
        },
        tick: |w| {
            w.floor = Floor::Disc((7.0 - w.secs() * 0.07) * w.big());
            w.walk();
        },
        bot: |w, i| (w.charge(i, 6.0 * w.big()), false),
    },
    Mini {
        id: "sumo", name: "Ice sumo", about: "Slippery, and it melts", how: "Button: a dash forwards. Push the others into the water.", goal: Last, secs: 75,
        start: |w| (w.floor, w.grip, w.bounce, w.theme) = (Floor::Rect(6.0, 6.0), 0.05, 0.9, 1),
        tick: |w| {
            let k = 6.0 - w.secs() * 0.05;
            w.floor = Floor::Rect(k, k);
            w.dash(8.5);
            w.walk();
        },
        bot: |w, i| {
            let d = w.charge(i, 5.0);
            let go = w.near(i).is_some_and(|j| (w.h[j].p - w.h[i].p).len() < 2.6) && w.h[i].p.flat().len() < 3.6;
            (d, go && w.chance(0.12))
        },
    },
    Mini {
        id: "tiles", name: "Falling floor", about: "Do not stand still", how: "Tiles you step on fall. Button: jump.", goal: Last, secs: 70,
        start: |w| {
            (w.jump, w.theme) = (7.0, 3);
            if w.n() <= 6 {
                return w.tiles(10, 10, 1.4, 1);
            }
            // As many tiles for each as six have.
            let k = (w.n() as f32 / 6.0).sqrt() * 0.9;
            let side = (10.0 * k) as usize;
            w.tiles(side, side, 1.4, 1);
            w.view(v(0.0, 0.0, 0.4), v(9.0, 1.0, 7.5), 0.95);
            w.follow = v(1.0, 0.0, 1.0);
            // All over the place.
            let mut starts: Vec<usize> = (0..side * side).filter(|c| c % side % 2 == 1 && c / side % 2 == 1).collect();
            w.rng.shuffle(&mut starts);
            for i in 0..w.n() {
                w.h[i].p = w.mid(starts[i % starts.len()]);
            }
        },
        tick: |w| {
            for i in w.live() {
                if w.h[i].on && let Some(c) = w.cell(w.h[i].p) && w.grid[c] == 1 {
                    w.grid[c] = 2;
                }
            }
            for c in 0..w.grid.len() {
                if w.grid[c] < 0 {
                    w.grid[c] += 1;
                    if w.grid[c] == 0 { w.grid[c] = 1 }
                } else if w.grid[c] > 1 {
                    w.grid[c] += 1;
                    if w.grid[c] > 24 {
                        // They come back, but later and later.
                        w.grid[c] = -90 - w.t / 4;
                        let p = w.mid(c);
                        w.add(cube(9, p - v(0.0, 0.3, 0.0), v(1.3, 0.5, 1.3), RED).g(20.0));
                    }
                }
            }
            w.walk();
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let at = w.cell(w.h[i].aim).map_or(-1, |c| w.grid[c]);
            if at != 1 || (w.h[i].aim - p).flat().len() < 0.5 {
                // The next tile that has others behind it; if there is none, over a hole.
                let here = w.cell(p).unwrap_or(0);
                let free = |c: usize| w.next_to(c).into_iter().filter(|n| w.grid[*n] == 1).count();
                let mut ok: Vec<usize> = w.next_to(here).into_iter().filter(|c| w.grid[*c] == 1).collect();
                ok.sort_by_key(|c| (free(*c) as i32 - 2).abs());
                let far = (0..w.grid.len()).filter(|c| w.grid[*c] == 1).min_by(|a, b| (w.mid(*a) - p).len().total_cmp(&(w.mid(*b) - p).len()));
                let k = if w.chance(w.h[i].skill) { 0 } else { w.pick(ok.len()) };
                w.h[i].aim = ok.get(k).copied().or(far).map_or(O, |c| w.mid(c));
            }
            let d = w.to(i, w.h[i].aim);
            let hole = w.ground((p + d * 0.9).at(0.0)) < -1.0;
            (d, hole && w.h[i].on)
        },
    },
    Mini {
        id: "colours", name: "Colour call", about: "Run to the colour", how: "Stand on the colour that is called. The rest falls.", goal: Last, secs: 90,
        start: |w| {
            w.tiles(6, 6, 2.0, 0);
            w.theme = 5;
            for c in 0..36 {
                w.grid[c] = 10 + w.pick(5) as i32;
            }
            w.s[0] = 1.0;
        },
        tick: |w| {
            let find = (95.0 - 9.0 * w.s[2]).max(34.0);
            let t = w.t as f32 - w.s[0];
            if t == 0.0 {
                let c = w.pick(36);
                w.s[1] = (w.grid[c] - 10) as f32;
                w.text = CALLED[w.s[1] as usize].1.into();
            } else if t == find {
                w.q = w.grid.clone();
                let call = 10 + w.s[1] as i32;
                w.grid.iter_mut().filter(|g| **g != call).for_each(|g| *g = -1);
                w.text.clear();
            } else if t == find + 40.0 {
                for c in 0..36 {
                    w.grid[c] = 10 + w.pick(5) as i32;
                }
            } else if t == find + 60.0 {
                w.s[0] = w.t as f32 + 1.0;
                w.s[2] += 1.0;
            }
            w.walk();
        },
        bot: |w, i| {
            let t = w.t as f32 - w.s[0];
            if t == 1.0 {
                w.h[i].wait = 8 + ((1.0 - w.h[i].skill) * 45.0) as i32 + w.pick(14) as i32;
            }
            if t < 0.0 || w.h[i].wait > 0 {
                return (O, false);
            }
            let (p, call) = (w.h[i].p, 10 + w.s[1] as i32);
            let c = (0..36).filter(|c| w.grid[*c] == call).min_by(|a, b| (w.mid(*a) - p).len().total_cmp(&(w.mid(*b) - p).len()));
            (c.map_or(O, |c| w.to(i, w.mid(c))), false)
        },
    },
    Mini {
        id: "sweeper", name: "Sweeping bar", about: "Jump over it, again and again", how: "Button: jump over the bar. It gets faster.", goal: Last, secs: 80,
        start: |w| {
            (w.jump, w.theme, w.floor) = (7.4, 6, Floor::Disc(6.5));
            w.s[1] = 1.1;
            for k in 0..2 {
                w.add(cube(1, v(0.0, 0.35, 0.0), v(13.0, 0.4, 0.4), if k == 0 { RED } else { GOLD }).n(k));
            }
        },
        tick: |w| {
            w.s[1] += 0.0013;
            let both = w.t > 22 * HZ;
            w.s[0] += w.s[1] * DT;
            w.s[2] -= if both { w.s[1] * 0.6 * DT } else { 0.0 };
            let (a, b) = (w.s[0], w.s[2]);
            for t in w.things.iter_mut().filter(|t| t.k == 1) {
                t.yaw = if t.n == 0 { a } else { b };
                t.p.y = if t.n == 0 || both { 0.35 } else { -30.0 };
            }
            w.walk();
            for (a, s) in [(a, w.s[1]), (b, -w.s[1] * 0.6)].into_iter().take(1 + both as usize) {
                let d = dir(-a);
                for i in w.live() {
                    let p = w.h[i].p;
                    if p.y < 0.5 && p.y > -0.5 && (p.x * d.z - p.z * d.x).abs() < 0.45 && w.h[i].stun < 0 {
                        let side = if s > 0.0 { v(p.z, 0.0, -p.x) } else { v(-p.z, 0.0, p.x) };
                        w.knock(i, side.unit() * 7.0 + p.flat().unit() * 9.0 + v(0.0, 4.0, 0.0));
                        w.stun(i, 25);
                    }
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let mut soon = false;
            for (a, s, on) in [(w.s[0], w.s[1], true), (w.s[2], -w.s[1] * 0.6, w.t > 22 * HZ)] {
                let d = dir(-(a + s * 0.2));
                soon |= on && (p.x * d.z - p.z * d.x).abs() < 0.5;
            }
            let miss = 0.05 * (1.0 - w.h[i].skill);
            let jump = soon && !w.chance(miss + 0.35);
            (if p.flat().len() > 3.5 { w.to(i, O) } else { O }, jump)
        },
    },
    Mini {
        id: "rope", name: "Jump rope", about: "All together over the rope", how: "Button: jump. The rope changes its speed.", goal: Last, secs: 80,
        start: |w| {
            w.crowd(0.0, 1.4, 4.2, 0.6);
            let back = w.h.iter().map(|h| h.p.z).fold(0.0, f32::max) / 2.0;
            w.h.iter_mut().for_each(|h| h.p.z -= back);
            (w.jump, w.floor, w.push, w.theme, w.gravity) = (6.6, Floor::Rect(6.5, 2.0), false, 0, 22.0);
            w.view(v(0.0, 1.6, 0.0), v(6.8, 2.2, 1.5), 0.35);
            w.s[1] = 3.2;
            (0..25).for_each(|k| w.add(ball(1, O, 0.13, RED).n(k)));
        },
        tick: |w| {
            let was = w.s[0];
            w.s[0] += w.s[1] * DT;
            if (was / TAU).floor() != (w.s[0] / TAU).floor() {
                let r = w.both(0.5);
                w.s[1] = (3.2 + w.secs() * 0.085 + r).min(8.6);
            }
            // At a whole turn the rope is at the bottom.
            let a = w.s[0];
            for t in w.things.iter_mut().filter(|t| t.k == 1) {
                let x = (t.n as f32 - 12.0) / 12.0;
                let r = 2.6 * (1.0 - x * x) + 0.05;
                t.p = v(x * 6.0, 2.65 - cos(a) * r, sin(a) * r);
            }
            for h in &mut w.h {
                h.i.d = O;
            }
            w.walk();
            if (was / TAU).floor() != (w.s[0] / TAU).floor() {
                for i in w.live() {
                    if w.h[i].p.y < 0.25 {
                        w.out(i);
                    }
                }
            }
        },
        bot: |w, i| {
            let left = (1.0 - (w.s[0] / TAU - (w.s[0] / TAU).floor())) * TAU / w.s[1];
            if left > 0.75 * TAU / w.s[1] {
                let slip = (0.12 + 0.24 * (1.0 - w.h[i].skill)) * (0.7 + w.secs() / 50.0);
                w.h[i].b = 0.3 + w.both(slip);
            }
            (O, left < w.h[i].b)
        },
    },
    Mini {
        id: "meteors", name: "Meteor shower", about: "Look where the shadows are", how: "Stay out of the red circles. More and more fall.", goal: Last, secs: 70,
        start: |w| (w.floor, w.theme, w.fence) = (Floor::Rect(6.5, 6.0), 2, Some((6.3, 5.8))),
        tick: |w| {
            if w.t % w.often((14 - w.t / 110).max(3)) == 0 {
                let l = w.live();
                let k = w.pick(l.len());
                let near = w.chance(0.35);
                let p = if near { w.h[l[k]].p.at(0.0) } else { v(w.both(6.0), 0.0, w.both(5.5)) };
                let big = 1.1 + w.rnd() * 0.9;
                w.add(ball(1, p.at(14.0), big * 0.6, ORANGE).v(v(0.0, -11.0, 0.0)).a(big));
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.p.y < 0.3 {
                    w.things[n].gone = true;
                    w.burst(t.p, ORANGE);
                    for i in w.live() {
                        if (w.h[i].p - t.p).flat().len() < t.a {
                            w.out(i);
                        }
                    }
                }
            }
            w.walk();
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let sight = 2.0 + 5.0 * w.h[i].skill;
            let mut d = O;
            for t in w.of(1).filter(|t| t.p.y < sight) {
                let q = (p - t.p).flat();
                if q.len() < t.a + 0.7 {
                    d += if q.len() < 0.05 { dir(i as f32) } else { q.unit() };
                }
            }
            (if d.len() < 0.01 { w.to(i, p * 0.6) * if p.len() > 3.0 { 1.0 } else { 0.0 } } else { (d.unit() - p * 0.06).unit() }, false)
        },
    },
    Mini {
        id: "cannons", name: "Cannon alley", about: "Shots from all sides", how: "Button: jump. Do not get hit.", goal: Last, secs: 70,
        start: |w| (w.floor, w.jump, w.theme, w.fence) = (Floor::Rect(6.5, 5.0), 7.0, 7, Some((6.3, 4.8))),
        tick: |w| {
            if w.t % (24 - w.t / 90).max(6) == 0 {
                let (k, a) = (w.pick(4), w.both(4.5));
                let s = 6.0 + w.secs() * 0.09;
                let (p, d) = [(v(-9.0, 0.6, a), v(s, 0.0, 0.0)), (v(9.0, 0.6, a), v(-s, 0.0, 0.0)), (v(a * 1.3, 0.6, -8.0), v(0.0, 0.0, s)), (v(a * 1.3, 0.6, 8.0), v(0.0, 0.0, -s))][k];
                w.add(ball(1, p, 0.55, COAL).v(d));
            }
            w.things.retain(|t| t.p.x.abs() < 10.0 && t.p.z.abs() < 9.0);
            w.walk();
            for (i, ..) in shots(w, 1) {
                w.out(i);
            }
        },
        bot: |w, i| {
            let r = 1.6 + w.h[i].skill * 1.2;
            let d = w.dodge(i, 1, r);
            let p = w.h[i].p;
            let close = w.of(1).any(|t| (t.p + t.v * 0.22 - p).flat().len() < 0.9);
            (d, close && w.chance(0.3 + 0.4 * w.h[i].skill))
        },
    },
    Mini {
        id: "hotbomb", name: "Pass the bomb", about: "Give it to somebody else", how: "Touch somebody to pass the bomb on, before it goes off.", goal: Last, secs: 90,
        start: |w| {
            (w.floor, w.theme, w.fence) = (Floor::Rect(6.5, 5.5), 6, Some((6.3, 5.3)));
            w.s = [0.0; 8];
            w.s[0] = w.pick(w.n()) as f32;
            w.s[1] = 260.0;
            w.add(ball(1, O, 0.42, COAL));
        },
        tick: |w| {
            let have = w.s[0] as usize;
            w.s[1] -= 1.0;
            w.s[2] -= 1.0;
            for i in w.live() {
                w.h[i].i.d = w.h[i].i.d * if i == have { 1.18 } else { 1.0 };
            }
            w.walk();
            if w.s[2] <= 0.0 && let Some(j) = w.near(have) && (w.h[j].p - w.h[have].p).len() < 1.15 {
                (w.s[0], w.s[2]) = (j as f32, 14.0);
                w.stun(j, 7);
            }
            if w.s[1] <= 0.0 {
                let have = w.s[0] as usize;
                w.out(have);
                w.burst(w.h[have].p, ORANGE);
                // Among many, it takes those next to it along, and the next one burns faster.
                let near: Vec<usize> = w.live().into_iter().filter(|i| w.n() > 6 && (w.h[*i].p - w.h[have].p).len() < 1.6).collect();
                near.into_iter().take(w.live().len().saturating_sub(1).min(3)).for_each(|i| w.out(i));
                let l = w.live();
                let k = w.pick(l.len());
                w.s[0] = l.get(k).map_or(0.0, |i| *i as f32);
                w.s[1] = (170.0 + w.rnd() * 60.0) * (6.0 / l.len().max(1) as f32).clamp(0.45, 1.0);
                w.stun(w.s[0] as usize, 12);
            }
            let (p, hot) = (w.h[w.s[0] as usize].p, w.s[1] < 75.0 && w.t / 4 % 2 == 0);
            let b = &mut w.things[0];
            (b.p, b.c) = (p + v(0.0, 1.85, 0.0), if hot { RED } else { COAL });
        },
        bot: |w, i| {
            let have = w.s[0] as usize;
            if i == have {
                return (w.near(i).map_or(O, |j| w.to(i, w.h[j].p + w.h[j].v * 0.15)), false);
            }
            let p = w.h[i].p;
            let d = (p - w.h[have].p).flat();
            let away = if d.len() < 2.5 + 2.0 * w.h[i].skill { (d.unit() - v(p.x / 6.0, 0.0, p.z / 5.0) * 0.9).unit() } else { w.stroll(i, 4.5) * 0.6 };
            (away, false)
        },
    },
    Mini {
        id: "walls", name: "Hole in the wall", about: "Fit through the gap", how: "Run to the gap in the wall. Button: jump over low walls.", goal: Last, secs: 80,
        start: |w| {
            w.crowd(1.0, 1.3, 5.2, 0.95);
            (w.floor, w.jump, w.theme, w.speed) = (Floor::Rect(6.0, 3.2), 7.4, 5, 5.8);
            w.view(v(0.0, 1.0, -2.0), v(6.6, 1.5, 5.6), 0.7);
            w.s[0] = 20.0;
        },
        tick: |w| {
            w.s[0] -= 1.0;
            if w.s[0] <= 0.0 {
                let s = 4.8 + w.secs() * 0.14;
                w.s[0] = (110.0 - w.secs() * 1.1).max(55.0);
                let c = [RED, BLUE, VIOLET, ORANGE][w.pick(4)];
                w.s[1] += 1.0;
                if w.s[1] > 2.0 && w.chance(0.3) {
                    w.add(cube(1, v(0.0, 0.35, -12.0), v(12.0, 0.7, 0.5), GOLD).v(v(0.0, 0.0, s)).a(99.0));
                } else {
                    let (x, gap) = (w.both(4.6), (1.45 - w.secs() * 0.013).max(0.8) * w.big().sqrt());
                    for (a, b) in [(-6.0, x - gap), (x + gap, 6.0)] {
                        if b > a {
                            w.add(cube(1, v((a + b) / 2.0, 1.2, -12.0), v(b - a, 2.4, 0.5), c).v(v(0.0, 0.0, s)).a(x));
                        }
                    }
                }
            }
            w.walk();
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.p.z > 9.0 {
                    w.things[n].gone = true;
                }
                for i in w.live() {
                    let p = w.h[i].p;
                    if (p.x - t.p.x).abs() < t.d.x / 2.0 + 0.3 && (p.z - t.p.z).abs() < 0.65 && p.y < t.d.y - 0.1 {
                        w.h[i].p.z = t.p.z + 0.66;
                        w.h[i].v.z = t.v.z;
                    }
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let Some(t) = w.of(1).filter(|t| t.p.z < p.z + 0.4).max_by(|a, b| a.p.z.total_cmp(&b.p.z)).cloned() else { return (w.to(i, v(p.x * 0.6, 0.0, 0.5)), false) };
            if t.a > 90.0 {
                let due = (p.z - t.p.z) / t.v.z;
                return (w.to(i, v(p.x, 0.0, 0.0)), due < 0.24 && !w.chance(0.25));
            }
            let off = ((i as f32 * 1.7) % 1.0 - 0.5) * 0.9 + (1.2 - w.h[i].skill) * w.both(2.0);
            (if t.p.z > -11.0 + 5.0 * (1.0 - w.h[i].skill) { w.to(i, v(t.a + off, 0.0, 0.6)) } else { O }, false)
        },
    },
    Mini {
        id: "tilt", name: "Tipping plate", about: "Everybody's weight counts", how: "The plate tips where the weight is. Do not slide off.", goal: Last, secs: 75,
        start: |w| {
            (w.floor, w.theme, w.grip) = (Floor::Disc(6.0), 3, 0.12);
            w.view(v(0.0, 0.0, 0.3), v(6.8, 1.8, 6.4), 0.75);
        },
        tick: |w| {
            if w.t % w.often((150 - w.t / 20).max(60)) == 0 {
                let d = dir(w.rnd() * TAU) * 3.5;
                w.add(ball(1, d.at(10.0), 0.8, STONE).g(20.0).a(5.0));
            }
            let mut pull = O;
            w.live().iter().for_each(|i| pull += w.h[*i].p.flat());
            w.of(1).filter(|t| t.p.y < 1.0).for_each(|t| pull += t.p.flat() * t.a);
            let k = 0.004 + w.secs() * 0.00006;
            w.s[0] += (pull.x * k - w.s[0]) * 0.06;
            w.s[1] += (pull.z * k - w.s[1]) * 0.06;
            let slide = v(w.s[0], 0.0, w.s[1]) * 34.0;
            for h in &mut w.h {
                h.v += slide * DT;
            }
            for t in w.things.iter_mut() {
                if t.p.y < 0.9 && t.p.flat().len() < 6.0 {
                    (t.p.y, t.v.y) = (0.8, 0.0);
                    t.v += slide * DT * 0.6;
                }
            }
            for i in w.live() {
                let p = w.h[i].p;
                if let Some(t) = w.get(1, |t| (t.p - p).flat().len() < 1.25 && t.p.y < 1.8) {
                    w.h[i].v += (p - t.p).flat().unit() * 1.5;
                }
            }
            w.walk();
        },
        bot: |w, i| {
            let up = -v(w.s[0], 0.0, w.s[1]);
            let p = w.h[i].p;
            let k = w.h[i].skill;
            let away = w.dodge(i, 1, 2.0);
            // Good ones feel at once which way it tips; the others are a little wrong.
            let wrong = dir(w.t as f32 * 0.05 + i as f32 * 2.0) * ((1.0 - k) * 0.35);
            // A little uphill of the middle, and there in time not to slide past it.
            let calm = (up.unit() * (up.len() * 25.0).min(2.2) - p - w.h[i].v * 0.35) * 0.5;
            ((up * (7.0 * (1.0 - k)) + calm * k - p * 0.08 + away * (0.4 + k) + wrong).unit() * if p.len() < 1.0 && up.len() < 0.05 { 0.0 } else { 1.0 }, false)
        },
    },
    Mini {
        id: "lava", name: "Rising lava", about: "Up, as high as you can", how: "Climb with the button. The high places sink again.", goal: Last, secs: 80,
        start: |w| {
            w.tiles(8, 8, 1.6, 0);
            w.tall = |g| g as f32 * 0.7;
            (w.theme, w.jump) = (2, 7.2);
            for c in 0..64 {
                let m = w.mid(c);
                w.grid[c] = ((w.rnd() * 3.0) as i32 + (4.0 - m.len() * 0.55).max(0.0) as i32).min(6);
            }
            w.view(v(0.0, 2.2, 0.0), v(6.6, 2.4, 6.0), 0.85);
            for i in 0..w.n() {
                let c = w.cell(w.h[i].p).unwrap_or(0);
                w.grid[c] = 1;
                w.h[i].p = w.mid(c).at(0.7);
            }
            w.s[0] = -0.6;
            w.add(cube(1, v(0.0, -1.0, 0.0), v(60.0, 1.0, 60.0), LAVA));
        },
        tick: |w| {
            w.s[0] += (0.045 + w.secs() * 0.0012) * DT * 1.9;
            let l = w.s[0];
            w.things[0].p.y = l - 0.5;
            if w.t % 45 == 0 {
                // The highest ones sink, and others come up.
                let top = *w.grid.iter().max().unwrap_or(&0);
                let high: Vec<usize> = (0..64).filter(|c| w.grid[*c] == top).collect();
                let k = w.pick(high.len());
                w.grid[high[k]] -= 3;
                let c = w.pick(64);
                w.grid[c] = (w.grid[c] + 2).min(9);
            }
            w.walk();
            for i in w.live() {
                if w.h[i].p.y < l - 0.1 {
                    w.out(i);
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let Some(c) = w.cell(p) else { return (w.to(i, O), true) };
            let y = w.grid[c];
            let best = w.next_to(c).into_iter().filter(|n| w.grid[*n] <= y + 1).max_by_key(|n| w.grid[*n]);
            if w.h[i].wait <= 0 {
                w.h[i].wait = 10 + ((1.0 - w.h[i].skill) * 40.0) as i32;
                w.h[i].aim = best.filter(|b| w.grid[*b] > y || w.chance(0.25)).map_or(w.mid(c), |b| w.mid(b));
            }
            let up = w.cell(w.h[i].aim).is_some_and(|a| w.grid[a] > y);
            (w.to(i, w.h[i].aim), up)
        },
    },
    Mini {
        id: "bull", name: "Angry bull", about: "It looks at you, then it runs", how: "Step aside when the bull charges. Later there are two.", goal: Last, secs: 75,
        start: |w| {
            (w.floor, w.theme, w.fence) = (Floor::Disc(7.0), 4, None);
            w.add(body(1, Shape::Cube, v(0.0, 0.6, 0.0), v(1.2, 1.2, 1.9), WOOD));
            if w.n() > 12 {
                w.add(body(1, Shape::Cube, v(0.0, 0.6, 2.5), v(1.2, 1.2, 1.9), STONE));
            }
        },
        tick: |w| {
            if w.t == 24 * HZ {
                w.add(body(1, Shape::Cube, v(0.0, 0.6, 0.0), v(1.2, 1.2, 1.9), COAL));
            }
            for n in 0..w.things.len() {
                let mut b = w.things[n].clone();
                let live = w.live();
                if b.n <= 0 {
                    // Aims at somebody.
                    let k = w.pick(live.len());
                    b.o = live[k];
                    b.n = (48 - w.t / 60).max(24);
                    b.v = O;
                }
                b.n -= 1;
                if b.n > 0 && b.v == O {
                    b.a = 0.0;
                    let d = (w.h[b.o].p - b.p).flat().unit();
                    if b.n > 7 {
                        b.yaw = 0.0;
                        w.h[b.o].tag = "!".into();
                        w.s[2 + n * 2] = d.x;
                        w.s[3 + n * 2] = d.z;
                    }
                } else if b.v == O {
                    w.h[b.o].tag.clear();
                    b.v = v(w.s[2 + n * 2], 0.0, w.s[3 + n * 2]) * (10.0 + w.secs() * 0.09);
                    b.n = 999;
                } else if (b.p + b.v * DT).flat().len() > 6.4 {
                    b.v = O;
                    b.n = 0;
                }
                for i in live {
                    if (w.h[i].p - b.p).flat().len() < 1.25 {
                        if b.v == O {
                            let d = (w.h[i].p - b.p).flat().unit();
                            w.h[i].v += d * 2.0;
                        } else {
                            w.out(i);
                        }
                    }
                }
                w.things[n] = b;
            }
            w.walk();
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let r = 2.4 + 2.2 * w.h[i].skill;
            let mut d = w.dodge(i, 1, r);
            // The place it aims at.
            for n in 0..w.things.len() {
                let b = &w.things[n];
                if b.o == i && b.v == O && b.n < 8 + (10.0 * w.h[i].skill) as i32 {
                    let f = v(w.s[2 + n * 2], 0.0, w.s[3 + n * 2]);
                    d = f.side() * if f.side().dot(p) > 0.0 { -1.0 } else { 1.0 };
                }
            }
            (if p.len() > 6.2 { (d - p.unit()).unit() } else { d }, false)
        },
    },
    Mini {
        id: "chairs", name: "Falling chairs", about: "One chair too few", how: "When the music stops, chairs land. Get to one first.", goal: Last, secs: 100,
        start: |w| {
            (w.floor, w.theme, w.fence) = (Floor::Rect(6.5, 5.5), 7, Some((6.3, 5.3)));
            w.s[0] = 70.0;
        },
        tick: |w| {
            w.s[0] -= 1.0;
            if w.s[0] <= 0.0 && w.s[1] == 0.0 {
                w.s[1] = 1.0;
                w.text = "SIT!".into();
                let live = w.live().len();
                for _ in 0..if live > 7 { live * 2 / 3 } else { live - 1 } {
                    let p = v(w.both(5.5), 7.0, w.both(4.5));
                    w.add(cube(1, p, v(0.9, 0.5, 0.9), GOLD).v(v(0.0, -14.0, 0.0)));
                }
            }
            for n in 0..w.things.len() {
                if w.things[n].p.y < 0.25 {
                    (w.things[n].p.y, w.things[n].v) = (0.25, O);
                }
            }
            w.walk();
            if w.s[1] == 1.0 {
                for i in w.live() {
                    let p = w.h[i].p;
                    if w.h[i].k == 0 && let Some(t) = w.things.iter_mut().find(|t| t.o == 99 && t.p.y < 0.4 && (t.p - p).flat().len() < 0.75) {
                        t.o = i;
                        w.h[i].k = 1;
                    }
                    if w.h[i].k == 1 && let Some(t) = w.things.iter().find(|t| t.o == i) {
                        (w.h[i].p, w.h[i].v) = (t.p.at(0.5), O);
                    }
                }
                if w.things.iter().all(|t| t.o != 99) {
                    let late: Vec<usize> = w.live().into_iter().filter(|i| w.h[*i].k == 0).collect();
                    for i in late {
                        w.out(i);
                    }
                    w.s[1] = 0.0;
                    w.s[0] = 60.0 + w.rnd() * 90.0;
                    w.things.clear();
                    w.text = "♪ ♪ ♪".into();
                    w.h.iter_mut().for_each(|h| (h.k, h.p.y) = (0, 0.0));
                }
            }
        },
        bot: |w, i| {
            if w.s[1] == 0.0 {
                w.h[i].k = 0;
                w.h[i].a = 4.0 + (1.0 - w.h[i].skill) * 16.0;
                return (w.stroll(i, 4.5) * 0.7, false);
            }
            w.h[i].a -= 1.0;
            let p = w.h[i].p;
            let t = w.of(1).filter(|t| t.o == 99).min_by(|a, b| (a.p - p).flat().len().total_cmp(&(b.p - p).flat().len()));
            (t.filter(|_| w.h[i].a < 0.0).map_or(O, |t| w.to(i, t.p)), false)
        },
    },
    Mini {
        id: "ghosts", name: "Ghost tag", about: "Whoever is caught joins the ghosts", how: "Run from the ghosts. Ghosts are a little faster.", goal: Last, secs: 60,
        start: |w| {
            w.tiles(13, 11, 1.1, 0);
            w.tall = |g| g as f32 * 1.1;
            for (x, z) in [(3, 2), (4, 2), (9, 2), (9, 3), (3, 8), (3, 7), (9, 8), (8, 8), (6, 5)] {
                w.grid[x + z * 13] = 1;
            }
            (w.theme, w.fence, w.push) = (3, Some((6.7, 5.6)), false);
            w.s[0] = -1.0;
            w.add(ball(1, v(0.0, 0.8, 2.0), 0.55, WHITE));
        },
        tick: |w| {
            w.walk();
            let speed = 3.9 + w.secs() * 0.045;
            // Each ghost hunts the nearest one; ghosts of players hunt by themselves too.
            for n in 0..w.things.len() {
                let mut t = w.things[n].clone();
                let near = w.live().into_iter().min_by(|a, b| (w.h[*a].p - t.p).len().total_cmp(&(w.h[*b].p - t.p).len()));
                if let Some(i) = near {
                    let me = t.o;
                    let own = me < 90 && !w.h[me].bot && w.h[me].i.d != O;
                    let mut d = if own { w.h[me].i.d } else { (w.h[i].p - t.p).flat().unit() };
                    for o in w.of(1).filter(|o| o.id != t.id) {
                        let q = (t.p - o.p).flat();
                        if q.len() < 1.6 {
                            d += q.unit() * 0.7;
                        }
                    }
                    t.v = t.v.mix(d.unit() * if own { speed + 0.7 } else { speed }, 0.12);
                    if w.t > 20 && (w.h[i].p - t.p).flat().len() < 0.85 {
                        w.out(i);
                        w.add(ball(1, w.h[i].p.at(0.8), 0.5, SEATS[i]).o(i));
                    }
                }
                (t.p.x, t.p.z) = (t.p.x.clamp(-6.8, 6.8), t.p.z.clamp(-5.7, 5.7));
                (w.things[n].p, w.things[n].v) = (t.p, t.v);
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let mut d = -v(p.x * p.x.abs() / 34.0, 0.0, p.z * p.z.abs() / 22.0) * 0.9;
            for t in w.of(1) {
                let q = (p - t.p).flat();
                d += q.unit() * (2.5 / (q.len() + 0.3)) * (0.5 + w.h[i].skill);
            }
            (d.unit(), false)
        },
    },
    Mini {
        id: "lasers", name: "Laser grid", about: "Thin beams get thick", how: "Leave the lines before the beams fire.", goal: Last, secs: 70,
        start: |w| (w.floor, w.theme, w.fence) = (Floor::Rect(6.0, 6.0), 3, Some((5.8, 5.8))),
        tick: |w| {
            if w.t % (62 - w.t / 45).max(26) == 1 {
                for _ in 0..(2 + w.t / 350).min(6) {
                    let (x, along) = ((w.pick(8) as f32 - 3.5) * 1.5, w.chance(0.5));
                    let warn = (40 - w.t / 100).max(24);
                    w.add(cube(1, if along { v(0.0, 0.4, x) } else { v(x, 0.4, 0.0) }, O, RED).n(along as i32).a(warn as f32));
                }
            }
            w.walk();
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                let fire = t.age as f32 >= t.a;
                let k = if fire { 1.25 } else { 0.1 };
                w.things[n].d = if t.n == 1 { v(13.0, if fire { 0.8 } else { 0.1 }, k) } else { v(k, if fire { 0.8 } else { 0.1 }, 13.0) };
                w.things[n].c = if fire { WHITE } else { RED };
                w.things[n].gone = t.age as f32 > t.a + 9.0;
                for i in w.live() {
                    let q = w.h[i].p - t.p;
                    if fire && (if t.n == 1 { q.z } else { q.x }).abs() < 0.8 {
                        w.out(i);
                    }
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let mut d = O;
            let slow = 14.0 * (1.0 - w.h[i].skill);
            // A place without a line, as near as possible.
            if w.of(1).any(|t| t.age as f32 > slow) {
                let free = |q: f32, k: i32| !w.of(1).any(|t| t.n == k && (if k == 1 { t.p.z } else { t.p.x } - q).abs() < 1.1);
                let best = |at: f32, k: i32| (0..24).map(|n| (n as f32 - 11.5) * 0.47).filter(|q| free(*q, k)).min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(at);
                d = v(best(p.x, 0), 0.0, best(p.z, 1)) - p;
            }
            (if d.flat().len() < 0.25 { O } else { d.flat().unit() }, false)
        },
    },
    Mini {
        id: "log", name: "Rolling log", about: "Keep your balance on it", how: "Up and down: walk against the turning of the log.", goal: Last, secs: 75,
        start: |w| {
            w.squeeze(0.0, 1.7, 5.2);
            (w.floor, w.push, w.theme) = (Floor::None, false, 0);
            w.view(v(0.0, 0.3, 0.0), v(6.0, 2.4, 2.4), 0.55);
            w.h.iter_mut().for_each(|h| h.p.y = 1.5);
            w.add(body(1, Shape::Hex, O, v(3.0, 11.5, 3.2), WOOD));
            w.add(cube(2, v(0.0, -2.4, 0.0), v(60.0, 0.2, 60.0), WATER));
        },
        tick: |w| {
            if w.t % 70 == 1 {
                let s = if w.s[1] > 0.0 && w.chance(0.75) || w.s[1] <= 0.0 && w.chance(0.25) { -1.0 } else { 1.0 };
                w.s[1] = s * (0.7 + w.rnd() * 0.7 + w.secs() * 0.035);
            }
            w.s[0] += (w.s[1] - w.s[0]) * 0.05;
            w.s[2] += w.s[0] * DT;
            for i in w.live() {
                let h = &mut w.h[i];
                // The way around the log; far from the top it pulls down.
                h.b += ((h.i.d.z * 3.1) - h.b) * 0.25;
                h.a += (w.s[0] * 1.15 + h.b * 0.62 + h.a * 0.45) * DT * 1.35;
                h.p = v(h.p.x, cos(h.a) * 1.5, sin(h.a) * 1.5);
                if h.a.abs() > 0.95 {
                    w.out(i);
                    w.burst(w.h[i].p, WATER);
                }
            }
        },
        bot: |w, i| {
            let k = w.h[i].skill;
            let e = w.h[i].a + w.s[0] * (0.25 + 0.5 * k) + w.both(0.5 * (1.0 - k));
            (if e.abs() < 0.12 { O } else { v(0.0, 0.0, -e.signum()) }, false)
        },
    },
    Mini {
        id: "storm", name: "Storm", about: "Hold on tight", how: "Hold the button to stand firm. Your strength runs out.", goal: Last, secs: 80,
        start: |w| (w.floor, w.theme, w.grip) = (Floor::Disc(6.0), 6, 0.1),
        tick: |w| {
            if w.t % 85 == 1 {
                let d = dir(w.rnd() * TAU);
                let k = 21.0 + w.secs() * 0.8;
                (w.s[2], w.s[3]) = (d.x * k, d.z * k);
            }
            // Gusts: half of the time it is calm.
            let on = w.t % 85 > 30;
            let k = if on { 1.0 } else { 0.0 };
            w.s[0] += (w.s[2] * k - w.s[0]) * 0.12;
            w.s[1] += (w.s[3] * k - w.s[1]) * 0.12;
            let wind = v(w.s[0], 0.0, w.s[1]);
            for i in w.live() {
                let h = &mut w.h[i];
                let hold = h.i.a && h.b < 1.0;
                h.b = (h.b + if h.i.a { 0.016 } else { -0.011 }).clamp(0.0, 1.0);
                h.tag = if h.b > 0.05 { "●".repeat(((1.0 - h.b) * 6.0) as usize + 1) } else { String::new() };
                if hold {
                    (h.i.d, h.v) = (O, h.v * 0.7);
                }
                h.v += wind * DT * if hold { 0.12 } else { 0.62 };
            }
            if w.t % 2 == 0 && wind.len() > 4.0 {
                let p = v(w.both(7.0), 0.3 + w.rnd() * 2.0, w.both(7.0)) - wind.unit() * 5.0;
                w.add(cube(1, p, v(0.1, 0.1, 0.1), WHITE).v(wind * 0.9));
            }
            w.things.iter_mut().for_each(|t| t.gone = t.age > 25);
            w.walk();
        },
        bot: |w, i| {
            let (p, wind) = (w.h[i].p, v(w.s[0], 0.0, w.s[1]));
            let k = w.h[i].skill;
            let lee = -wind.unit() * (1.5 + 2.0 * k);
            let edge = (p + wind * 0.12).len() > 4.4 - k;
            (if wind.len() > 5.0 { -wind.unit() } else { w.to(i, lee) }, edge && wind.len() > 6.0 && w.h[i].b < 0.97)
        },
    },
    Mini {
        id: "snowballs", name: "Snowball fight", about: "Three hits and you are out", how: "Button: throw where you look. Hide behind the walls.", goal: Last, secs: 90,
        start: |w| {
            w.tiles(13, 11, 1.1, 0);
            w.tall = |g| g as f32;
            for (x, z) in [(3, 3), (3, 4), (9, 3), (9, 4), (3, 7), (9, 7), (6, 2), (6, 8), (6, 5)] {
                w.grid[x + z * 13] = 1;
            }
            (w.theme, w.fence) = (1, Some((6.7, 5.6)));
            w.h.iter_mut().for_each(|h| h.k = 3);
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                w.h[i].b -= 1.0;
                if w.hit(i) && w.h[i].b <= 0.0 {
                    w.h[i].b = 24.0;
                    let (p, f) = (w.h[i].p, w.h[i].face);
                    w.add(ball(1, p + f * 0.6 + v(0.0, 0.7, 0.0), 0.24, WHITE).v(f * 12.0).o(i).g(1.2));
                }
                w.h[i].tag = "●".repeat(w.h[i].k as usize);
            }
            for n in 0..w.things.len() {
                let t = &w.things[n];
                let wall = w.cell(t.p).is_none_or(|c| w.grid[c] > 0);
                w.things[n].gone |= wall || t.age > 40;
            }
            for (i, _, d) in shots(w, 1) {
                // Just hit: safe for a moment.
                if w.h[i].stun > -35 && w.t > 60 {
                    continue;
                }
                w.h[i].k -= 1;
                w.knock(i, d * 5.0);
                if w.h[i].k <= 0 {
                    w.out(i);
                }
            }
        },
        bot: |w, i| {
            let Some(j) = w.near(i) else { return (O, false) };
            let q = (w.h[j].p + w.h[j].v * 0.3 - w.h[i].p).flat();
            let d = if q.len() > 5.0 - w.h[i].skill * 2.0 { q.unit() } else { w.stroll(i, 4.5) };
            // To throw, it has to look there.
            if w.h[i].b < 0.0 && q.len() < 7.0 && w.chance(0.02 + 0.05 * w.h[i].skill) {
                w.h[i].c = 3.0;
            }
            w.h[i].c -= 1.0;
            let r = w.both(0.12 + 0.35 * (1.0 - w.h[i].skill));
            if w.h[i].c > 0.0 { ((q.unit() + q.unit().side() * r).unit(), w.h[i].c == 1.0) } else { (d, false) }
        },
    },
    Mini {
        id: "bombers", name: "Bomb maze", about: "Blow up the crates and the others", how: "Button: put down a bomb, then get around a corner. In a draw, more crates win.", goal: Last, secs: 110,
        start: |w| {
            // More starts need a larger maze: every fourth tile, both ways.
            let (cols, rows) = match w.n() { 0..=6 => (0, 0), 7..=12 => (4, 3), 13..=20 => (5, 4), 21..=30 => (6, 5), _ => (7, 5) };
            if cols == 0 { w.tiles(11, 9, 1.25, 1) } else { w.tiles(cols * 4 - 3, rows * 4 - 3, 1.25, 1) }
            w.tall = |g| g as f32 * 0.5;
            (w.theme, w.push, w.r, w.speed) = (7, false, 0.42, 4.4);
            for c in 0..w.grid.len() {
                let (x, z) = (c % w.gw, c / w.gw);
                w.grid[c] = if x % 2 == 1 && z % 2 == 1 { 2 } else { w.chance(0.6) as i32 };
            }
            let mut starts = vec![0, 98, 10, 88, 5, 93];
            if cols > 0 {
                starts = (0..cols * rows).map(|k| k % cols * 4 + k / cols * 4 * w.gw).collect();
                w.rng.shuffle(&mut starts);
                w.view(v(0.0, 0.0, 0.3), v(8.4, 0.8, 6.6), 1.0);
                w.follow = v(1.0, 0.0, 1.0);
            }
            for (i, c) in starts.into_iter().enumerate().take(w.n()) {
                w.h[i].p = w.mid(c);
                w.h[i].k = 2;
                w.grid[c] = 0;
                w.next_to(c).into_iter().for_each(|n| w.grid[n] = if w.grid[n] == 2 { 2 } else { 0 });
            }
        },
        tick: |w| {
            w.walk();
            // Later, bombs also fall from the sky.
            if w.t > 40 * HZ && w.t % w.often((40 - w.t / 100).max(6)) == 0 {
                let ok: Vec<usize> = (0..w.grid.len()).filter(|c| w.grid[*c] == 0).collect();
                let k = w.pick(ok.len());
                let m = w.mid(ok[k]);
                w.add(ball(1, m.at(0.45), 0.42, RED).n(2));
            }
            for i in w.live() {
                let c = w.cell(w.h[i].p).unwrap_or(0);
                let m = w.mid(c);
                if w.hit(i) && w.of(1).filter(|t| t.o == i).count() < 1 + (w.t > 35 * HZ) as usize && !w.of(1).any(|t| w.cell(t.p) == Some(c)) {
                    let far = w.h[i].k + w.t / (30 * HZ);
                    w.add(ball(1, m.at(0.45), 0.42, COAL).o(i).n(far));
                }
            }
            let mut off: Vec<usize> = (0..w.things.len()).filter(|n| w.things[*n].k == 1 && w.things[*n].age > 70).collect();
            while let Some(n) = off.pop() {
                if std::mem::replace(&mut w.things[n].gone, true) {
                    continue;
                }
                let c = w.cell(w.things[n].p).unwrap_or(0);
                let whose = w.things[n].o;
                for c in blast(w, c, w.things[n].n) {
                    // Crates count if the last ones go at the same moment.
                    if w.grid[c] == 1 && whose < w.n() { w.h[whose].score += 1 }
                    w.grid[c] = w.grid[c].min(0);
                    off.extend((0..w.things.len()).filter(|m| w.things[*m].k == 1 && !w.things[*m].gone && w.cell(w.things[*m].p) == Some(c)));
                    let m = w.mid(c);
                    w.add(ball(2, m.at(0.4), 0.58, ORANGE));
                }
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.k == 2 {
                    w.things[n].gone |= t.age > 10;
                    for i in w.live() {
                        if w.cell(w.h[i].p) == w.cell(t.p) {
                            w.out(i);
                        }
                    }
                } else if t.k == 1 {
                    let k = 0.75 + 0.12 * swing(t.age as f32 * 0.1);
                    w.things[n].d = v(k, k, k);
                }
            }
        },
        bot: |w, i| {
            let Some(at) = w.cell(w.h[i].p) else { return (O, false) };
            let bad = danger(w);
            let go = |w: &W, n: Option<usize>| n.map_or(w.to(i, w.mid(at)), |n| w.to(i, w.mid(n)));
            if bad[at] {
                // Slow ones look at the bomb first.
                if ((w.t + i as i32 * 13) % 30) as f32 >= 30.0 - (1.0 - w.h[i].skill) * 18.0 {
                    return (O, false);
                }
                let n = w.route(at, |c| w.grid[c] == 0, |c| !bad[c]);
                return (go(w, n), false);
            }
            // Next to a crate or a player: a bomb, if there is a way out.
            let near = w.next_to(at).iter().any(|n| w.grid[*n] == 1) || w.near(i).is_some_and(|j| (w.h[j].p - w.h[i].p).len() < 1.6);
            let mid = (w.mid(at) - w.h[i].p).flat().len() < 0.3;
            if near && mid && w.of(1).all(|t| t.o != i) && w.chance(0.1) {
                let burns = blast(w, at, w.h[i].k + w.t / (30 * HZ));
                if w.route(at, |c| w.grid[c] == 0, |c| !burns.contains(&c) && !bad[c]).is_some() {
                    return (O, true);
                }
            }
            let n = if near && w.of(1).all(|t| t.o != i) { None } else { w.route(at, |c| w.grid[c] == 0 && !bad[c], |c| c != at && (w.next_to(c).iter().any(|n| w.grid[*n] == 1) || (0..w.n()).any(|j| j != i && w.playing(j) && w.cell(w.h[j].p) == Some(c)))) };
            (go(w, n), false)
        },
    },
    Mini {
        id: "tanks", name: "Tank battle", about: "Shells bounce off the walls", how: "Button: shoot where you look. Three hits and you are out.", goal: Last, secs: 100,
        start: |w| {
            w.tiles(15, 11, 1.1, 0);
            w.tall = |g| g as f32;
            for (x, z) in [(4, 2), (4, 3), (4, 4), (10, 6), (10, 7), (10, 8), (7, 5), (7, 1), (7, 9), (2, 7), (3, 7), (11, 3), (12, 3)] {
                w.grid[x + z * 15] = 1;
            }
            (w.theme, w.fence, w.look, w.speed, w.r) = (6, Some((7.7, 5.5)), Body::Tank, 2.9, 0.6);
            w.ring(4.9);
            w.h.iter_mut().for_each(|h| (h.k, h.p.x) = (3, h.p.x * 1.35));
            w.view(v(0.0, 0.0, 0.3), v(8.4, 0.8, 6.2), 0.95);
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                w.h[i].b -= 1.0;
                if w.hit(i) && w.h[i].b <= 0.0 {
                    w.h[i].b = 40.0;
                    let (p, f) = (w.h[i].p, w.h[i].face);
                    w.add(ball(1, p + f * 1.0 + v(0.0, 0.6, 0.0), 0.18, GOLD).v(f * 8.5).o(i));
                }
                w.h[i].tag = "●".repeat(w.h[i].k as usize);
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                let wall = |x: f32, z: f32| w.cell(v(x, 0.0, z)).is_none_or(|c| w.grid[c] > 0);
                let q = t.p + t.v * DT;
                let (x, z) = (wall(q.x, t.p.z), wall(t.p.x, q.z));
                if x || z {
                    let t = &mut w.things[n];
                    // Once around the corner, a shell hits its own tank too.
                    (t.n, t.o) = (t.n + 1, 99);
                    if x { t.v.x = -t.v.x }
                    if z { t.v.z = -t.v.z }
                    t.gone |= t.n > 2;
                }
            }
            for (i, _, d) in shots(w, 1) {
                if w.h[i].stun > -40 && w.t > 60 {
                    continue;
                }
                w.h[i].k -= 1;
                w.knock(i, d * 2.0);
                if w.h[i].k <= 0 {
                    w.out(i);
                }
            }
        },
        bot: |w, i| {
            let Some(j) = w.near(i) else { return (O, false) };
            // Good ones aim at where the other one will be, and not at a wall.
            let far = (w.h[j].p - w.h[i].p).len();
            let q = (w.h[j].p + w.h[j].v * (far / 8.5 * w.h[i].skill) - w.h[i].p).flat();
            let wall = w.h[i].skill > 0.6 && (1..10).any(|k| w.cell(w.h[i].p + q * (k as f32 / 10.0)).is_some_and(|c| w.grid[c] > 0));
            if w.h[i].b < 0.0 && !wall && q.len() < 9.0 && w.chance(0.015 + 0.07 * w.h[i].skill) {
                w.h[i].c = 4.0;
            }
            w.h[i].c -= 1.0;
            if w.h[i].c > 0.0 {
                let r = w.both(0.1 + 0.3 * (1.0 - w.h[i].skill));
                return ((q.unit() + q.unit().side() * r).unit(), w.h[i].c == 1.0);
            }
            (if w.of(1).any(|t| t.o != i && (t.p - w.h[i].p).len() < 0.8 + 3.6 * w.h[i].skill) { w.dodge(i, 1, 2.0) } else { w.stroll(i, 5.0) }, false)
        },
    },
    Mini {
        id: "goals", name: "Six goals", about: "Everybody guards a goal", how: "Move along your side and keep the balls out. Three lives.", goal: Last, secs: 100,
        start: |w| {
            (w.floor, w.theme, w.push) = (Floor::Disc(7.0), 5, false);
            for i in 0..w.n() {
                // Four play on the slanted sides, so that everybody has the same way.
                let side = [1, 4, 2, 5, 0, 3][i % 6];
                w.h[i].k = side;
                w.h[i].score = 0;
                // Several share a side. Then a goal costs the one who is nearest to it.
                w.h[i].b = match w.n() { 0..=6 => 3.0, 7..=16 => 2.0, _ => 1.0 };
                w.h[i].a = [0.0, 1.3, -1.3, 2.1, -2.1, 0.6][i / 6];
                let n = dir((side as f32 + 0.5) * TAU / 6.0);
                (w.h[i].p, w.h[i].face) = (n * 5.3 + n.side() * w.h[i].a, -n);
            }
            w.s[0] = 1.0;
        },
        tick: |w| {
            let want = w.more(1 + (w.t / (14 * HZ)).min(3) as usize);
            if w.of(1).count() < want && w.t % w.often(25) == 0 {
                let d = dir(w.rnd() * TAU);
                w.add(ball(1, v(0.0, 0.4, 0.0), 0.4, WHITE).v(d * (5.0 + w.secs() * 0.05)));
            }
            let mut sides: [Vec<usize>; 6] = Default::default();
            for i in w.live() {
                let n = dir((w.h[i].k as f32 + 0.5) * TAU / 6.0);
                sides[w.h[i].k as usize].push(i);
                let along = n.side();
                w.h[i].a = (w.h[i].a + along.dot(w.h[i].i.d) * 7.0 * DT).clamp(-2.2, 2.2);
                let h = &mut w.h[i];
                (h.p, h.face) = (n * 5.3 + along * h.a, -n);
                h.tag = "●".repeat(h.b as usize);
            }
            for n in 0..w.things.len() {
                let mut t = w.things[n].clone();
                for k in 0..6 {
                    let m = dir((k as f32 + 0.5) * TAU / 6.0);
                    let far = t.p.dot(m);
                    if t.v.dot(m) <= 0.0 {
                        continue;
                    }
                    let at = t.p.dot(m.side());
                    let i = sides[k].iter().copied().filter(|i| w.playing(*i)).min_by(|a, b| (w.h[*a].a - at).abs().total_cmp(&(w.h[*b].a - at).abs())).unwrap_or(99);
                    let flip = |t: &mut super::world::Thing| t.v -= m * (2.0 * t.v.dot(m));
                    if i == 99 {
                        if far > 5.6 {
                            flip(&mut t);
                        }
                    } else if far > 4.7 && far < 5.4 && (t.p.dot(m.side()) - w.h[i].a).abs() < 0.95 {
                        flip(&mut t);
                        // Off the middle, it goes to the side.
                        let e = t.p.dot(m.side()) - w.h[i].a;
                        let s = t.v.len() + 0.25;
                        t.v = (t.v + m.side() * (e * 4.0)).unit() * s.min(12.0);
                    } else if far > 6.4 {
                        t.gone = true;
                        w.burst(t.p, SEATS[i]);
                        w.h[i].b -= 1.0;
                        if w.h[i].b <= 0.0 {
                            w.out(i);
                        }
                        break;
                    }
                }
                w.things[n] = t;
            }
        },
        bot: |w, i| {
            let m = dir((w.h[i].k as f32 + 0.5) * TAU / 6.0);
            let t = w.of(1).filter(|t| t.v.dot(m) > 0.3).max_by(|a, b| a.p.dot(m).total_cmp(&b.p.dot(m)));
            let sight = 0.5 + 3.0 * (1.0 - w.h[i].skill);
            let to = t.filter(|t| t.p.dot(m) > sight - 1.0).map_or(0.0, |t| t.p.dot(m.side()));
            let e = to - w.h[i].a;
            (if e.abs() < 0.3 { O } else { m.side() * e.signum() }, false)
        },
    },
    Mini {
        id: "plates", name: "Unlucky plate", about: "One of them falls. Which?", how: "Choose a plate before the time is up. You can fall twice, the third time you are out.", goal: Last, secs: 90,
        start: |w| {
            w.tiles(2, 2, 5.6, 0);
            w.theme = 5;
            w.grid = vec![10, 11, 12, 13];
            // A crowd would push those who are safe over the edge.
            w.push = w.n() <= 6;
            w.h.iter_mut().for_each(|h| h.k = 3);
        },
        tick: |w| {
            let long = 120;
            let t = w.t % long;
            if t == 0 && !w.q.is_empty() {
                w.grid = std::mem::take(&mut w.q);
            }
            if t < 80 {
                w.text = format!("{}", 1 + (80 - t) / HZ);
            } else if t == 80 {
                w.text.clear();
                w.q = w.grid.clone();
                // At least somebody has to stand safely.
                let mut order = [0, 1, 2, 3];
                w.rng.shuffle(&mut order);
                let live = w.live();
                let on = |w: &W, c: usize| live.iter().filter(|i| w.cell(w.h[**i].p) == Some(c)).count();
                let many = 1 + (w.t > 300) as usize;
                let mut lost = 0;
                let mut down = 0;
                for c in order {
                    if down < many && lost + on(w, c) < live.len() {
                        w.grid[c] = -1;
                        lost += on(w, c);
                        down += 1;
                    }
                }
            }
            if t > 80 {
                w.h.iter_mut().for_each(|h| h.i.d = O);
            }
            for i in w.live() {
                if w.h[i].p.y < -4.0 {
                    w.h[i].k -= 1;
                    if w.h[i].k <= 0 {
                        w.out(i);
                    } else if let Some(c) = (0..4).find(|c| w.grid[*c] >= 0) {
                        let p = w.mid(c) + v(w.both(1.5), 0.0, w.both(1.5));
                        (w.h[i].p, w.h[i].v) = (p, O);
                    }
                }
                w.h[i].tag = "●".repeat(w.h[i].k.max(0) as usize);
            }
            w.walk();
        },
        bot: |w, i| {
            if w.t % 120 == 1 || w.t == 1 {
                let c = w.pick(4);
                w.h[i].aim = w.mid(c) + v(w.both(1.8), 0.0, w.both(1.8));
                w.h[i].a = w.pick(45) as f32;
            }
            (if w.t % 120 > w.h[i].a as i32 { w.to(i, w.h[i].aim) } else { O }, false)
        },
    },
];

