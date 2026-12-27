//! Games for points, in which everybody runs around.

use super::math::*;
use super::render::Shape;
use super::world::{Body, DT, Floor, Goal::Most, HZ, Mini, W, ball, body, cube};
use crate::theme::*;
use eframe::egui::Color32;

/// A maze: 1 is wall, 0 is free. With `open`, some walls are taken out for more ways.
pub fn maze(w: &mut W, gw: usize, gh: usize, size: f32, open: f32) {
    w.tiles(gw, gh, size, 1);
    let mut way = vec![1 + gw];
    w.grid[1 + gw] = 0;
    while let Some(&c) = way.last() {
        let (x, z) = ((c % gw) as i32, (c / gw) as i32);
        let next: Vec<(i32, i32)> = [(2, 0), (-2, 0), (0, 2), (0, -2)].into_iter().filter(|(a, b)| x + a > 0 && z + b > 0 && x + a < gw as i32 - 1 && z + b < gh as i32 - 1 && w.grid[((x + a) + (z + b) * gw as i32) as usize] == 1).collect();
        if next.is_empty() {
            way.pop();
            continue;
        }
        let k = w.pick(next.len());
        let (a, b) = next[k];
        w.grid[((x + a / 2) + (z + b / 2) * gw as i32) as usize] = 0;
        let c = ((x + a) + (z + b) * gw as i32) as usize;
        w.grid[c] = 0;
        way.push(c);
    }
    for c in 0..w.grid.len() {
        let (x, z) = (c % gw, c / gw);
        if w.grid[c] == 1 && x > 0 && z > 0 && x < gw - 1 && z < gh - 1 && (x % 2 != z % 2) && w.chance(open) {
            w.grid[c] = 0;
        }
    }
}
/// Everybody takes what they touch. Returns who took what.
fn take(w: &mut W, k: i32, r: f32) -> Vec<(usize, super::world::Thing)> {
    let mut got = vec![];
    for n in 0..w.things.len() {
        let t = &w.things[n];
        if t.k != k || t.gone {
            continue;
        }
        let near = w.live().into_iter().filter(|i| w.h[*i].stun <= 0 && (w.h[*i].p + v(0.0, 0.6, 0.0) - t.p).len() < r).min_by(|a, b| (w.h[*a].p - t.p).len().total_cmp(&(w.h[*b].p - t.p).len()));
        if let Some(i) = near {
            w.things[n].gone = true;
            got.push((i, w.things[n].clone()));
        }
    }
    got
}
/// The thing that is worth the way.
fn best(w: &W, i: usize, k: i32, worth: impl Fn(&super::world::Thing) -> f32) -> Option<V3> {
    let p = w.h[i].p;
    w.of(k).map(|t| (worth(t) / ((t.p - p).flat().len() + 1.0), t.p)).filter(|t| t.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
}
fn field(w: &mut W, x: f32, z: f32, theme: usize) {
    (w.floor, w.fence, w.theme) = (Floor::Rect(x, z), Some((x - 0.3, z - 0.3)), theme);
}
fn bases(w: &mut W, r: f32) {
    w.circle(r);
    let wide = (r * TAU / w.n() as f32 * 0.96).min(2.4);
    for i in 0..w.n() {
        let p = w.h[i].p;
        w.add(body(50, Shape::Tube, p.at(0.03), v(wide, 0.06, wide), SEATS[i]).o(i));
        w.h[i].home = p;
    }
}

pub const ALL: [Mini; 21] = [
    Mini {
        id: "coins", name: "Coin rain", about: "Gold for the quickest", how: "Collect coins, red ones count 3. Bombs cost 3.", goal: Most, secs: 45,
        start: |w| field(w, 7.0, 5.5, 4),
        tick: |w| {
            if w.t % w.often(11) == 0 {
                let p = v(w.both(6.3), 9.0, w.both(4.8));
                let (r, n, c) = match w.pick(10) { 0..=5 => (0.32, 1, GOLD), 6 => (0.42, 3, RED), _ => (0.42, -3, COAL) };
                w.add(ball(1, p, r, c).n(n).v(v(0.0, -7.0, 0.0)));
            }
            for t in w.things.iter_mut() {
                if t.p.y < 0.5 {
                    (t.p.y, t.v.y) = (0.5, 0.0);
                }
                t.gone = t.age > 210;
            }
            w.walk();
            for (i, t) in take(w, 1, 0.95) {
                w.score(i, t.n);
                if t.n < 0 {
                    w.burst(t.p, ORANGE);
                    w.stun(i, 30);
                }
            }
        },
        bot: |w, i| {
            let k = w.h[i].skill;
            let to = best(w, i, 1, |t| if t.n < 0 || t.p.y > 1.0 + 6.0 * k { 0.0 } else { t.n as f32 });
            let d = to.map_or(O, |p| w.to(i, p));
            let mines = w.of(1).filter(|t| t.n < 0 && t.p.y < 3.0).fold(O, |s, t| { let q = (w.h[i].p - t.p).flat(); s + if q.len() < 1.5 { q.unit() } else { O } });
            ((d + mines).unit() * if w.chance(0.1 * (1.0 - k)) { 0.0 } else { 1.0 }, false)
        },
    },
    Mini {
        id: "paint", name: "Paint the floor", about: "Every step leaves your colour", how: "Walk over tiles to paint them. Button: a dash. The most tiles win.", goal: Most, secs: 40,
        start: |w| {
            w.tiles(12, 9, 1.2, 0);
            (w.fence, w.theme, w.bounce) = (Some((7.0, 5.2)), 7, 0.8);
        },
        tick: |w| {
            w.dash(7.0);
            w.walk();
            for i in w.live() {
                if let Some(c) = w.cell(w.h[i].p) {
                    w.grid[c] = 20 + i as i32;
                }
            }
            for i in 0..w.n() {
                w.h[i].score = w.grid.iter().filter(|g| **g == 20 + i as i32).count() as i32;
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            if w.h[i].wait <= 0 || (w.h[i].aim - p).flat().len() < 0.5 {
                let all: Vec<usize> = (0..w.grid.len()).filter(|c| w.grid[*c] != 20 + i as i32).collect();
                let few = 2 + ((1.0 - w.h[i].skill) * 20.0) as usize;
                let mut near = all;
                near.sort_by(|a, b| (w.mid(*a) - p).len().total_cmp(&(w.mid(*b) - p).len()));
                let k = w.pick(few.min(near.len()));
                w.h[i].aim = near.get(k).map_or(O, |c| w.mid(*c));
                w.h[i].wait = 40;
            }
            (w.to(i, w.h[i].aim), w.chance(0.01))
        },
    },
    Mini {
        id: "crown", name: "Keep the crown", about: "All against the one who has it", how: "Touch the crown's owner to take it. Every moment with it counts.", goal: Most, secs: 45,
        start: |w| {
            let k = w.big();
            field(w, 7.0 * k, 5.5 * k, 0);
            w.view(v(0.0, 0.0, 0.4), v(7.4 * k, 1.0, 7.0 * k), 0.9);
            w.ring(4.5 * k);
            w.s[0] = -1.0;
            w.add(body(1, Shape::Ring, v(0.0, 0.5, 0.0), v(0.9, 4.0, 0.9), GOLD));
        },
        tick: |w| {
            w.s[1] -= 1.0;
            let have = w.s[0];
            if have >= 0.0 {
                let d = &mut w.h[have as usize].i.d;
                *d = *d * 0.9;
            }
            w.walk();
            let p = w.things[0].p;
            for i in w.live() {
                if i as f32 != w.s[0] && w.s[1] <= 0.0 && (w.h[i].p - p).flat().len() < 1.05 {
                    if have >= 0.0 {
                        w.stun(have as usize, 16);
                    }
                    (w.s[0], w.s[1]) = (i as f32, 22.0);
                    break;
                }
            }
            if w.s[0] >= 0.0 {
                let i = w.s[0] as usize;
                w.things[0].p = w.h[i].p + v(0.0, 1.55, 0.0);
                if w.t % 10 == 0 {
                    w.h[i].score += 1;
                }
            }
        },
        bot: |w, i| {
            if w.s[0] == i as f32 {
                let p = w.h[i].p;
                let mut d = v(-p.x / 7.0, 0.0, -p.z / 5.5) * 0.9;
                for j in w.live().into_iter().filter(|j| *j != i) {
                    let q = (p - w.h[j].p).flat();
                    d += q.unit() * (1.6 / (q.len() + 0.4));
                }
                return (d.unit(), false);
            }
            let lead = if w.s[0] >= 0.0 { w.h[w.s[0] as usize].v * (0.3 * w.h[i].skill) } else { O };
            (w.to(i, w.things[0].p + lead), false)
        },
    },
    Mini {
        id: "hill", name: "Moving spotlight", about: "Be in the light, alone if you can", how: "Points in the light. Button: a dash to push others out.", goal: Most, secs: 45,
        start: |w| {
            field(w, 7.0, 5.5, 3);
            w.bounce = 1.0;
            w.add(body(1, Shape::Tube, v(0.0, 0.04, 0.0), v(2.8 * w.big(), 0.08, 2.8 * w.big()), GOLD));
        },
        tick: |w| {
            if w.t % 70 == 1 {
                (w.s[0], w.s[1]) = (w.both(5.0), w.both(3.6));
            }
            let to = v(w.s[0], 0.04, w.s[1]);
            w.things[0].v = (to - w.things[0].p) * 0.9;
            w.dash(8.0);
            w.walk();
            if w.t % 10 == 0 {
                for i in w.live() {
                    if (w.h[i].p - w.things[0].p).flat().len() < 1.4 * w.big() {
                        w.h[i].score += 1;
                    }
                }
            }
        },
        bot: |w, i| {
            let p = w.things[0].p;
            let near = w.near(i).is_some_and(|j| (w.h[j].p - w.h[i].p - w.h[i].face).flat().len() < 0.9 && (w.h[j].p - p).flat().len() < 2.4);
            (w.to(i, p + w.things[0].v * (0.25 * w.h[i].skill)), near && w.chance(0.02 + 0.16 * w.h[i].skill))
        },
    },
    Mini {
        id: "sheep", name: "Sheep herding", about: "Drive them into your pen", how: "Sheep run away from you. Get them onto your colour.", goal: Most, secs: 60,
        start: |w| {
            (w.floor, w.theme) = (Floor::Disc(7.6), 0);
            bases(w, 6.0);
            w.ring(3.0);
            for _ in 0..w.more(7) {
                let p = v(w.both(2.0), 0.4, w.both(2.0));
                w.add(ball(1, p, 0.42, WHITE));
            }
            w.view(v(0.0, 0.0, 0.3), v(7.8, 0.8, 7.4), 0.95);
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                let p = w.h[i].p;
                if p.flat().len() > 7.3 {
                    w.h[i].p = p.flat().unit() * 7.3;
                }
            }
            for n in 0..w.things.len() {
                let mut t = w.things[n].clone();
                if t.k != 1 {
                    continue;
                }
                let mut f = O;
                for i in w.live() {
                    let q = (t.p - w.h[i].p).flat();
                    if q.len() < 2.4 {
                        f += q.unit() * (2.4 - q.len()) * 3.2;
                    }
                }
                for o in w.of(1).filter(|o| o.id != t.id) {
                    let q = (t.p - o.p).flat();
                    if q.len() < 0.9 {
                        f += q.unit() * 1.5;
                    }
                }
                if t.p.flat().len() > 6.7 {
                    f -= t.p.flat().unit() * 5.0;
                }
                t.v = t.v.mix(f, 0.16);
                if t.v.len() > 4.2 {
                    t.v = t.v.unit() * 4.2;
                }
                if let Some(i) = w.thing(50, t.p).filter(|b| (b.p - t.p).flat().len() < 1.15).map(|b| b.o) {
                    w.score(i, 1);
                    w.burst(t.p, SEATS[i]);
                    (t.p, t.v) = (v(w.both(1.5), 0.4, w.both(1.5)), O);
                }
                w.things[n] = t;
            }
        },
        bot: |w, i| {
            let home = w.of(50).find(|b| b.o == i).map_or(O, |b| b.p.flat());
            let p = w.h[i].p;
            // The sheep that is nearest to home, from behind.
            let Some(t) = w.of(1).min_by(|a, b| ((a.p - home).len() + (a.p - p).len() * 0.6).total_cmp(&((b.p - home).len() + (b.p - p).len() * 0.6))) else { return (O, false) };
            let away = (t.p - home).flat().unit();
            let behind = t.p + away * 1.3;
            let side = (p - t.p).flat().dot(away) < 0.2;
            let q = if side { behind + away.side() * if (p - t.p).dot(away.side()) > 0.0 { 1.9 } else { -1.9 } } else { behind - away * 0.9 };
            let near = (q - p).flat().len();
            (w.to(i, q) * if !side && near < 0.5 { 0.5 } else { 1.0 }, false)
        },
    },
    Mini {
        id: "gems", name: "Gem thieves", about: "Carry them home, or steal", how: "Take up to 3 gems home. Button: a dash that makes others drop theirs.", goal: Most, secs: 55,
        start: |w| {
            (w.floor, w.theme) = (Floor::Disc(7.6), 3);
            bases(w, 6.2);
            w.view(v(0.0, 0.0, 0.3), v(7.8, 0.8, 7.4), 0.95);
        },
        tick: |w| {
            if w.t % w.often(26) == 1 && w.of(1).count() < w.more(12) {
                let p = dir(w.rnd() * TAU) * (w.rnd() * 3.0);
                let c = [VIOLET, GREEN, BLUE][w.pick(3)];
                w.add(body(1, Shape::Cone, p.at(0.4), v(0.5, 0.7, 0.5), c));
            }
            w.dash(8.0);
            let fast: Vec<f32> = w.h.iter().map(|h| h.v.len()).collect();
            for h in &mut w.h {
                h.i.d = h.i.d * (1.0 - 0.1 * h.k as f32);
            }
            w.walk();
            for (i, j) in w.shove() {
                for (a, b) in [(i, j), (j, i)] {
                    if fast[a] > 6.5 && w.h[b].k > 0 {
                        for _ in 0..w.h[b].k {
                            let d = dir(w.rnd() * TAU);
                            w.add(body(1, Shape::Cone, w.h[b].p.at(0.4) + d * 1.3, v(0.5, 0.7, 0.5), VIOLET));
                        }
                        w.h[b].k = 0;
                        w.stun(b, 25);
                    }
                }
            }
            for i in w.live() {
                let p = w.h[i].p;
                if p.flat().len() > 7.3 {
                    w.h[i].p = p.flat().unit() * 7.3;
                }
                if w.h[i].k < 3 && let Some(t) = w.things.iter_mut().find(|t| t.k == 1 && !t.gone && (t.p - p).flat().len() < 0.75) {
                    t.gone = true;
                    w.h[i].k += 1;
                }
                if w.h[i].k > 0 && (p - w.of(50).find(|b| b.o == i).map_or(O, |b| b.p)).flat().len() < 1.3 {
                    let k = std::mem::take(&mut w.h[i].k);
                    w.score(i, k);
                }
                w.h[i].tag = "◆".repeat(w.h[i].k as usize);
            }
        },
        bot: |w, i| {
            let home = w.of(50).find(|b| b.o == i).map_or(O, |b| b.p);
            let want = 1 + (w.h[i].skill * 2.9) as i32;
            if w.h[i].k >= want {
                return (w.to(i, home), false);
            }
            let rich = w.near(i).filter(|j| w.h[*j].k > 0 && (w.h[*j].p - w.h[i].p).len() < 2.5);
            if let Some(j) = rich {
                return (w.to(i, w.h[j].p), w.chance(0.1));
            }
            (best(w, i, 1, |_| 1.0).map_or(O, |p| w.to(i, p)), false)
        },
    },
    Mini {
        id: "moles", name: "Whack the mole", about: "Hammers ready", how: "Button: hit the mole next to you. Golden ones count 3, spiky ones cost 2.", goal: Most, secs: 45,
        start: |w| {
            field(w, 6.5, 5.0, 0);
            for n in 0..12 {
                w.add(body(2, Shape::Tube, v((n % 4) as f32 * 3.2 - 4.8, 0.03, (n / 4) as f32 * 3.0 - 3.0), v(1.5, 0.06, 1.5), WOOD).n(n));
            }
        },
        tick: |w| {
            if w.t % w.often((16 - w.t / 150).max(8)) == 0 {
                let n = w.pick(12) as i32;
                let p = w.of(2).find(|t| t.n == n).map_or(O, |t| t.p);
                if !w.of(1).any(|t| (t.p - p).flat().len() < 0.5) {
                    let (n, c) = match w.pick(10) { 0..=5 => (1, WOOD), 6 | 7 => (3, GOLD), _ => (-2, RED) };
                    let stay = 45.0 + w.rnd() * 30.0;
                    w.add(ball(1, p.at(-0.6), 0.5, c).n(n).a(stay));
                }
            }
            for t in w.things.iter_mut().filter(|t| t.k == 1) {
                let k = (t.age as f32 / 6.0).min((t.a - t.age as f32) / 6.0).min(1.0);
                t.p.y = -0.6 + 1.0 * k;
                t.gone = t.age as f32 > t.a;
            }
            w.walk();
            for i in w.live() {
                w.h[i].b -= 1.0;
                if w.hit(i) && w.h[i].b <= 0.0 {
                    w.h[i].b = 9.0;
                    let q = w.h[i].p + w.h[i].face * 0.6;
                    w.burst(q.at(0.3), WHITE);
                    if let Some(n) = (0..w.things.len()).find(|n| { let t = &w.things[*n]; t.k == 1 && !t.gone && t.p.y > -0.3 && (t.p - q).flat().len() < 1.15 }) {
                        w.things[n].gone = true;
                        let k = w.things[n].n;
                        w.score(i, k);
                    }
                }
            }
        },
        bot: |w, i| {
            let to = best(w, i, 1, |t| if t.n < 0 { 0.0 } else { t.n as f32 });
            let Some(q) = to else { return (O, false) };
            let near = (q - w.h[i].p).flat().len() < 1.3;
            (w.to(i, q) * if near { 0.4 } else { 1.0 }, near && w.chance(0.06 + 0.2 * w.h[i].skill))
        },
    },
    Mini {
        id: "eggs", name: "Only your colour", about: "Catch what is yours", how: "Balls of your colour count 1, all others cost 1. White ones count 2.", goal: Most, secs: 45,
        start: |w| field(w, 7.0, 5.0, 5),
        tick: |w| {
            if w.t % w.often(5) == 0 {
                let p = v(w.both(6.4), 10.0, w.both(4.4));
                // Among more than six, those of one colour in all its shades share their balls.
                let n = w.n().min(6);
                let o = w.pick(n + 1);
                let c = if o == n { WHITE } else { SEATS[o] };
                w.add(ball(1, p, 0.36, c).o(o).v(v(0.0, -5.0 - w.secs() * 0.05, 0.0)));
            }
            w.walk();
            let n = w.n().min(6);
            for (i, t) in take(w, 1, 0.8) {
                w.score(i, if t.o == n { 2 } else if t.o == i % 6 { 1 } else { -1 });
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.p.y < 0.2);
        },
        bot: |w, i| {
            let (n, k) = (w.n().min(6), w.h[i].skill);
            let p = w.h[i].p;
            let to = best(w, i, 1, |t| if (t.o == i % 6 || t.o == n) && t.p.y < 3.0 + 6.0 * k && t.p.y > 0.8 { 1.0 } else { 0.0 });
            let bad = w.of(1).filter(|t| t.o != i % 6 && t.o != n && t.p.y < 2.5).fold(O, |s, t| { let q = (p - t.p).flat(); s + if q.len() < 1.1 { q.unit() * k * 1.6 } else { O } });
            ((to.map_or(O, |q| w.to(i, q)) + bad).unit(), false)
        },
    },
    Mini {
        id: "dig", name: "Treasure hunt", about: "Hot or cold?", how: "Button: dig. Red is hot, blue is cold. Find the treasures first.", goal: Most, secs: 60,
        start: |w| {
            w.tiles(11, 8, 1.25, 0);
            (w.theme, w.fence, w.push) = (4, Some((6.7, 4.8)), false);
            w.q = (0..w.more(2)).map(|_| w.pick(88) as i32).collect();
        },
        tick: |w| {
            w.walk();
            for i in w.live() {
                w.h[i].b -= 1.0;
                let Some(c) = w.cell(w.h[i].p) else { continue };
                if w.hit(i) && w.h[i].b <= 0.0 && w.grid[c] == 0 {
                    w.h[i].b = 12.0;
                    w.burst(w.h[i].p, WOOD);
                    if let Some(k) = w.q.iter().position(|q| *q == c as i32) {
                        w.score(i, 1);
                        w.burst(w.h[i].p + v(0.0, 1.0, 0.0), GOLD);
                        w.grid.iter_mut().for_each(|g| *g = 0);
                        w.q[k] = w.pick(88) as i32;
                    } else {
                        let far = w.q.iter().map(|q| (w.mid(*q as usize) - w.mid(c)).len()).fold(99.0, f32::min) / 1.25;
                        w.grid[c] = 30 + (far as i32).min(6);
                    }
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            if (w.h[i].aim - p).flat().len() < 0.35 {
                if w.cell(p).is_some_and(|c| w.grid[c] == 0) {
                    return (O, w.h[i].b < -4.0 && !w.h[i].was);
                }
                w.h[i].wait = 0;
            }
            if w.h[i].wait <= 0 {
                // Where it may be, as far as the colours tell.
                let seen: Vec<(V3, i32)> = (0..88).filter(|c| w.grid[*c] >= 30).map(|c| (w.mid(c), w.grid[c] - 30)).collect();
                let hot = seen.iter().map(|s| s.1).min();
                let k = w.h[i].skill;
                let all: Vec<usize> = (0..88).filter(|c| w.grid[*c] == 0 && hot.is_none_or(|h| seen.iter().any(|s| s.1 == h && (((w.mid(*c) - s.0).len() / 1.25) as i32 - h).abs() < 1 + ((1.0 - k) * 3.0) as i32))).collect();
                let n = w.pick(all.len());
                w.h[i].aim = all.get(n).map_or(O, |c| w.mid(*c));
                w.h[i].wait = 90;
            }
            (w.to(i, w.h[i].aim), false)
        },
    },
    Mini {
        id: "football", name: "Football", about: "Two teams, two goals", how: "Run into the ball; hold the button to shoot. Colours with odd places play together.", goal: Most, secs: 75,
        start: |w| {
            field(w, 8.0, 5.0, 0);
            w.view(v(0.0, 0.0, 0.3), v(8.6, 0.8, 5.6), 0.95);
            for i in 0..w.n() {
                let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                let k = i / 2;
                w.h[i].p = if w.n() <= 6 { v(s * (3.0 + k as f32 * 1.5), 0.0, k as f32 * 2.4 - 1.4) } else { v(s * (2.0 + (k / 5) as f32 * 1.4), 0.0, (k % 5) as f32 * 1.9 - 3.8) };
                w.h[i].tag = if i % 2 == 0 { "►" } else { "◄" }.into();
            }
            w.add(ball(1, v(0.0, 0.45, 0.0), 0.45, WHITE));
            for s in [-1.0, 1.0] {
                w.add(cube(5, v(s * 8.0, 0.03, 0.0), v(0.8, 0.07, 3.6), if s < 0.0 { SEATS[0] } else { SEATS[1] }));
                [-1.8, 1.8].into_iter().for_each(|z| w.add(cube(5, v(s * 7.9, 0.6, z), v(0.2, 1.2, 0.2), WHITE)));
            }
        },
        tick: |w| {
            w.walk();
            w.kick(1, 7.5);
            let mut b = w.things[0].clone();
            b.v = b.v * 0.985;
            if b.v.len() > 13.0 {
                b.v = b.v.unit() * 13.0;
            }
            if b.p.z.abs() > 4.5 {
                (b.p.z, b.v.z) = (b.p.z.clamp(-4.5, 4.5), -b.v.z * 0.8);
            }
            if b.p.x.abs() > 7.6 {
                if b.p.z.abs() < 1.7 {
                    let team = (b.p.x < 0.0) as usize;
                    (0..w.n()).filter(|i| i % 2 == team).for_each(|i| w.score(i, 1));
                    w.burst(b.p, SEATS[team]);
                    w.text = "GOAL!".into();
                    w.s[0] = 30.0;
                    (b.p, b.v) = (v(0.0, 0.45, 0.0), O);
                    (0..w.n()).for_each(|i| w.again(i));
                } else {
                    (b.p.x, b.v.x) = (b.p.x.clamp(-7.6, 7.6), -b.v.x * 0.8);
                }
            }
            w.s[0] -= 1.0;
            if w.s[0] == 0.0 {
                w.text.clear();
            }
            w.things[0] = b;
        },
        bot: |w, i| {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (b, p) = (w.things[0].p + w.things[0].v * 0.2, w.h[i].p);
            let keeper = i / 2 == w.n() / 2 - 1 && (b.x * side) > -1.0;
            if keeper {
                return (w.to(i, v(-6.0 * side, 0.0, (b.z * 0.5).clamp(-1.6, 1.6))), false);
            }
            let goal = v(7.8 * side, 0.0, 0.0);
            let way = (goal - b).flat().unit();
            let behind = b - way * 0.8;
            let ready = (p - b).flat().unit().dot(way) < -0.6;
            let q = if ready { b + way } else if (p.x - b.x) * side > 0.0 { behind + v(0.0, 0.0, if p.z > b.z { 1.4 } else { -1.4 }) } else { behind };
            (w.to(i, q), ready && w.chance(0.3 + 0.5 * w.h[i].skill))
        },
    },
    Mini {
        id: "balloons", name: "Pop the balloons", about: "Jump and burst them", how: "Button: jump into balloons. The small ones count more.", goal: Most, secs: 45,
        start: |w| {
            field(w, 7.0, 5.0, 5);
            w.jump = 9.0;
            w.view(v(0.0, 1.4, 0.2), v(7.2, 1.8, 5.0), 0.7);
        },
        tick: |w| {
            if w.t % w.often(14) == 0 && w.of(1).count() < w.more(14) {
                let n = 1 + w.pick(3) as i32;
                let p = v(w.both(6.2), 6.0, w.both(4.2));
                let d = dir(w.rnd() * TAU) * 1.1;
                w.add(ball(1, p, 0.85 - 0.2 * n as f32, [PINK, GOLD, VIOLET][n as usize - 1]).n(n).v(d + v(0.0, -0.9, 0.0)));
            }
            let t = w.t as f32 * 0.05;
            for b in w.things.iter_mut() {
                if b.p.y < 2.2 {
                    b.v.y = 0.35 * sin(t + b.id as f32);
                }
                if b.p.x.abs() > 6.5 { b.v.x = -b.v.x }
                if b.p.z.abs() > 4.5 { b.v.z = -b.v.z }
            }
            w.walk();
            for (i, t) in take(w, 1, 0.95) {
                w.score(i, t.n);
                w.burst(t.p, t.c);
            }
        },
        bot: |w, i| {
            let to = best(w, i, 1, |t| if t.p.y > 3.0 { 0.0 } else { t.n as f32 });
            let Some(q) = to else { return (O, false) };
            let near = (q - w.h[i].p).flat().len() < 0.8;
            (w.to(i, q), near && w.chance(0.1 + 0.3 * w.h[i].skill))
        },
    },
    Mini {
        id: "gallery", name: "Shooting gallery", about: "Aim, and be quicker", how: "Move your sight, button: shoot. Small targets count more, red ones cost.", goal: Most, secs: 45,
        start: |w| {
            (w.floor, w.look, w.push, w.theme) = (Floor::None, Body::Sight, false, 7);
            w.view(v(0.0, 4.0, 0.0), v(8.0, 4.6, 0.5), 0.12);
            w.squeeze(0.0, 2.0, 7.0);
            w.h.iter_mut().for_each(|h| h.p.y = 4.0);
            w.add(cube(5, v(0.0, 4.0, -1.0), v(18.0, 10.0, 0.4), WOOD));
        },
        tick: |w| {
            if w.t % w.often(13) == 0 {
                let row = w.pick(4) as f32;
                let s = if w.chance(0.5) { 1.0 } else { -1.0 };
                let (n, r, c) = match w.pick(10) { 0..=4 => (1, 0.62, BLUE), 5..=7 => (3, 0.4, GOLD), _ => (-2, 0.6, RED) };
                let f = 2.2 + w.rnd() * 2.2;
                w.add(ball(1, v(-8.5 * s, 0.8 + row * 2.1, -0.2), r, c).n(n).v(v(s * f, 0.0, 0.0)).a(r));
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.p.x.abs() > 9.0);
            for i in w.live() {
                let h = &mut w.h[i];
                h.v = h.v.mix(v(h.i.d.x, -h.i.d.z, 0.0) * 8.0, 0.3);
                h.p += h.v * DT;
                (h.p.x, h.p.y, h.b) = (h.p.x.clamp(-8.0, 8.0), h.p.y.clamp(-0.3, 8.3), h.b - 1.0);
                if w.hit(i) && w.h[i].b <= 0.0 {
                    w.h[i].b = 11.0;
                    let p = w.h[i].p;
                    w.burst(p, WHITE);
                    if let Some(n) = (0..w.things.len()).find(|n| { let t = &w.things[*n]; t.k == 1 && !t.gone && v(t.p.x - p.x, t.p.y - p.y, 0.0).len() < t.a + 0.15 }) {
                        w.things[n].gone = true;
                        let k = w.things[n].n;
                        w.score(i, k);
                    }
                }
            }
        },
        bot: |w, i| {
            let (p, k) = (w.h[i].p, w.h[i].skill);
            let t = w.of(1).filter(|t| t.n > 0 && t.p.x.abs() < 7.5).min_by(|a, b| { let f = |t: &super::world::Thing| (t.p + t.v * 0.4 - p).at(0.0).len() + (t.p.y - p.y).abs() - t.n as f32 * k; f(a).total_cmp(&f(b)) });
            let Some(t) = t else { return (O, false) };
            let q = t.p + t.v * 0.12 - p;
            let near = v(q.x, q.y, 0.0).len();
            (if near < 0.2 { O } else { v(q.x, 0.0, -q.y).unit() * (near * 0.9).min(1.0) }, near < 0.5 && w.h[i].b < -8.0 * (1.0 - k) && !w.h[i].was)
        },
    },
    Mini {
        id: "rocks", name: "Space rocks", about: "Shoot them to pieces", how: "Fly with the stick, button: shoot. Rocks that hit you cost 2.", goal: Most, secs: 50,
        start: |w| {
            (w.floor, w.look, w.push, w.theme) = (Floor::None, Body::Ship, false, 3);
            w.view(O, v(8.4, 0.5, 6.0), 1.2);
        },
        tick: |w| {
            if w.of(1).count() < w.more(7).min(16) && w.t % w.often(12) == 0 {
                let d = dir(w.rnd() * TAU);
                let to = v(w.both(4.0), 0.0, w.both(3.0));
                let p = v(d.x * 10.0, 0.0, d.z * 8.0);
                w.add(ball(1, p, 0.85, STONE).n(2).v((to - p).unit() * (1.6 + w.secs() * 0.03)));
            }
            let round = |p: &mut V3| {
                if p.x.abs() > 9.6 { p.x = -p.x * 0.99 }
                if p.z.abs() > 7.4 { p.z = -p.z * 0.99 }
            };
            for i in w.live() {
                let h = &mut w.h[i];
                h.v = (h.v + h.i.d * 11.0 * DT) * 0.975;
                h.p += h.v * DT;
                round(&mut h.p);
                if h.i.d != O { h.face = h.face.mix(h.i.d, 0.35).unit() }
                h.b -= 1.0;
                if w.hit(i) && w.h[i].b <= 0.0 {
                    w.h[i].b = 9.0;
                    let (p, f) = (w.h[i].p, w.h[i].face);
                    w.add(ball(2, p + f * 0.7, 0.13, SEATS[i]).v(f * 14.0).o(i));
                }
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.k == 2 {
                    let gone = t.age > 24;
                    w.things[n].gone |= gone;
                    if let Some(m) = (0..w.things.len()).find(|m| { let r = &w.things[*m]; r.k == 1 && !r.gone && (r.p - t.p).flat().len() < r.d.x / 2.0 + 0.2 }) {
                        w.things[n].gone = true;
                        let r = w.things[m].clone();
                        w.things[m].gone = true;
                        w.burst(r.p, STONE);
                        w.score(t.o, 3 - r.n);
                        if r.n > 0 {
                            for s in [-1.0, 1.0] {
                                let d = (r.v.unit() + r.v.unit().side() * s).unit() * (r.v.len() + 0.8);
                                w.add(ball(1, r.p + d * 0.2, r.d.x * 0.31, STONE).n(r.n - 1).v(d));
                            }
                        }
                    }
                } else {
                    round(&mut w.things[n].p);
                    for i in w.live() {
                        if w.h[i].stun < -20 && (w.h[i].p - t.p).flat().len() < t.d.x / 2.0 + 0.35 {
                            w.score(i, -2);
                            w.stun(i, 25);
                            let d = (w.h[i].p - t.p).flat().unit();
                            w.h[i].v = d * 5.0;
                        }
                    }
                }
            }
        },
        bot: |w, i| {
            let (p, k) = (w.h[i].p, w.h[i].skill);
            let Some(t) = w.thing(1, p) else { return (O, false) };
            let q = (t.p + t.v * 0.35 - p).flat();
            let aimed = w.h[i].face.dot(q.unit()) > 0.985 - 0.02 * (1.0 - k);
            (if q.len() < 2.2 { -q.unit() } else { q.unit() }, aimed && w.chance(0.2 + 0.3 * k))
        },
    },
    Mini {
        id: "cars", name: "Bumper cars", about: "Hit, do not get hit", how: "Drive into others at full speed: the faster one gets the points. Button: turbo.", goal: Most, secs: 50,
        start: |w| {
            let k = w.big();
            field(w, 7.5 * k, 5.5 * k, 6);
            w.view(v(0.0, 0.0, 0.4), v(7.4 * k, 1.0, 6.2 * k), 0.9);
            (w.look, w.speed, w.grip, w.r, w.bounce) = (Body::Car, 7.0, 0.055, 0.75, 1.0);
        },
        tick: |w| {
            w.dash(6.0);
            let was: Vec<V3> = w.h.iter().map(|h| h.v).collect();
            w.push = false;
            w.walk();
            for (i, j) in w.shove() {
                let n = (w.h[j].p - w.h[i].p).flat().unit();
                let (a, b) = (was[i].dot(n), -was[j].dot(n));
                let (one, two, k) = if a > b { (i, j, a) } else { (j, i, b) };
                if k > 2.5 && w.h[two].c <= 0.0 {
                    w.score(one, if k > 7.5 { 2 } else { 1 });
                    w.h[two].c = 20.0;
                    w.stun(two, 12);
                    w.burst((w.h[i].p + w.h[j].p) * 0.5 + v(0.0, 0.5, 0.0), GOLD);
                }
            }
            w.h.iter_mut().for_each(|h| h.c -= 1.0);
        },
        bot: |w, i| {
            if w.h[i].wait <= 0 {
                let l: Vec<usize> = w.live().into_iter().filter(|j| *j != i).collect();
                w.h[i].k = l[w.pick(l.len())] as i32;
                w.h[i].wait = 40 + w.pick(50) as i32;
            }
            if w.h[i].wait < 18 {
                return (w.to(i, -w.h[i].p * 0.5), false);
            }
            let j = w.h[i].k as usize;
            let far = (w.h[j].p - w.h[i].p).len();
            (w.to(i, w.h[j].p + w.h[j].v * 0.3), far < 3.0 && w.chance(0.08 * w.h[i].skill))
        },
    },
    Mini {
        id: "snowroll", name: "Snowball rolling", about: "Whose gets the biggest?", how: "Roll to grow. Bump smaller ones to break pieces off them.", goal: Most, secs: 50,
        start: |w| {
            w.tiles(14, 10, 1.1, 50);
            (w.theme, w.fence, w.look, w.grip, w.speed) = (1, Some((7.3, 5.1)), Body::OnBall, 0.09, 5.6);
            w.h.iter_mut().for_each(|h| h.a = 0.5);
        },
        tick: |w| {
            w.push = false;
            w.walk();
            for i in w.live() {
                // Fresh snow makes it grow, where somebody was it is thin.
                if let Some(c) = w.cell(w.h[i].p) {
                    if w.grid[c] >= 50 {
                        w.h[i].a += 0.011 * (w.h[i].v.len() / 5.0).min(1.0);
                    }
                    w.grid[c] = 0;
                }
            }
            if w.t % 2 == 0 {
                w.grid.iter_mut().for_each(|g| *g = (*g + 1).min(50));
            }
            let l = w.live();
            for (x, &i) in l.iter().enumerate() {
                for &j in &l[x + 1..] {
                    let d = (w.h[j].p - w.h[i].p).flat();
                    let gap = w.h[i].a + w.h[j].a;
                    if d.len() < gap {
                        let n = d.unit();
                        w.h[i].p -= n * ((gap - d.len()) / 2.0);
                        w.h[j].p += n * ((gap - d.len()) / 2.0);
                        let (big, small, n) = if w.h[i].a >= w.h[j].a { (i, j, n) } else { (j, i, -n) };
                        if w.h[small].c <= 0.0 {
                            let k = ((w.h[small].a - 0.45) * 0.4).max(0.0);
                            w.h[small].a -= k;
                            w.h[big].a += k * 0.5;
                            w.h[small].c = 20.0;
                            w.burst(w.h[small].p, WHITE);
                        }
                        w.knock(small, n * 7.0);
                        w.h[big].v -= n * 2.0;
                    }
                }
            }
            for h in &mut w.h {
                h.c -= 1.0;
                h.score = (h.a * 100.0) as i32;
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            if let Some(j) = w.near(i) {
                let q = (w.h[j].p - p).flat();
                if q.len() < 1.6 + 2.0 * w.h[i].skill {
                    if w.h[j].a > w.h[i].a + 0.02 {
                        return ((q.unit() * -1.0 - p * 0.1).unit(), false);
                    } else if w.h[i].skill > 0.5 {
                        return (q.unit(), false);
                    }
                }
            }
            if w.h[i].wait <= 0 || (w.h[i].aim - p).flat().len() < 0.7 {
                let ok: Vec<usize> = (0..w.grid.len()).filter(|c| w.grid[*c] == 50 && (w.mid(*c) - p).len() < 5.0).collect();
                let k = w.pick(ok.len());
                w.h[i].aim = ok.get(k).map_or(O, |c| w.mid(*c));
                w.h[i].wait = 60;
            }
            (w.to(i, w.h[i].aim), false)
        },
    },
    Mini {
        id: "frogs", name: "Hungry frogs", about: "Tongues out for flies", how: "Aim with the stick, button: tongue. Golden flies count 3.", goal: Most, secs: 45,
        start: |w| {
            (w.floor, w.push, w.theme) = (Floor::Disc(7.2), false, 0);
            w.circle(6.3);
        },
        tick: |w| {
            if w.of(1).count() < w.more(9) && w.t % w.often(8) == 0 {
                let gold = w.chance(0.2);
                let d = dir(w.rnd() * TAU);
                w.add(ball(1, d * 2.0 + v(0.0, 0.8, 0.0), if gold { 0.24 } else { 0.2 }, if gold { GOLD } else { COAL }).n(if gold { 3 } else { 1 }).v(d));
            }
            for n in 0..w.things.len() {
                if w.chance(0.07) {
                    let k = if w.things[n].n == 3 { 4.6 } else { 2.8 };
                    w.things[n].v = dir(w.rnd() * TAU) * k;
                }
                if w.things[n].p.flat().len() > 4.6 {
                    let p = w.things[n].p.flat().unit();
                    let l = w.things[n].v.len();
                    w.things[n].v = (w.things[n].v.unit() - p).unit() * l;
                }
            }
            for i in w.live() {
                let d = w.h[i].i.d;
                // `b` runs while the tongue is out, `a` is how far.
                if w.h[i].b <= 0.0 {
                    if d != O {
                        w.h[i].face = w.h[i].face.mix(d, 0.16).unit();
                    }
                    if w.hit(i) {
                        w.h[i].b = 16.0;
                    }
                    w.h[i].a = 0.0;
                } else {
                    w.h[i].b -= 1.0;
                    let k = 1.0 - (w.h[i].b - 9.0).abs() / 7.0;
                    w.h[i].a = 6.6 * k.max(0.0);
                    let tip = w.h[i].p + w.h[i].face * w.h[i].a + v(0.0, 0.8, 0.0);
                    if let Some(n) = (0..w.things.len()).find(|n| !w.things[*n].gone && (w.things[*n].p - tip).len() < 0.65) {
                        w.things[n].gone = true;
                        let k = w.things[n].n;
                        w.score(i, k);
                    }
                }
            }
        },
        bot: |w, i| {
            let (p, k) = (w.h[i].p, w.h[i].skill);
            let Some(q) = w.of(1).map(|t| (t.p + t.v * 0.2 - p).flat()).min_by(|a, b| a.len().total_cmp(&b.len())) else { return (O, false) };
            let ok = w.h[i].face.dot(q.unit()) > 0.994 && q.len() < 6.4;
            (q.unit(), ok && w.chance(0.05 + 0.2 * k))
        },
    },
    Mini {
        id: "dots", name: "Dot maze", about: "Eat them all, mind the ghosts", how: "Collect the dots, they come back. A ghost costs 5 and sends you back.", goal: Most, secs: 45,
        start: |w| {
            maze(w, 15, 11, 1.05, 0.5);
            w.tall = |g| g as f32 * 0.7;
            (w.theme, w.push, w.r, w.speed) = (3, false, 0.36, 4.2);
            for c in 0..w.grid.len() {
                if w.grid[c] == 0 {
                    let gold = w.chance(0.05);
                    let m = w.mid(c);
                    w.add(ball(1, m.at(0.35), if gold { 0.24 } else { 0.13 }, if gold { RED } else { GOLD }).n(if gold { 5 } else { 1 }));
                }
            }
            let mut starts = vec![16, 148, 28, 136, 22, 142];
            if w.n() > 6 {
                // These are free in every maze; the ghosts begin next to the middle one.
                starts = (0..w.grid.len()).filter(|c| c % 15 % 2 == 1 && c / 15 % 2 == 1 && !(80..86).contains(c)).collect();
                w.rng.shuffle(&mut starts);
            }
            for i in 0..w.n() {
                let c = starts[i % starts.len()];
                w.grid[c] = 0;
                w.h[i].p = w.mid(c);
            }
            for c in [82, 84] {
                w.grid[c] = 0;
                w.grid[83] = 0;
                let m = w.mid(c);
                w.add(ball(2, m.at(0.5), 0.42, WHITE).n(c as i32));
            }
            w.view(v(0.0, 0.0, 0.2), v(8.0, 0.6, 5.9), 1.05);
        },
        tick: |w| {
            w.walk();
            for (i, t) in take(w, 1, 0.75) {
                w.h[i].score += t.n;
                w.s[0] += 1.0;
            }
            // Eaten dots come back, a few at a time.
            if w.t % w.often(8) == 0 && w.of(1).count() < 40 {
                let ok: Vec<usize> = (0..w.grid.len()).filter(|c| w.grid[*c] == 0).collect();
                let k = w.pick(ok.len());
                let m = w.mid(ok[k]);
                let gold = w.chance(0.12);
                if !w.of(1).any(|t| (t.p - m).flat().len() < 0.3) {
                    w.add(ball(1, m.at(0.35), if gold { 0.24 } else { 0.13 }, if gold { RED } else { GOLD }).n(if gold { 5 } else { 1 }));
                }
            }
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                if t.k != 2 {
                    continue;
                }
                // `n` is the tile it goes to.
                let to = w.mid(t.n as usize);
                if (to - t.p).flat().len() < 0.15 {
                    let at = t.n as usize;
                    let i = w.live().into_iter().min_by(|a, b| (w.h[*a].p - t.p).len().total_cmp(&(w.h[*b].p - t.p).len()));
                    let hunt = i.and_then(|i| w.cell(w.h[i].p)).filter(|_| w.chance(0.6));
                    let next = hunt.and_then(|c| w.route(at, |c| w.grid[c] == 0, |x| x == c));
                    let free: Vec<usize> = w.next_to(at).into_iter().filter(|c| w.grid[*c] == 0).collect();
                    let k = w.pick(free.len());
                    w.things[n].n = next.filter(|c| *c != at).or(free.get(k).copied()).unwrap_or(at) as i32;
                }
                let to = w.mid(w.things[n].n as usize);
                w.things[n].v = (to - t.p).flat().unit() * (2.6 + w.secs() * 0.012);
                for i in w.live() {
                    if w.h[i].stun < -45 && (w.h[i].p - t.p).flat().len() < 0.75 {
                        w.score(i, -5);
                        w.again(i);
                    }
                }
            }
        },
        bot: |w, i| {
            let Some(at) = w.cell(w.h[i].p) else { return (O, false) };
            let bad: Vec<usize> = w.of(2).flat_map(|t| w.cell(t.p).into_iter().chain([t.n as usize])).collect();
            let mut dots = vec![false; w.grid.len()];
            w.of(1).filter_map(|t| w.cell(t.p)).for_each(|c| dots[c] = true);
            let wary = w.h[i].skill > 0.45;
            let n = w.route(at, |c| w.grid[c] == 0 && !(wary && bad.contains(&c)), |c| dots[c]);
            (w.to(i, w.mid(n.unwrap_or(at))), false)
        },
    },
    Mini {
        id: "ducks", name: "Duck parade", about: "Longer rows count more", how: "Ducklings follow you. Bring them home: 1, 3, 6, 10 points for 1, 2, 3, 4.", goal: Most, secs: 55,
        start: |w| {
            (w.floor, w.theme) = (Floor::Disc(7.6), 4);
            bases(w, 6.3);
            w.view(v(0.0, 0.0, 0.3), v(7.8, 0.8, 7.4), 0.95);
        },
        tick: |w| {
            if w.of(1).count() < w.more(9) && w.t % w.often(14) == 0 {
                let p = dir(w.rnd() * TAU) * (1.0 + w.rnd() * 3.5);
                w.add(ball(1, p.at(0.28), 0.28, GOLD));
            }
            w.walk();
            for i in w.live() {
                let p = w.h[i].p;
                if p.flat().len() > 7.3 {
                    w.h[i].p = p.flat().unit() * 7.3;
                }
                let mut row: Vec<usize> = (0..w.things.len()).filter(|n| w.things[*n].k == 1 && w.things[*n].o == i).collect();
                row.sort_by_key(|n| w.things[*n].n);
                // Others can take the last ones.
                for n in 0..w.things.len() {
                    let t = &w.things[n];
                    if t.k == 1 && t.o != i && (t.p - p).flat().len() < 0.75 && t.age > 20 {
                        let k = row.len() as i32;
                        let t = &mut w.things[n];
                        (t.o, t.n, t.age) = (i, k + 1, 0);
                        row.push(n);
                    }
                }
                let mut before = p;
                for n in &row {
                    let t = &mut w.things[*n];
                    let d = (before - t.p).flat();
                    t.v = if d.len() > 0.6 { d.unit() * (d.len() * 5.0).min(7.0) } else { O };
                    before = t.p;
                }
                let home = w.of(50).find(|b| b.o == i).map_or(O, |b| b.p);
                if !row.is_empty() && (p - home).flat().len() < 1.2 {
                    let k = row.len() as i32;
                    row.iter().for_each(|n| w.things[*n].gone = true);
                    w.score(i, k * (k + 1) / 2);
                }
            }
        },
        bot: |w, i| {
            let home = w.of(50).find(|b| b.o == i).map_or(O, |b| b.p);
            let have = w.of(1).filter(|t| t.o == i).count();
            let late = w.t > (w.mini.secs - 6) * HZ;
            if have as f32 >= 0.9 + w.h[i].skill * 2.0 || late && have > 0 {
                return (w.to(i, home), false);
            }
            (best(w, i, 1, |t| if t.o == i { 0.0 } else { 1.0 }).map_or(O, |p| w.to(i, p)), false)
        },
    },
    Mini {
        id: "skydive", name: "Skydive", about: "Through the rings", how: "Steer through the rings while you fall. Small rings count more.", goal: Most, secs: 45,
        start: |w| {
            (w.floor, w.theme) = (Floor::None, 0);
            w.view(v(0.0, -1.0, 0.0), v(6.8, 1.0, 5.4), 1.25);
            w.ring(3.0);
        },
        tick: |w| {
            if w.t % 28 == 5 {
                let n = [1, 1, 2, 3][w.pick(4)];
                let p = v(w.both(5.0), -34.0, w.both(4.0));
                let r = 2.0 - 0.4 * n as f32;
                w.add(body(1, Shape::Ring, p, v(r * 2.0, 3.0, r * 2.0), [GREEN, GREEN, ORANGE, RED][n as usize]).n(n).a(r).v(v(0.0, 11.0 + w.secs() * 0.1, 0.0)));
            }
            if w.t % 9 == 0 {
                let p = v(w.both(9.0), -38.0, w.both(8.0));
                w.add(ball(2, p, 0.7, WHITE).v(v(0.0, 15.0, 0.0)));
            }
            for i in w.live() {
                let h = &mut w.h[i];
                h.v = h.v.mix(h.i.d * 6.5, 0.1);
                h.p = v((h.p.x + h.v.x * DT).clamp(-6.0, 6.0), 0.0, (h.p.z + h.v.z * DT).clamp(-4.8, 4.8));
            }
            w.shove();
            for n in 0..w.things.len() {
                let t = w.things[n].clone();
                w.things[n].gone = t.p.y > 5.0;
                if t.k == 1 && t.p.y <= 0.0 && t.p.y + t.v.y * DT > 0.0 {
                    for i in w.live() {
                        if (w.h[i].p - t.p).flat().len() < t.a {
                            w.score(i, t.n);
                        }
                    }
                }
            }
        },
        bot: |w, i| {
            let sight = -10.0 - 22.0 * w.h[i].skill;
            let t = w.of(1).filter(|t| t.p.y < 0.0 && t.p.y > sight).max_by(|a, b| a.p.y.total_cmp(&b.p.y));
            let off = dir(i as f32 * 2.0) * (0.5 + (1.0 - w.h[i].skill) * 0.9);
            (t.map_or(O, |t| w.to(i, t.p + off)), false)
        },
    },
    Mini {
        id: "tails", name: "Steal the tail", about: "Watch your back", how: "Touch others from behind to pull their tail. Button: a dash.", goal: Most, secs: 45,
        start: |w| {
            let k = w.big();
            field(w, 6.8 * k, 5.2 * k, 0);
            w.view(v(0.0, 0.0, 0.4), v(7.4 * k, 1.0, 6.2 * k), 0.9);
            w.ring(4.3 * k);
        },
        tick: |w| {
            w.dash(6.0);
            w.push = false;
            w.walk();
            for (i, j) in w.shove() {
                for (a, b) in [(i, j), (j, i)] {
                    let q = (w.h[b].p - w.h[a].p).flat().unit();
                    if w.h[b].c <= 0.0 && w.h[b].face.dot(q) > 0.45 && w.h[a].face.dot(q) > 0.3 {
                        w.score(a, 1);
                        w.h[b].c = 75.0;
                        let d = w.h[b].face * 5.0;
                        w.h[b].v += d;
                    }
                }
            }
            w.h.iter_mut().for_each(|h| h.c -= 1.0);
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let prey = w.live().into_iter().filter(|j| *j != i && w.h[*j].c < 20.0).min_by(|a, b| (w.h[*a].p - p).len().total_cmp(&(w.h[*b].p - p).len()));
            let Some(j) = prey else { return (w.stroll(i, 4.0), false) };
            let q = w.h[j].p - w.h[j].face * 0.9;
            let behind = (w.h[j].p - p).flat().unit().dot(w.h[j].face) > 0.5;
            if w.h[i].skill < 0.6 && w.t / 40 % 3 == i as i32 % 3 {
                return (w.stroll(i, 4.0), false);
            }
            (if behind { w.to(i, w.h[j].p) } else { w.to(i, q + w.h[j].face.side() * 0.8) }, behind && (w.h[j].p - p).len() < 2.5 && w.chance(0.02 + 0.16 * w.h[i].skill))
        },
    },
    Mini {
        id: "road", name: "Cross the road", about: "There and back, again and again", how: "Every crossing counts 1. Cars throw you back.", goal: Most, secs: 55,
        start: |w| {
            (w.floor, w.fence, w.theme, w.push, w.speed) = (Floor::Rect(8.0, 6.0), Some((7.5, 5.8)), 6, false, 4.2);
            w.squeeze(5.4, 2.0, 7.0);
            (0..5).for_each(|k| w.add(cube(5, v(0.0, 0.02, k as f32 * 2.0 - 4.0), v(20.0, 0.05, 1.8), ROAD)));
            w.view(v(0.0, 0.0, 0.2), v(8.0, 0.8, 6.0), 0.95);
            w.s = [1.0, 14.0, 5.0, 22.0, 9.0, 0.0, 0.0, 0.0];
        },
        tick: |w| {
            for k in 0..5 {
                w.s[k] -= 1.0;
                if w.s[k] <= 0.0 {
                    let s = [3.2, -4.4, 5.6, -3.8, 6.4][k] * (1.0 + w.secs() * 0.007);
                    w.s[k] = (150.0 + w.rnd() * 110.0) / s.abs();
                    let c: Color32 = [RED, BLUE, GOLD, VIOLET, WHITE][w.pick(5)];
                    let long = 1.7 + w.pick(3) as f32 * 0.6;
                    w.add(cube(1, v(-11.0 * s.signum(), 0.5, k as f32 * 2.0 - 4.0), v(long, 0.9, 1.05), c).v(v(s, 0.0, 0.0)));
                }
            }
            w.things.iter_mut().for_each(|t| t.gone |= t.p.x.abs() > 12.0);
            w.walk();
            for i in w.live() {
                let p = w.h[i].p;
                if w.of(1).any(|t| (t.p.x - p.x).abs() < t.d.x / 2.0 + 0.3 && (t.p.z - p.z).abs() < 0.72) {
                    w.burst(p, SEATS[i]);
                    let z = if w.h[i].k == 0 { 5.4 } else { -5.4 };
                    (w.h[i].p, w.h[i].v) = (v(p.x, 0.0, z), O);
                    w.stun(i, 22);
                } else if (w.h[i].k == 0 && p.z < -5.1) || (w.h[i].k == 1 && p.z > 5.1) {
                    w.h[i].k = 1 - w.h[i].k;
                    w.score(i, 1);
                }
            }
        },
        bot: |w, i| {
            let p = w.h[i].p;
            let s = if w.h[i].k == 0 { -1.0 } else { 1.0 };
            // On a road there is no waiting; between two it looks at the next one.
            let on = (0..5).any(|k| (k as f32 * 2.0 - 4.0 - p.z).abs() < 0.76);
            let next = (0..5).map(|k| k as f32 * 2.0 - 4.0).filter(|c| (c - p.z) * s > 0.5).min_by(|a, b| (a - p.z).abs().total_cmp(&(b - p.z).abs()));
            // Good ones know how small a gap is enough.
            let care = 0.95 - 0.42 * w.h[i].skill;
            let free = next.is_none_or(|c| !w.of(1).any(|t| (t.p.z - c).abs() < 0.5 && { let x = (p.x - t.p.x) * t.v.x.signum(); x > -t.d.x / 2.0 - 0.5 && x < t.d.x / 2.0 + 0.4 + t.v.x.abs() * care }));
            (if on || free { v(0.0, 0.0, s) } else { O }, false)
        },
    },
];
