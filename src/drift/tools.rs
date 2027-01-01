//! What the race is drawn with: an eye, and triangles that go into one list from far to near, so that it needs
//! nothing special from the graphics card.

use super::art::{self as art, Place, noise, smooth};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, epaint::Vertex, pos2, vec2};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    pub fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    pub fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn unit(self) -> V {
        self * (1.0 / self.dot(self).sqrt().max(1e-9))
    }
}

/// Towards the sun, which stands behind at the left.
pub const SUN: V = V(-0.55, 0.63, -0.55);
pub type Rgb = [f32; 3];
pub fn light(n: V) -> Rgb {
    let (s, sky) = (n.dot(SUN).max(0.0), 0.62 + 0.38 * n.1);
    [0.30 * sky + 0.98 * s, 0.35 * sky + 0.90 * s, 0.44 * sky + 0.74 * s]
}
pub fn tint(a: Rgb, b: Rgb) -> Rgb {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
pub fn color(c: Rgb, a: f32) -> Color32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(b(c[0]), b(c[1]), b(c[2]), (a * 255.0 + 0.5) as u8)
}
/// How much of the haze lies before something.
pub fn haze(far: f32) -> f32 {
    1.0 - (-(far - 15.0).max(0.0) / 190.0).exp()
}

/// What a biome looks like: its ground, what is worn into that, its grass, its dust, and the colour of its light.
pub struct Looks {
    pub base: [Place; 2],
    /// Two colours that take turns.
    pub own: [Rgb; 2],
    pub path: f32,
    pub dirt: Rgb,
    pub tufts: f32,
    pub grass: Rgb,
    pub dust: Rgb,
    pub sky: Rgb,
    /// How bright all that stands there is.
    pub shade: Rgb,
}
const GREEN: [Place; 2] = [art::GRASS, art::GRASS_FAR];
pub const LOOKS: [Looks; 12] = [
    Looks { base: GREEN, own: [[0.44, 0.52, 0.19], [0.70, 0.62, 0.29]], path: 1.0, dirt: [0.74, 0.6, 0.44], tufts: 1.0, grass: [0.77, 0.84, 0.51], dust: [0.8, 0.72, 0.6], sky: [1.0, 1.0, 1.0], shade: PLAIN },
    Looks { base: GREEN, own: [[0.66, 0.42, 0.16], [0.80, 0.60, 0.24]], path: 0.8, dirt: [0.62, 0.45, 0.32], tufts: 0.6, grass: [1.0, 0.76, 0.4], dust: [0.74, 0.6, 0.46], sky: [1.0, 0.92, 0.82], shade: PLAIN },
    Looks { base: art::SAND, own: [[0.93, 0.74, 0.48], [1.0, 0.84, 0.60]], path: 0.0, dirt: [0.0; 3], tufts: 0.06, grass: [1.0, 0.86, 0.5], dust: [0.94, 0.8, 0.58], sky: [1.0, 0.90, 0.74], shade: PLAIN },
    Looks { base: art::SNOW, own: [[1.22, 1.27, 1.34], [1.34, 1.36, 1.38]], path: 0.25, dirt: [0.66, 0.62, 0.6], tufts: 0.07, grass: [0.85, 0.85, 0.75], dust: [0.95, 0.97, 1.0], sky: [0.93, 0.96, 1.0], shade: PLAIN },
    Looks { base: GREEN, own: [[0.24, 0.44, 0.13], [0.38, 0.54, 0.18]], path: 0.8, dirt: [0.56, 0.38, 0.25], tufts: 1.5, grass: [0.5, 0.82, 0.36], dust: [0.62, 0.5, 0.38], sky: [0.88, 1.0, 0.90], shade: PLAIN },
    Looks { base: art::ASH, own: [[1.0, 0.94, 0.9], [1.15, 1.08, 1.05]], path: 0.0, dirt: [0.0; 3], tufts: 0.0, grass: [0.0; 3], dust: [0.4, 0.36, 0.35], sky: [0.70, 0.46, 0.40], shade: PLAIN },
    // Cherry blossom, savanna, night, red planet, swamp and beach.
    Looks { base: GREEN, own: [[0.50, 0.62, 0.27], [0.80, 0.68, 0.52]], path: 0.35, dirt: [0.86, 0.62, 0.62], tufts: 0.0, grass: [0.0; 3], dust: [0.92, 0.78, 0.8], sky: [1.08, 0.95, 1.02], shade: PLAIN },
    Looks { base: GREEN, own: [[0.84, 0.66, 0.28], [1.0, 0.80, 0.42]], path: 1.0, dirt: [0.84, 0.5, 0.3], tufts: 0.0, grass: [0.0; 3], dust: [0.86, 0.66, 0.44], sky: [1.1, 0.94, 0.72], shade: [1.05, 1.0, 0.9] },
    Looks { base: GREEN, own: [[0.10, 0.15, 0.16], [0.14, 0.18, 0.18]], path: 0.6, dirt: [0.15, 0.15, 0.19], tufts: 0.0, grass: [0.0; 3], dust: [0.28, 0.3, 0.38], sky: [0.15, 0.19, 0.34], shade: [0.3, 0.36, 0.52] },
    Looks { base: art::SAND, own: [[0.84, 0.36, 0.20], [1.0, 0.48, 0.28]], path: 0.0, dirt: [0.0; 3], tufts: 0.0, grass: [0.0; 3], dust: [0.86, 0.46, 0.3], sky: [1.0, 0.66, 0.5], shade: [1.0, 0.86, 0.78] },
    Looks { base: GREEN, own: [[0.24, 0.31, 0.15], [0.34, 0.34, 0.19]], path: 1.0, dirt: [0.27, 0.25, 0.19], tufts: 0.0, grass: [0.0; 3], dust: [0.42, 0.42, 0.34], sky: [0.62, 0.72, 0.62], shade: [0.74, 0.82, 0.72] },
    Looks { base: art::SAND, own: [[1.0, 0.82, 0.62], [1.1, 0.92, 0.72]], path: 0.0, dirt: [0.0; 3], tufts: 0.0, grass: [0.0; 3], dust: [0.96, 0.84, 0.68], sky: [1.2, 0.8, 0.64], shade: [1.08, 0.94, 0.82] },
];
pub fn between(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
pub struct Eye {
    pub at: V,
    right: V,
    up: V,
    pub front: V,
    pub zoom: f32,
    mid: Pos2,
}
impl Eye {
    /// From one place to another.
    pub fn to(at: V, to: V, zoom: f32, mid: Pos2) -> Eye {
        let front = (to - at).unit();
        let right = V(front.2, 0.0, -front.0).unit();
        Eye { at, right, up: front.cross(right), front, zoom, mid }
    }
    /// The sky behind everything. `turn`: how many pixels of its picture a radian takes.
    pub fn sky(&self, paint: &Painter, r: Rect, picture: &TextureHandle, air: Rgb, turn: f32) {
        // It turns with the eye.
        let (yaw, tilt) = (self.front.0.atan2(self.front.2), self.front.1.asin());
        let uv = |p: Pos2| {
            let d = (p - self.mid) / self.zoom;
            pos2(((d.x.atan() + yaw) * turn + art::SKY[0] as f32 / 2.0) / art::SKY[0] as f32, ((d.y.atan() - tilt) * turn + art::SKY_LINE).clamp(1.0, art::SKY[1] as f32 - 2.0) / art::SKY[1] as f32)
        };
        let mut sky = Mesh::with_texture(picture.id());
        let (nx, ny) = (12, 10);
        for j in 0..=ny {
            for i in 0..=nx {
                let pos = r.min + r.size() * vec2(i as f32 / nx as f32, j as f32 / ny as f32);
                sky.vertices.push(Vertex { pos, uv: uv(pos), color: color(air, 1.0) });
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                let a = j * (nx + 1) + i;
                sky.indices.extend([a, a + 1, a + nx + 2, a, a + nx + 2, a + nx + 1]);
            }
        }
        paint.add(Shape::mesh(sky));
    }
    pub fn far(&self, p: V) -> f32 {
        (p - self.at).dot(self.front)
    }
    /// Where a point is on the screen, and the pixels for a metre there.
    pub fn see(&self, p: V) -> Option<(Pos2, f32)> {
        let d = p - self.at;
        let z = d.dot(self.front);
        (z > 0.35).then(|| {
            let s = self.zoom / z;
            (self.mid + vec2(d.dot(self.right), -d.dot(self.up)) * s, s)
        })
    }
}

/// One uneven ball: its corners, which way each looks, and its triangles.
pub struct Ball {
    at: Vec<V>,
    out: Vec<V>,
    faces: Vec<[usize; 3]>,
}
fn bumpy(p: V, seed: u32) -> f32 {
    let n = |k: f32, s: u32| (noise(p.0 * k + 9.0, p.1 * k + p.2 * k * 0.7 + 5.0, 0, s) + noise(p.2 * k + 3.0, p.1 * k - p.0 * k * 0.6 + 8.0, 0, s + 1)) * 0.5;
    1.0 + (n(1.3, seed) - 0.5) * 0.62 + (n(3.1, seed + 2) - 0.5) * 0.24 + (n(7.0, seed + 4) - 0.5) * 0.09
}
impl Ball {
    pub fn new(fine: u32, seed: u32) -> Ball {
        let g = 1.618_034;
        let mut at: Vec<V> = [(-1.0, g, 0.0), (1.0, g, 0.0), (-1.0, -g, 0.0), (1.0, -g, 0.0), (0.0, -1.0, g), (0.0, 1.0, g), (0.0, -1.0, -g), (0.0, 1.0, -g), (g, 0.0, -1.0), (g, 0.0, 1.0), (-g, 0.0, -1.0), (-g, 0.0, 1.0)]
            .map(|(x, y, z)| V(x, y, z).unit())
            .to_vec();
        let mut faces: Vec<[usize; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
        for _ in 0..fine {
            let mut known = std::collections::HashMap::new();
            let mut next = vec![];
            for [a, b, c] in faces {
                let mut mid = |i: usize, j: usize| {
                    *known.entry((i.min(j), i.max(j))).or_insert_with(|| {
                        at.push((at[i] + at[j]).unit());
                        at.len() - 1
                    })
                };
                let (x, y, z) = (mid(a, b), mid(b, c), mid(c, a));
                next.extend([[a, x, z], [b, y, x], [c, z, y], [x, y, z]]);
            }
            faces = next;
        }
        at.iter_mut().for_each(|p| *p = *p * bumpy(*p, seed));
        let mut out = vec![V::default(); at.len()];
        for f in &faces {
            let n = (at[f[1]] - at[f[0]]).cross(at[f[2]] - at[f[0]]);
            f.iter().for_each(|i| out[*i] = out[*i] + n);
        }
        // Seen from outside, each has to look away from the middle.
        for (n, p) in out.iter_mut().zip(&at) {
            *n = if n.dot(*p) < 0.0 { *n * -1.0 } else { *n }.unit();
        }
        Ball { at, out, faces }
    }
}

/// Which way a thing is turned: where its three sides point.
#[derive(Clone, Copy)]
pub struct Turn(pub [V; 3]);
impl Turn {
    pub fn yaw(a: f32) -> Turn {
        let (s, c) = a.sin_cos();
        Turn([V(c, 0.0, -s), V(0.0, 1.0, 0.0), V(s, 0.0, c)])
    }
    pub fn of(&self, p: V) -> V {
        self.0[0] * p.0 + self.0[1] * p.1 + self.0[2] * p.2
    }
}

/// A flat side of something built: its corners in a row, and its picture.
#[derive(Clone)]
pub struct Side {
    pub at: [V; 4],
    look: Place,
    /// How often the picture is repeated, at most once in each direction.
    part: [f32; 2],
    pub own: Rgb,
}
pub fn side(at: [V; 4], look: Place, part: [f32; 2], own: Rgb) -> Side {
    Side { at, look, part, own }
}
pub const PLAIN: Rgb = [1.0; 3];
pub fn block(out: &mut Vec<Side>, a: V, b: V, look: Place, scale: f32, own: Rgb) {
    let p = |x: bool, y: bool, z: bool| V(if x { b.0 } else { a.0 }, if y { b.1 } else { a.1 }, if z { b.2 } else { a.2 });
    // Long walls take the picture several times.
    let n = ((b.0 - a.0).max(b.2 - a.2) * scale).ceil().max(1.0);
    if n > 1.0 {
        let (long, step) = ((b.0 - a.0) >= (b.2 - a.2), V((b.0 - a.0) / n, 0.0, (b.2 - a.2) / n));
        for i in 0..n as i32 {
            let i = i as f32;
            let (from, to) = if long { (V(a.0 + step.0 * i, a.1, a.2), V(a.0 + step.0 * (i + 1.0), b.1, b.2)) } else { (V(a.0, a.1, a.2 + step.2 * i), V(b.0, b.1, a.2 + step.2 * (i + 1.0))) };
            block(out, from, to, look, scale, own);
        }
        return;
    }
    let (w, h, d) = ((b.0 - a.0) * scale, (b.1 - a.1) * scale, (b.2 - a.2) * scale);
    let (t, f) = (true, false);
    out.push(side([p(f, t, f), p(t, t, f), p(t, f, f), p(f, f, f)], look, [w, h], own));
    out.push(side([p(t, t, t), p(f, t, t), p(f, f, t), p(t, f, t)], look, [w, h], own));
    out.push(side([p(f, t, t), p(f, t, f), p(f, f, f), p(f, f, t)], look, [d, h], own));
    out.push(side([p(t, t, f), p(t, t, t), p(t, f, t), p(t, f, f)], look, [d, h], own));
    out.push(side([p(f, t, t), p(t, t, t), p(t, t, f), p(f, t, f)], look, [w, d], own));
    out.push(side([p(f, f, f), p(t, f, f), p(t, f, t), p(f, f, t)], look, [w, d], own));
}

pub struct Draw<'a> {
    pub eye: &'a Eye,
    pub mesh: Mesh,
    pub dist: f32,
}
pub fn inside(p: Place, u: f32, v: f32) -> Pos2 {
    pos2((p[0] + p[2] * u) / art::SIZE[0] as f32, (p[1] + p[3] * v) / art::SIZE[1] as f32)
}
impl Draw<'_> {
    pub fn quad(&mut self, at: [Pos2; 4], uv: [Pos2; 4], c: [Color32; 4]) {
        let n = self.mesh.vertices.len() as u32;
        self.mesh.vertices.extend((0..4).map(|i| Vertex { pos: at[i], uv: uv[i], color: c[i] }));
        self.mesh.indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    /// A picture that always faces the eye. `lean` turns it around its foot.
    pub fn sprite(&mut self, foot: V, wide: f32, high: f32, look: Place, lean: f32, c: Color32) {
        let Some((p, s)) = self.eye.see(foot) else { return };
        let (w, h) = (wide * s / 2.0, high * s);
        if h < 0.7 || p.x + w + h < self.mesh_left() || p.x - w - h > self.mesh_right() {
            return;
        }
        let (sin, cos) = lean.sin_cos();
        let q = [(-w, -h), (w, -h), (w, 0.0), (-w, 0.0)].map(|(x, y)| p + vec2(x * cos - y * sin, x * sin + y * cos));
        // Half a pixel less, so that no neighbour shows.
        let (a, b) = (0.5 / look[2], 0.5 / look[3]);
        self.quad(q, [inside(look, a, b), inside(look, 1.0 - a, b), inside(look, 1.0 - a, 1.0 - b), inside(look, a, 1.0 - b)], [c; 4]);
    }
    fn mesh_left(&self) -> f32 {
        self.eye.mid.x * 2.0 - self.mesh_right()
    }
    fn mesh_right(&self) -> f32 {
        self.eye.mid.x + self.eye.zoom * 1.1
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ball(&mut self, b: &Ball, mid: V, size: V, turn: Turn, look: Place, own: Rgb, a: f32) {
        let eye = self.eye;
        let spots: Vec<_> = b.at.iter().map(|p| eye.see(mid + turn.of(V(p.0 * size.0, p.1 * size.1, p.2 * size.2))).map(|p| p.0)).collect();
        for f in &b.faces {
            let [Some(p), Some(q), Some(r)] = f.map(|i| spots[i]) else { continue };
            let (d, e) = (q - p, r - p);
            // Only the front.
            if (d.x * e.y - d.y * e.x) * if flipped(b, f) { -1.0 } else { 1.0 } <= 0.0 {
                continue;
            }
            let n = b.out[f[0]] + b.out[f[1]] + b.out[f[2]];
            // On the large rock, the pictures from the three sides run into each other.
            if b.faces.len() > 3000 {
                for axis in 0..3 {
                    let part = f.map(|i| {
                        let n = b.out[i];
                        let w = [n.0, n.1, n.2].map(|v| v.abs().powi(4));
                        w[axis] / w[..=axis].iter().sum::<f32>().max(1e-6)
                    });
                    if axis > 0 && part.iter().all(|a| *a < 0.02) {
                        continue;
                    }
                    let first = self.mesh.vertices.len() as u32;
                    for ((i, pos), part) in f.iter().zip([p, q, r]).zip(part) {
                        let o = b.at[*i];
                        let (u, w) = [(o.1, o.2), (o.0, o.2), (o.0, o.1)][axis];
                        let shade = 0.66 + 0.34 * smooth(-0.9, 0.35, turn.of(o).1);
                        let c = tint(own, light(turn.of(b.out[*i]))).map(|k| k * shade);
                        self.mesh.vertices.push(Vertex { pos, uv: inside(look, (u * 0.38 + 0.5).clamp(0.0, 1.0), (w * 0.38 + 0.5).clamp(0.0, 1.0)), color: color(c, if axis == 0 { a } else { a * part }) });
                    }
                    self.mesh.indices.extend([first, first + 1, first + 2]);
                }
                continue;
            }
            let first = self.mesh.vertices.len() as u32;
            for (i, pos) in f.iter().zip([p, q, r]) {
                let (o, v) = (b.at[*i], b.out[*i]);
                // The picture is laid on from the side that the triangle looks to.
                let (u, w) = if n.0.abs() > n.1.abs() && n.0.abs() > n.2.abs() { (o.1, o.2) } else if n.1.abs() > n.2.abs() { (o.0, o.2) } else { (o.0, o.1) };
                let world = turn.of(v);
                // Darker below, where the ground is close.
                let shade = 0.66 + 0.34 * smooth(-0.9, 0.35, turn.of(o).1);
                let c = tint(own, light(world)).map(|k| k * shade);
                self.mesh.vertices.push(Vertex { pos, uv: inside(look, (u * 0.38 + 0.5).clamp(0.0, 1.0), (w * 0.38 + 0.5).clamp(0.0, 1.0)), color: color(c, a) });
            }
            self.mesh.indices.extend([first, first + 1, first + 2]);
        }
    }
    /// `stands`: it is darker at its foot.
    pub fn built(&mut self, sides: &[Side], foot: V, turn: Turn, stands: bool, a: f32) {
        let mut all: Vec<_> = sides
            .iter()
            .filter_map(|s| {
                let w = s.at.map(|p| foot + turn.of(p));
                let n = (w[1] - w[0]).cross(w[3] - w[0]).unit();
                let mid = (w[0] + w[1] + w[2] + w[3]) * 0.25;
                (n.dot(self.eye.at - mid) > 0.0).then(|| (self.eye.far(mid), s, w, n))
            })
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, s, w, n) in all {
            let [Some(p), Some(q), Some(r), Some(t)] = w.map(|p| self.eye.see(p).map(|p| p.0)) else { continue };
            let c = tint(s.own, light(n));
            let low = w.iter().map(|p| p.1).fold(f32::MAX, f32::min);
            // Darker near the ground.
            let c4 = w.map(|p| color(c.map(|k| k * if stands && low - foot.1 < 0.3 && p.1 - foot.1 < 0.3 { 0.62 } else { 1.0 }), a));
            let (u, v) = (s.part[0].min(1.0), s.part[1].min(1.0));
            self.quad([p, q, r, t], [inside(s.look, 0.0, 0.0), inside(s.look, u, 0.0), inside(s.look, u, v), inside(s.look, 0.0, v)], c4);
        }
    }
}
/// Whether the corners of a triangle run the other way round.
fn flipped(b: &Ball, f: &[usize; 3]) -> bool {
    (b.at[f[1]] - b.at[f[0]]).cross(b.at[f[2]] - b.at[f[0]]).dot(b.at[f[0]]) < 0.0
}

/// A plant that grows in a biome: its picture, how wide it is for its height, and that. `k` and `own` are its own numbers.
pub fn wild(here: usize, k: f32, high: f32, own: f32) -> ([Place; 2], f32, f32) {
    match here {
        2 => (art::CACTUS, 0.667, high * 0.5),
        3 => (art::SNOW_PINE, 0.5, high),
        5 => (art::DEAD, 0.6, high * 0.8),
        6 if k < 0.72 => (art::CHERRY, 0.8, high * 0.95),
        7 if k < 0.62 => (art::ACACIA, 1.333, high * 0.85),
        7 => (art::BUSH[1], 1.3, 1.0 + own),
        9 => (art::DEAD, 0.6, high * 0.5),
        10 if k < 0.5 => (art::DEAD, 0.6, high),
        10 if k < 0.85 => (art::LEAFY, 0.8, high * 1.1),
        11 => (art::PALM, 0.625, high * 1.1),
        1 if k < 0.75 => (art::AUTUMN, 0.8, high * 0.9),
        4 if k < 0.55 => (art::PALM, 0.625, high * 1.05),
        4 if k < 0.85 => (art::LEAFY, 0.8, high),
        _ if k < 0.42 => (art::PINE[0], 0.5, high),
        _ if k < 0.74 => (art::PINE[1], 0.5, high),
        _ if k < 0.88 => (art::LEAFY, 0.8, high * 0.85),
        _ => (art::BUSH[(k > 0.94) as usize], 1.3, 1.0 + own),
    }
}
/// The picture of a plant for so many pixels of height.
pub fn sized(look: [Place; 2], high: f32) -> Place {
    if high < look[0][3] * 0.36 { look[1] } else { look[0] }
}
/// Darker at the rim, as in a photo.
pub fn rim(paint: &Painter, r: Rect) {
    let mut rim = Mesh::default();
    let (c, edge) = (Color32::TRANSPARENT, Color32::from_black_alpha(60));
    for (a, b, c0, c1) in [(r.left_top(), r.right_top() + vec2(0.0, r.height() * 0.16), edge, c), (r.left_bottom() - vec2(0.0, r.height() * 0.2), r.right_bottom(), c, edge)] {
        let n = rim.vertices.len() as u32;
        for (x, y, c) in [(a.x, a.y, c0), (b.x, a.y, c0), (b.x, b.y, c1), (a.x, b.y, c1)] {
            rim.colored_vertex(pos2(x, y), c);
        }
        rim.indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    paint.add(Shape::mesh(rim));
}
