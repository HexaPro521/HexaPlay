//! The race in three dimensions, drawn like the hill of the rolling rock: one list of triangles from far to near.
//! Here the eye looks in every direction, so the ground lies in strips before it, and all that is flat on
//! the ground is cut along these strips.

use super::art::{self as art, HAZE, fbm, hash, noise, smooth};
use super::tools::{Ball, Draw, Eye, LOOKS, Looks, PLAIN, Rgb, SUN, Side, Turn, V, between, block, color, haze, inside, light, rim, side, sized, tint, wild};
use super::rules::{Car, Kind, PAD, ROOM, Race, Ramp, Thing, Track, right};
use super::tracks::Level;
use eframe::egui::{Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, TextureWrapMode, Vec2, epaint::Vertex, pos2, vec2};

/// The colour of a car: that of its player, as paint.
pub fn paint_of(i: usize) -> Rgb {
    let c = crate::theme::SEATS[i % crate::theme::MOST];
    [c.r(), c.g(), c.b()].map(|v| (v as f32 / 255.0).powf(1.7))
}
/// The kerb beside the road.
const KERB: f32 = 0.8;
/// How far one sees, and where the first strip begins.
pub const SIGHT: f32 = 250.0;
const NEAR: f32 = 1.6;

/// How high the ground is.
pub fn height(l: &Level, x: f32, z: f32) -> f32 {
    l.hills * 2.0 * (fbm(x / 120.0 + 31.0, z / 120.0 + 7.0, 0, 2, 900 + l.biome as u32) - 0.5) + l.lift.as_ref().map_or(0.0, |g| g.at(x, z))
}
fn normal(l: &Level, x: f32, z: f32) -> V {
    let d = 1.0;
    V(height(l, x - d, z) - height(l, x + d, z), 2.0 * d, height(l, x, z - d) - height(l, x, z + d)).unit()
}

/// Smoke behind the wheels.
pub struct Puff {
    pub at: V,
    pub age: f32,
    pub big: f32,
    pub own: Rgb,
}
/// A piece of a black line on the road: where it is, and which way it goes.
#[derive(Clone, Copy)]
pub struct Skid {
    pub from: [f32; 2],
    pub to: [f32; 2],
}

/// A spark of a crash.
pub struct Bit {
    pub at: V,
    pub go: V,
    pub age: f32,
    pub size: f32,
    pub own: Rgb,
}
impl Bit {
    /// So many seconds it can be seen.
    pub const LASTS: f32 = 0.55;
    pub fn step(&mut self, l: &Level, dt: f32) {
        self.age += dt;
        self.go.1 -= 9.0 * dt;
        self.at = self.at + self.go * dt;
        let low = height(l, self.at.0, self.at.2) + 0.04;
        if self.at.1 < low {
            self.at.1 = low;
            self.go = V(self.go.0 * 0.7, self.go.1.abs() * 0.4, self.go.2 * 0.7);
        }
    }
}
/// Where a corner of the body is once the car has dents before, behind, left and right.
fn dented(p: V, d: &[f32; 4]) -> V {
    if d.iter().all(|d| *d < 0.02) {
        return p;
    }
    // Shared corners get the same number, so that no gaps open.
    let h = |k: i32| hash((p.0 * 50.0).round() as i32 * 31 + (p.1 * 50.0).round() as i32, (p.2 * 50.0).round() as i32, k as u32);
    let mut q = p;
    let (front, rear) = (((p.2 - 0.7) / 1.5).clamp(0.0, 1.0) * d[0], ((-0.9 - p.2) / 1.2).clamp(0.0, 1.0) * d[1]);
    q.2 += rear * (0.15 + h(1) * 0.45) - front * (0.2 + h(2) * 0.6);
    q.1 += (front + rear) * (h(3) - 0.35) * 0.3;
    let wide = (p.0.abs() / 0.95).clamp(0.0, 1.0);
    q.0 -= p.0.signum() * wide * if p.0 < 0.0 { d[2] } else { d[3] } * h(4) * 0.4;
    q
}

struct Prop {
    kind: u8,
    at: [f32; 2],
    own: f32,
    turn: f32,
}
/// What stands around a track.
struct Scene {
    props: Vec<Prop>,
}
impl Scene {
    fn new(l: &Level, t: &Track) -> Scene {
        let level = l.biome;
        let free = l.half + ROOM + 1.6;
        let (mut props, n) = (vec![], t.at.len());
        for i in 0..n {
            let (p, r) = (t.at[i], right(t.dir[i]));
            for k in 0..4 {
                let (a, own) = (hash(i as i32, k, 500 + level as u32), hash(i as i32, k, 530 + level as u32));
                let out = (free + 0.6 + a.powf(1.8) * 75.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
                let j = (hash(i as i32, k, 560) - 0.5) * 2.0;
                let at = [p[0] + r[0] * out + t.dir[i][0] * j, p[1] + r[1] * out + t.dir[i][1] * j];
                // Now and then a house or a tower, with room around it.
                let kind = match hash(i as i32, k, 590 + level as u32) {
                    h if h < 0.018 && l.biome == 9 => 0,
                    h if h < 0.012 => 1,
                    h if h < 0.018 => 2,
                    h if h < 0.62 => 0,
                    _ => continue,
                };
                if t.away(at) > free + if kind > 0 { 2.5 } else { 0.0 } {
                    props.push(Prop { kind, at, own, turn: own * 6.0 });
                }
            }
        }
        // Arrows outside sharp curves.
        for i in (0..n).step_by(6) {
            let b = t.bend[i];
            if b.abs() > 1.0 / 62.0 {
                let (r, out) = (right(t.dir[i]), -b.signum() * (l.half + ROOM + 0.5));
                props.push(Prop { kind: 3, at: [t.at[i][0] + r[0] * out, t.at[i][1] + r[1] * out], own: b.signum(), turn: t.dir[i][0].atan2(t.dir[i][1]) });
            }
        }
        Scene { props }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Body,
    Glass,
    Rear,
    Front,
    Dark,
}
/// The body of a car: quads with the direction of each corner.
struct Shell(Vec<([V; 4], [V; 4], Part)>);
impl Shell {
    fn new() -> Shell {
        // Along the car: place, half width, and how high the sill, the side, the shoulder and the top are, and half of the top.
        const ROWS: [[f32; 7]; 11] = [
            [-2.14, 0.80, 0.36, 0.52, 0.76, 0.80, 0.70],
            [-2.02, 0.91, 0.26, 0.56, 0.86, 0.92, 0.76],
            [-1.55, 0.95, 0.22, 0.58, 0.90, 0.96, 0.74],
            [-0.85, 0.95, 0.20, 0.58, 0.91, 1.28, 0.58],
            [-0.45, 0.94, 0.20, 0.58, 0.90, 1.35, 0.57],
            [0.10, 0.94, 0.20, 0.58, 0.89, 1.33, 0.57],
            [0.90, 0.94, 0.20, 0.56, 0.86, 0.93, 0.72],
            [1.45, 0.94, 0.20, 0.54, 0.79, 0.84, 0.72],
            [1.85, 0.91, 0.21, 0.50, 0.69, 0.73, 0.70],
            [2.08, 0.83, 0.23, 0.45, 0.58, 0.61, 0.66],
            [2.20, 0.68, 0.28, 0.40, 0.50, 0.52, 0.56],
        ];
        let ring = |i: usize| {
            let [z, w, a, b, c, d, t] = ROWS[i];
            [V(-w * 0.94, a, z), V(-w, b, z), V(-w * 0.95, c, z), V(-t, d, z), V(0.0, d + 0.035, z), V(t, d, z), V(w * 0.95, c, z), V(w, b, z), V(w * 0.94, a, z)]
        };
        let at: Vec<_> = (0..ROWS.len()).map(ring).collect();
        let n = at.len();
        let flat = |q: [V; 4]| (q[2] - q[0]).cross(q[3] - q[1]).unit();
        let mut out = vec![[V::default(); 9]; n];
        let mut quads = vec![];
        for i in 0..n - 1 {
            for j in 0..8 {
                let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let p = q.map(|(i, j)| at[i][j]);
                let mut m = flat(p);
                let mid = (p[0] + p[2]) * 0.5;
                // It looks outwards.
                if m.dot(V(mid.0, mid.1 - 0.5, 0.0)) < 0.0 {
                    m = m * -1.0;
                }
                q.iter().for_each(|(i, j)| out[*i][*j] = out[*i][*j] + m);
                let glass = match j {
                    2 | 5 => (2..6).contains(&i),
                    3 | 4 => i == 2 || i == 5,
                    _ => false,
                };
                quads.push((q, if glass { Part::Glass } else if j == 0 || j == 7 { Part::Dark } else { Part::Body }));
            }
        }
        let mut all: Vec<_> = quads.into_iter().map(|(q, part)| (q.map(|(i, j)| at[i][j]), q.map(|(i, j)| out[i][j].unit()), part)).collect();
        for (i, z) in [(0, -1.0), (n - 1, 1.0)] {
            let r = at[i];
            for (q, part) in [([r[0], r[1], r[7], r[8]], Part::Dark), ([r[1], r[2], r[6], r[7]], Part::Body), ([r[2], r[3], r[5], r[6]], Part::Body), ([r[3], r[4], r[4], r[5]], Part::Body)] {
                all.push((q, [V(0.0, 0.15, z).unit(); 4], part));
            }
            let (y0, y1) = if i == 0 { (0.56, 0.72) } else { (0.43, 0.49) };
            for s in [-1.0f32, 1.0] {
                let (a, b, z2) = if i == 0 { (0.36, 0.78, z * 2.165) } else { (0.34, 0.62, z * 2.215) };
                all.push(([V(s * a, y1, z2), V(s * b, y1, z2), V(s * b, y0, z2), V(s * a, y0, z2)], [V(0.0, 0.0, z); 4], if i == 0 { Part::Rear } else { Part::Front }));
            }
        }
        // The wing at the back.
        let mut wing = vec![];
        block(&mut wing, V(-0.84, 1.14, -2.12), V(0.84, 1.18, -1.8), art::WHITE, 0.1, PLAIN);
        block(&mut wing, V(-0.6, 0.86, -2.0), V(-0.54, 1.14, -1.86), art::WHITE, 0.1, PLAIN);
        block(&mut wing, V(0.54, 0.86, -2.0), V(0.6, 1.14, -1.86), art::WHITE, 0.1, PLAIN);
        for (i, s) in wing.into_iter().enumerate() {
            let m = (s.at[1] - s.at[0]).cross(s.at[3] - s.at[0]).unit();
            all.push((s.at, [m; 4], if i < 6 { Part::Body } else { Part::Dark }));
        }
        // Below, which one sees when it has turned over.
        for i in 0..n - 1 {
            all.push(([at[i][8], at[i][0], at[i + 1][0], at[i + 1][8]], [V(0.0, -1.0, 0.0); 4], Part::Dark));
        }
        Shell(all)
    }
}

/// A corner of something flat on the ground: its place, its spot in the picture, its colour and how solid it is.
#[derive(Clone, Copy)]
struct Corner {
    at: V,
    uv: [f32; 2],
    c: Rgb,
    a: f32,
}
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Road,
    /// Lines, shadows and skid marks, from the large picture.
    Mark,
}
/// The strips before the eye, and what lies in each of them.
struct Strips {
    from: V,
    front: V,
    side: V,
    ends: Vec<f32>,
    flat: Vec<Vec<(Layer, Vec<Corner>)>>,
}
impl Strips {
    fn new(eye: &Eye, sight: f32) -> Strips {
        let front = V(eye.front.0, 0.0, eye.front.2).unit();
        let mut ends = vec![NEAR];
        while ends[ends.len() - 1] < sight {
            let z = ends[ends.len() - 1];
            ends.push(z + (z * 0.075).max(0.3));
        }
        let flat = ends.iter().map(|_| vec![]).collect();
        Strips { from: eye.at, front, side: V(front.2, 0.0, -front.0), ends, flat }
    }
    fn deep(&self, p: V) -> f32 {
        (p - self.from).dot(self.front)
    }
    fn find(&self, d: f32) -> usize {
        self.ends.partition_point(|e| *e <= d).saturating_sub(1).min(self.ends.len() - 2)
    }
    fn lay(&mut self, layer: Layer, q: [Corner; 4]) {
        let d = q.map(|c| self.deep(c.at));
        let (min, max) = d.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(*d), m.1.max(*d)));
        if max < NEAR || min > self.ends[self.ends.len() - 1] {
            return;
        }
        for j in self.find(min)..=self.find(max) {
            let (a, b) = (self.ends[j], self.ends[j + 1]);
            if min >= a && max <= b {
                self.flat[j].push((layer, q.to_vec()));
                continue;
            }
            // A strip of the road reaches a little under the next nearer one, or the ground shines through between them.
            let more = if layer == Layer::Road { 0.03 } else { 0.0 };
            // What glows reaches over the farther one, or dark lines stay between its pieces.
            let over = if layer == Layer::Mark && q[0].a > 0.9 { 0.04 } else { 0.0 };
            let near = self.cut(&q, |d| d - a + more);
            let piece = self.cut(&near, |d| b + over - d);
            if piece.len() > 2 {
                self.flat[j].push((layer, piece));
            }
        }
    }
    /// Keeps the part where `f` of the depth is above zero.
    fn cut(&self, q: &[Corner], f: impl Fn(f32) -> f32) -> Vec<Corner> {
        let mut out = Vec::with_capacity(q.len() + 2);
        for i in 0..q.len() {
            let (p, n) = (q[i], q[(i + 1) % q.len()]);
            let (a, b) = (f(self.deep(p.at)), f(self.deep(n.at)));
            if a >= 0.0 {
                out.push(p);
            }
            if (a >= 0.0) != (b >= 0.0) {
                let t = a / (a - b);
                let m = |x: f32, y: f32| x + (y - x) * t;
                out.push(Corner { at: p.at + (n.at - p.at) * t, uv: [m(p.uv[0], n.uv[0]), m(p.uv[1], n.uv[1])], c: between(p.c, n.c, t), a: m(p.a, n.a) });
            }
        }
        out
    }
}

enum Item<'a> {
    Prop(&'a Prop),
    Rail(usize, f32),
    Car(usize),
    /// The best run so far.
    Bit(&'a Bit),
    Puff(&'a Puff),
    Gate,
    /// A gate that gives a boost.
    Arch(&'a Ramp),
    Ramp(&'a Ramp, usize),
    Thing(&'a Thing),
}

/// Near and far pictures of one ground.
type Two = [TextureHandle; 2];
pub struct View {
    atlas: TextureHandle,
    sky: TextureHandle,
    /// Grass, dirt, sand, snow, ash, and the road.
    grounds: [Two; 5],
    road: Two,
    /// From afar, from nearer and from close by.
    stones: [Ball; 3],
    hut: Vec<Side>,
    shell: Shell,
    /// Cone, barrel, tyres and crate.
    things: [Vec<Side>; 4],
    scene: Option<Scene>,
    /// How far one sees. Slow devices see less far.
    pub sight: f32,
}

/// The road: kerbs, lines and asphalt. Across it from left to right, and eight metres along it.
fn road() -> ColorImage {
    let px = (0..256 * 256).map(|i| {
        let (x, y) = ((i % 256) as f32, (i / 256) as f32);
        let edge = x.min(255.0 - x);
        let n = fbm(x / 32.0, y / 32.0, 8, 4, 700);
        let grain = hash(i % 256, i / 256, 701);
        let wear = 0.035 * ((x / 256.0 * std::f32::consts::TAU * 2.0).cos());
        let k = 0.25 + n * 0.12 + grain * 0.07 - wear;
        let mut c = [k, k, k * 1.03];
        if edge < 12.0 {
            let red = (y / 32.0) as i32 % 2 == 0;
            let d = 0.82 + grain * 0.1;
            c = if red { [0.72 * d, 0.1, 0.08] } else { [0.86 * d; 3] };
        } else if (15.0..19.0).contains(&edge) || (edge > 125.5 && y < 110.0) {
            c = [0.74 + grain * 0.1 - n * 0.16; 3];
        }
        color(c, 1.0)
    });
    ColorImage::new([256, 256], px.collect())
}
/// What the boosters look like, for each speed.
const GLOWS: [Rgb; 5] = [[0.3, 0.55, 0.62], [0.1, 0.85, 1.0], [0.16, 0.36, 1.3], [0.75, 0.22, 1.25], [1.3, 0.12, 0.42]];
const JUMPER: Rgb = [0.25, 1.1, 0.3];
/// So many pieces a ramp is drawn in.
fn pieces(r: &Ramp) -> usize {
    (r.form()[0] / 3.0).round() as usize
}
/// A place on a ramp: `u` along it, `x` from its left to its right, and `y` from the ground to its top.
fn on_ramp(t: &Track, l: &Level, r: &Ramp, u: f32, x: f32, y: f32) -> V {
    let (p, d) = t.spot(r.s + u * r.form()[0]);
    let (q, w) = (right(d), r.side + x * r.form()[2]);
    let at = [p[0] + q[0] * w, p[1] + q[1] * w];
    V(at[0], height(l, at[0], at[1]) + 0.02 + u * r.form()[1] * y, at[1])
}
fn shaded(s: &[Side], c: Rgb) -> Vec<Side> {
    let mut all = s.to_vec();
    if c != PLAIN {
        all.iter_mut().for_each(|s| s.own = tint(s.own, c));
    }
    all
}
fn smaller(p: &ColorImage) -> ColorImage {
    let (w, h) = (p.resolution()[0] / 8, p.resolution()[1] / 8);
    let px = (0..w * h).map(|i| {
        let mut s = [0u32; 3];
        for k in 0..64 {
            let c = p.pixels()[(i / w * 8 + k / 8) * w * 8 + i % w * 8 + k % 8];
            (0..3).for_each(|j| s[j] += c[j] as u32);
        }
        Color32::from_rgb((s[0] / 64) as u8, (s[1] / 64) as u8, (s[2] / 64) as u8)
    });
    ColorImage::new([w, h], px.collect())
}

/// Something round that stands: rings with their height, radius and colour, and a lid.
fn round(out: &mut Vec<Side>, rings: &[(f32, f32, Rgb)]) {
    let n = 9;
    let at = |i: usize, (y, r, _): (f32, f32, Rgb)| {
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        V(t.sin() * r, y, t.cos() * r)
    };
    for w in rings.windows(2) {
        for i in 0..n {
            out.push(side([at(i, w[1]), at(i + 1, w[1]), at(i + 1, w[0]), at(i, w[0])], art::WHITE, [0.5, 0.5], w[1].2));
        }
    }
    let top = rings[rings.len() - 1];
    for i in 0..n {
        let mid = V(0.0, top.0, 0.0);
        out.push(side([mid, at(i + 1, top), at(i, top), mid], art::WHITE, [0.5, 0.5], top.2));
    }
}
fn made() -> [Vec<Side>; 4] {
    let [mut cone, mut barrel, mut tyres, mut crate_] = [const { vec![] }; 4];
    let (orange, white) = ([1.0, 0.34, 0.06], [0.95; 3]);
    block(&mut cone, V(-0.3, 0.0, -0.3), V(0.3, 0.06, 0.3), art::WHITE, 0.1, orange);
    round(&mut cone, &[(0.06, 0.24, orange), (0.34, 0.16, orange), (0.55, 0.1, white), (0.8, 0.04, orange)]);
    let (blue, rim) = ([0.1, 0.3, 0.7], [0.62, 0.64, 0.68]);
    round(&mut barrel, &[(0.0, 0.36, blue), (0.34, 0.36, blue), (0.37, 0.385, rim), (0.42, 0.36, rim), (0.74, 0.36, blue), (0.77, 0.385, rim), (0.82, 0.36, rim), (1.08, 0.36, blue)]);
    for i in 0..3 {
        let (y, c) = (i as f32 * 0.27, if i == 1 { [0.8, 0.8, 0.8] } else { [0.12; 3] });
        round(&mut tyres, &[(y, 0.38, c), (y + 0.06, 0.46, c), (y + 0.2, 0.46, c), (y + 0.26, 0.36, c)]);
    }
    block(&mut crate_, V(-0.55, 0.0, -0.55), V(0.55, 1.1, 0.55), art::WOOD, 0.9, [1.35, 1.2, 0.95]);
    [cone, barrel, tyres, crate_]
}

impl View {
    pub fn new(ctx: &Context) -> View {
        let [atlas, sky] = art::pictures();
        let again = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
        let two = |p: ColorImage, name: &str| [ctx.load_texture(format!("race-{name}-far"), smaller(&p), again), ctx.load_texture(format!("race-{name}"), p, again)];
        let grounds = [(art::GRASS, "grass"), (art::DIRT, "dirt"), (art::SAND[0], "sand"), (art::SNOW[0], "snow"), (art::ASH[0], "ash")].map(|(p, n)| two(art::cut(&atlas, p), n));
        let mut hut = vec![];
        block(&mut hut, V(-2.0, -1.0, -1.7), V(2.0, 2.3, 1.7), art::WOOD, 0.3, [1.15, 1.1, 1.0]);
        for z in [-1.7f32, 1.7] {
            let w = 2.0 * -z.signum();
            hut.push(side([V(-w, 2.3, z), V(0.0, 4.0, z), V(0.0, 4.0, z), V(w, 2.3, z)], art::WOOD, [1.0, 0.5], [1.05, 1.0, 0.92]));
        }
        hut.push(side([V(0.0, 4.2, 2.1), V(0.0, 4.2, -2.1), V(-2.5, 2.0, -2.1), V(-2.5, 2.0, 2.1)], art::ROOF, [1.0, 0.8], PLAIN));
        hut.push(side([V(0.0, 4.2, -2.1), V(0.0, 4.2, 2.1), V(2.5, 2.0, 2.1), V(2.5, 2.0, -2.1)], art::ROOF, [1.0, 0.8], PLAIN));
        View {
            sky: ctx.load_texture("race-sky", sky, again),
            atlas: ctx.load_texture("race", atlas, TextureOptions::LINEAR),
            grounds,
            road: two(road(), "road"),
            stones: [Ball::new(0, 31), Ball::new(1, 31), Ball::new(2, 31)],
            hut,
            shell: Shell::new(),
            things: made(),
            scene: None,
            sight: SIGHT,
        }
    }

    /// For another track.
    #[cfg(test)]
    pub fn again(v: View) -> View {
        View { scene: None, ..v }
    }

    /// The eye behind a car. `yaw` is where it looks to.
    pub fn eye(race: &Race, r: Rect, yaw: f32, shake: Vec2) -> Eye {
        let (l, c) = (&race.map, &race.cars[race.me]);
        let high = r.height() > r.width();
        let back = if high { 7.8 } else { 6.3 };
        let (s, k) = yaw.sin_cos();
        let (x, z) = (c.at[0] - s * back, c.at[1] - k * back);
        let here = height(l, c.at[0], c.at[1]);
        // On high jumps it flies along.
        let more = (c.up - 2.5).max(0.0);
        let at = V(x, height(l, x, z).max(here - 0.6) + 2.5 + (c.up - more) * 0.75 + more * 0.95, z);
        // With more speed it sees more to the sides.
        let wide = 1.0 - (c.speed() / 52.0).clamp(0.0, 1.0) * 0.14;
        let to = V(c.at[0] + s * 7.0, here * 0.4 + height(l, c.at[0] + s * 14.0, c.at[1] + k * 14.0) * 0.6 + 1.15 + (c.up - more) * 0.5 + more * 0.92, c.at[1] + k * 7.0);
        Eye::to(at, to, (r.width() * 1.3).min(r.height() * 0.98) * wide, r.center() - vec2(0.0, r.height() * 0.04) + shake)
    }

    pub fn show(&mut self, paint: &Painter, r: Rect, eye: &Eye, race: &Race, skids: &[Skid], puffs: &[Puff], bits: &[Bit]) {
        let l = &race.map;
        let sight = self.sight;
        let t = &race.track;
        if self.scene.is_none() {
            self.scene = Some(Scene::new(l, t));
        }
        let Some(scene) = &self.scene else { return };
        let look = &LOOKS[l.biome];
        let fogs = tint(HAZE, look.sky);
        // Three times around the eye.
        eye.sky(paint, r, &self.sky, look.sky, art::SKY[0] as f32 * 3.0 / std::f32::consts::TAU);

        let mut strips = Strips::new(eye, self.sight);
        let h = |x: f32, z: f32| height(l, x, z);
        let flat = |p: [f32; 2], up: f32| V(p[0], h(p[0], p[1]) + up, p[1]);
        let n = t.at.len();
        let out = l.half + KERB;
        let asphalt = match l.biome {
            2 => [1.25, 1.1, 0.9],
            3 => [1.3, 1.36, 1.45],
            5 => [0.72, 0.68, 0.68],
            7 => [1.15, 1.05, 0.92],
            8 => [0.3, 0.34, 0.46],
            9 => [0.95, 0.72, 0.64],
            10 => [0.7, 0.74, 0.68],
            11 => [1.22, 1.06, 0.92],
            _ => PLAIN,
        };
        let mut items: Vec<(f32, Item)> = vec![];
        for i in 0..n {
            let d = strips.deep(V(t.at[i][0], 0.0, t.at[i][1]));
            let far = ((t.at[i][0] - eye.at.0).powi(2) + (t.at[i][1] - eye.at.2).powi(2)).sqrt();
            if d < -25.0 || far > sight + 20.0 {
                continue;
            }
            let k = (i + 1) % n;
            let row = |i: usize, v: f32| {
                let (p, q) = (t.at[i], right(t.dir[i]));
                let c = tint(asphalt, light(normal(l, p[0], p[1])));
                move |u: f32| {
                    let x = (u * 2.0 - 1.0) * out;
                    Corner { at: V(p[0] + q[0] * x, 0.0, p[1] + q[1] * x), uv: [u, v], c, a: 1.0 }
                }
            };
            let (v0, v1) = (i as f32 * t.gap / 8.0, (i + 1) as f32 * t.gap / 8.0);
            let (a, b) = (row(i, v0), row(k, v1));
            let dir = t.dir[i];
            let parts = if far < 60.0 { 6 } else { 2 };
            let on = |mut c: Corner, more: f32| {
                c.at = c.at + V(dir[0] * more, 0.0, dir[1] * more);
                c.at.1 = h(c.at.0, c.at.2);
                c
            };
            for j in 0..parts {
                let (u0, u1) = (j as f32 / parts as f32, (j + 1) as f32 / parts as f32);
                strips.lay(Layer::Road, [on(a(u0), -0.03), on(a(u1 + 0.002), -0.03), on(b(u1 + 0.002), 0.03), on(b(u0), 0.03)]);
            }
            if i % 2 == 0 {
                for s in [-1.0f32, 1.0] {
                    let (p, q) = (t.at[i], right(t.dir[i]));
                    let w = s * (l.half + ROOM);
                    let d = strips.deep(V(p[0] + q[0] * w, 0.0, p[1] + q[1] * w));
                    if d > NEAR && d < sight * 0.8 {
                        items.push((d, Item::Rail(i, s)));
                    }
                }
            }
        }
        // The line at the start: three rows of squares.
        let mark = |at: V, uv: Pos2, c: Rgb, a: f32| Corner { at, uv: [uv.x, uv.y], c, a };
        let white = inside(art::WHITE, 0.5, 0.5);
        let (p, d, q) = (t.at[0], t.dir[0], right(t.dir[0]));
        for i in 0..3 {
            for j in 0..14 {
                let c = if (i + j) % 2 == 0 { [0.9; 3] } else { [0.06; 3] };
                let s = l.half / 7.0;
                let at = |i: i32, j: i32| flat([p[0] + d[0] * i as f32 * 0.8 + q[0] * (j as f32 - 7.0) * s, p[1] + d[1] * i as f32 * 0.8 + q[1] * (j as f32 - 7.0) * s], 0.0);
                strips.lay(Layer::Mark, [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)].map(|(i, j)| mark(at(i, j), white, c, 1.0)));
            }
        }
        for s in skids {
            let way = V(s.to[0] - s.from[0], 0.0, s.to[1] - s.from[1]).unit();
            let w = [way.2 * 0.13, -way.0 * 0.13];
            let at = |p: [f32; 2], k: f32| mark(flat([p[0] + w[0] * k, p[1] + w[1] * k], 0.0), white, [0.03; 3], 0.5);
            strips.lay(Layer::Mark, [at(s.from, -1.0), at(s.from, 1.0), at(s.to, 1.0), at(s.to, -1.0)]);
        }
        // Its rim stays away from the picture beside it.
        let blob = |u: f32, v: f32| inside(art::BLOB, 0.03 + u * 0.94, 0.03 + v * 0.94);
        for p in &scene.props {
            let d = strips.deep(V(p.at[0], 0.0, p.at[1]));
            // Nothing of what stands beside the picture, with room for a wide tree and its shadow.
            let aside = (V(p.at[0], 0.0, p.at[1]) - eye.at).dot(strips.side).abs();
            if d < NEAR || d > sight || aside > r.width() / 2.0 / eye.zoom * 1.1 * d + 12.0 {
                continue;
            }
            items.push((d, Item::Prop(p)));
            if d < 90.0 && p.kind < 3 {
                let (wide, high) = if p.kind == 0 { (2.6 + p.own, 5.5) } else { (5.0, 4.0) };
                let long = high * 0.85 + wide;
                let at = |u: f32, v: f32| {
                    let (a, b) = ((u - 0.5) * wide, long * v - wide * 0.5);
                    mark(flat([p.at[0] + 0.707 * (b - a), p.at[1] + 0.707 * (a + b)], 0.0), blob(u, v), [0.0; 3], 0.42)
                };
                // In pieces, so that it follows the ground.
                for i in 0..4 {
                    let (u, v) = ((i % 1) as f32 / 1.0, (i / 1) as f32 / 4.0);
                    let (u1, v1) = (u + 1.0 / 1.0, v + 1.0 / 4.0);
                    strips.lay(Layer::Mark, [at(u, v), at(u1, v), at(u1, v1), at(u, v1)]);
                }
            }
        }
        for (i, c) in race.cars.iter().enumerate().filter(|(i, c)| *i == race.me || !c.gone()) {
            let d = strips.deep(V(c.at[0], 0.0, c.at[1]));
            let aside = (V(c.at[0], 0.0, c.at[1]) - eye.at).dot(strips.side).abs();
            if d < NEAR || d > sight || aside > r.width() / 2.0 / eye.zoom * 1.1 * d + 6.0 {
                continue;
            }
            // Later than the rail beside it, which would else lie over a car that scrapes along it.
            items.push(((d - 5.6).max(NEAR + d * 0.01), Item::Car(i)));
            let (f, q) = (c.front(), right(c.front()));
            if look.shade[0] < 0.5 && d < 90.0 {
                // At night, the lights of each car lie on the road before it.
                let at = |u: f32, v: f32| mark(flat([c.at[0] + q[0] * (u - 0.5) * 5.0 + f[0] * (1.6 + v * 15.0), c.at[1] + q[1] * (u - 0.5) * 5.0 + f[1] * (1.6 + v * 15.0)], 0.0), inside(art::PUFF, 0.03 + u * 0.94, 0.03 + v * 0.94), [1.0, 0.92, 0.68], 0.42);
                for k in 0..8 {
                    let (v, w) = (k as f32 / 8.0, (k + 1) as f32 / 8.0);
                    strips.lay(Layer::Mark, [at(0.0, v), at(1.0, v), at(1.0, w), at(0.0, w)]);
                }
            }
            let at = |u: f32, v: f32| {
                let (a, b) = ((u - 0.5) * 3.0 + 0.16, (v - 0.5) * 6.0 + 0.1);
                mark(flat([c.at[0] + q[0] * a + f[0] * b, c.at[1] + q[1] * a + f[1] * b], 0.0), blob(u, v), [0.0; 3], 0.85)
            };
            // The farther away, the fewer pieces.
            let (m, n) = if d < 30.0 { (3, 8) } else if d < 90.0 { (1, 3) } else { (1, 1) };
            for i in 0..m * n {
                let (u, v) = ((i % m) as f32 / m as f32, (i / m) as f32 / n as f32);
                let (u1, v1) = (u + 1.0 / m as f32, v + 1.0 / n as f32);
                strips.lay(Layer::Mark, [at(u, v), at(u1, v), at(u1, v1), at(u, v1)]);
            }
        }
        for pad in &race.pads {
            let d = strips.deep(V(t.spot(pad.s).0[0], 0.0, t.spot(pad.s).0[1]));
            if d < -12.0 || d > sight * 0.8 {
                continue;
            }
            if pad.kind == 1 {
                if d > NEAR {
                    items.push((d, Item::Arch(pad)));
                }
                continue;
            }
            // Three arrows that glow on a dark plate.
            let at = |u: f32, x: f32, c: Rgb, a: f32| {
                let (p, dir) = t.spot(pad.s + u * PAD[0]);
                let (q, w) = (right(dir), pad.side + x * PAD[1]);
                mark(flat([p[0] + q[0] * w, p[1] + q[1] * w], 0.0), white, c, a)
            };
            for k in 0..3 {
                let (u, v) = (k as f32 / 3.0, (k + 1) as f32 / 3.0);
                let dark = if pad.kind == 2 { [0.03, 0.16, 0.05] } else { [0.04, 0.06, 0.1] };
                strips.lay(Layer::Mark, [at(u, -1.0, dark, 0.8), at(v, -1.0, dark, 0.8), at(v, 1.0, dark, 0.8), at(u, 1.0, dark, 0.8)]);
                // On a pad that throws up, green ones in the middle.
                let glow = if pad.kind == 2 && k == 1 { JUMPER } else { GLOWS[pad.size] };
                for s in [-1.0f32, 1.0] {
                    strips.lay(Layer::Mark, [at(u + 0.19, 0.0, glow, 0.95), at(u + 0.31, 0.0, glow, 0.95), at(u + 0.15, 0.85 * s, glow, 0.95), at(u + 0.03, 0.85 * s, glow, 0.95)]);
                }
            }
        }
        for (i, ramp) in race.ramps.iter().enumerate() {
            let p = t.spot(ramp.s).0;
            let d = strips.deep(V(p[0], 0.0, p[1]));
            if d < -12.0 || d > sight * 0.9 {
                continue;
            }
            // In pieces, so that a car on it comes after the piece under it.
            let n = pieces(ramp);
            for k in 0..n {
                let near = (0..4).map(|c| {
                    let p = on_ramp(t, l, ramp, (k + c / 2) as f32 / n as f32, (c % 2) as f32 * 2.0 - 1.0, 0.0);
                    strips.deep(p)
                });
                let d = near.fold(f32::MAX, f32::min);
                if d > NEAR {
                    items.push((d, Item::Ramp(&race.ramps[i], k)));
                }
            }
        }
        for x in &race.things {
            let d = strips.deep(V(x.at[0], 0.0, x.at[1]));
            if d < NEAR || d > sight * 0.8 {
                continue;
            }
            items.push((d - 0.5, Item::Thing(x)));
            if d < 80.0 {
                let wide = if x.kind == Kind::Boulder { 3.2 } else { 1.5 } + x.up * 0.2;
                let at = |u: f32, v: f32| mark(flat([x.at[0] + 0.15 + (u - 0.5) * wide, x.at[1] + 0.15 + (v - 0.5) * wide], 0.0), blob(u, v), [0.0; 3], 0.7 / (1.0 + x.up * 0.4));
                strips.lay(Layer::Mark, [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)]);
            }
        }
        items.extend(puffs.iter().map(|p| (strips.deep(p.at) - 0.4, Item::Puff(p))).filter(|p| p.0 > NEAR));
        items.extend(bits.iter().map(|b| (strips.deep(b.at) - 0.6, Item::Bit(b))).filter(|b| b.0 > NEAR && b.0 < 90.0));
        let gate = strips.deep(V(p[0], 0.0, p[1]));
        if gate > NEAR {
            items.push((gate, Item::Gate));
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));

        // The ground fans out before the eye, a little lower than the road, so that it never comes through.
        let wide = r.width() / 2.0 / eye.zoom * 1.3;
        let across = 22;
        struct Node {
            at: Option<Pos2>,
            uv: [f32; 2],
            light: Rgb,
            dry: f32,
            worn: f32,
        }
        let grid: Vec<Vec<Node>> = strips
            .ends
            .iter()
            .map(|&z| {
                (0..=across)
                    .map(|i| {
                        let p = eye.at + strips.front * z + strips.side * ((i as f32 / across as f32 * 2.0 - 1.0) * wide * z);
                        let (x, z) = (p.0, p.2);
                        let worn = if look.path > 0.0 { smooth(0.42, 0.68, noise(x / 7.0, z / 7.0, 0, 410) * 0.7 + noise(x / 1.9, z / 1.9, 0, 411) * 0.3) } else { 0.0 };
                        Node { at: eye.see(V(x, h(x, z) - 0.06, z)).map(|p| p.0), uv: [x / 6.0, z / 6.0], light: light(normal(l, x, z)), dry: fbm(x / 11.0, z / 11.0, 0, 3, 400), worn }
                    })
                    .collect()
            })
            .collect();
        let ground = match look.base {
            b if b == art::SAND => 2,
            b if b == art::SNOW => 3,
            b if b == art::ASH => 4,
            _ => 0,
        };

        let mut draw = Draw { eye, mesh: Mesh::with_texture(self.atlas.id()), dist: 0.0 };
        let mut next = items.into_iter().peekable();
        for j in (0..strips.ends.len() - 1).rev() {
            let (z0, z1) = (strips.ends[j], strips.ends[j + 1]);
            let close = (z0 < 42.0) as usize;
            // The mix with the haze has to come out right after the picture is laid over it.
            let own = |c: Rgb, z: f32, mean: f32| {
                let f = haze(z);
                [0, 1, 2].map(|k| c[k] * (1.0 - f) + fogs[k] * f / mean)
            };
            let lay = |picture: &TextureHandle, paints: [Rgb; 2], solid: &dyn Fn(&Node) -> f32, mean: f32| {
                let mut m = Mesh::with_texture(picture.id());
                for i in 0..across {
                    let q = [(&grid[j + 1][i], z1), (&grid[j + 1][i + 1], z1), (&grid[j][i + 1], z0), (&grid[j][i], z0)];
                    if q.iter().any(|q| q.0.at.is_none()) || q.iter().all(|q| solid(q.0) < 0.01) {
                        continue;
                    }
                    let first = m.vertices.len() as u32;
                    for (n, z) in q {
                        let c = own(tint(between(paints[0], paints[1], n.dry), n.light), z, mean);
                        m.vertices.push(Vertex { pos: n.at.unwrap_or_default(), uv: pos2(n.uv[0], n.uv[1]), color: color(c, solid(n)) });
                    }
                    m.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
                }
                paint.add(Shape::mesh(m));
            };
            lay(&self.grounds[ground][close], look.own, &|_| 1.0, if ground == 4 { 0.33 } else { art::MEAN });
            if look.path > 0.0 {
                lay(&self.grounds[1][close], [look.dirt; 2], &|n| n.worn * look.path * 0.8, art::MEAN);
            }
            for layer in [Layer::Road, Layer::Mark] {
                let mut m = Mesh::with_texture(if layer == Layer::Road { self.road[close].id() } else { self.atlas.id() });
                for (_, q) in strips.flat[j].iter().filter(|q| q.0 == layer) {
                    let first = m.vertices.len() as u32;
                    let seen: Vec<_> = q.iter().filter_map(|c| eye.see(c.at).map(|p| (c, p.0))).collect();
                    if seen.len() != q.len() {
                        continue;
                    }
                    for (c, pos) in seen {
                        let mix = own(c.c, strips.deep(c.at), if layer == Layer::Road { 0.4 } else { 1.0 });
                        m.vertices.push(Vertex { pos, uv: pos2(c.uv[0], c.uv[1]), color: color(mix, c.a * if c.c == [0.0; 3] { 1.0 - haze(z0) } else { 1.0 }) });
                    }
                    for k in 1..q.len() as u32 - 1 {
                        m.indices.extend([first, first + k, first + k + 1]);
                    }
                }
                if !m.indices.is_empty() {
                    paint.add(Shape::mesh(m));
                }
            }
            while next.peek().is_some_and(|i| i.0 >= z0 || j == 0) {
                if let Some((d, item)) = next.next() {
                    self.item(&mut draw, item, d, race, l, look);
                }
            }
            if !draw.mesh.indices.is_empty() {
                let new = Mesh::with_texture(self.atlas.id());
                paint.add(Shape::mesh(std::mem::replace(&mut draw.mesh, new)));
            }
        }
        rim(paint, r);
    }

    fn item(&self, draw: &mut Draw, item: Item, d: f32, race: &Race, l: &Level, look: &Looks) {
        let (dust, shade) = (look.dust, look.shade);
        let a = (1.0 - haze(d) * 0.85).min(((self.sight - d) / 30.0).clamp(0.0, 1.0));
        let t = &race.track;
        let foot = |p: [f32; 2], up: f32| V(p[0], height(l, p[0], p[1]) + up, p[1]);
        let draw_at = draw.eye.at;
        match item {
            Item::Prop(p) => match p.kind {
                0 => {
                    let high = 4.5 + p.own * 5.0;
                    let k = (p.own * 977.0).fract();
                    let stone = [0.05, 0.05, 0.4, 0.05, 0.05, 0.5, 0.05, 0.12, 0.05, 1.1, 0.05, 0.15][l.biome];
                    if k < stone {
                        let c = [[0.9, 0.88, 0.85], [0.85, 0.8, 0.75], [1.0, 0.8, 0.56], [0.9, 0.92, 0.95], [0.8, 0.8, 0.74], [0.44, 0.4, 0.39], [0.9, 0.88, 0.85], [0.95, 0.8, 0.62], [0.28, 0.32, 0.44], [0.92, 0.46, 0.3], [0.5, 0.56, 0.46], [1.0, 0.86, 0.7]][l.biome];
                        let s = 0.6 + p.own * 2.0;
                        return draw.ball(&self.stones[(d < 35.0) as usize + (d < 80.0) as usize], foot(p.at, 0.25 * s), V(s, s * 0.75, s * 0.9), Turn::yaw(p.turn), art::STONE, c, a);
                    }
                    let (look, wide, high) = wild(l.biome, k, high, p.own);
                    let c = 0.82 + p.own * 0.3;
                    draw.sprite(foot(p.at, -0.1), high * wide, high, sized(look, draw.eye.zoom / d.max(0.5) * high), 0.0, color(tint([c, c, c * 0.95], shade), a));
                }
                1 => draw.built(&shaded(&self.hut, shade), foot(p.at, 0.0), Turn::yaw(p.turn), true, a),
                2 => {
                    // A tower of stone.
                    let mut s = vec![];
                    block(&mut s, V(-1.5, -1.0, -1.5), V(1.5, 7.0, 1.5), art::BRICK, 0.3, [1.05, 1.02, 0.97]);
                    block(&mut s, V(-1.8, 7.0, -1.8), V(1.8, 7.8, 1.8), art::BRICK, 0.3, [1.0, 0.97, 0.92]);
                    let s = shaded(&s, shade);
                    draw.built(&s, foot(p.at, 0.0), Turn::yaw(p.turn), true, a);
                }
                _ => {
                    // An arrow that points into the curve.
                    let turn = Turn::yaw(p.turn);
                    let mut s = vec![];
                    block(&mut s, V(-1.1, 0.7, 0.0), V(1.1, 1.9, 0.08), art::WHITE, 0.1, [1.5, 0.16, 0.12]);
                    block(&mut s, V(-0.06, -0.3, 0.02), V(0.06, 0.7, 0.07), art::WHITE, 0.1, [0.5; 3]);
                    draw.built(&s, foot(p.at, 0.0), turn, false, a);
                    for x in [-0.55f32, 0.25] {
                        let v = |x0: f32, y: f32| V(x0 * p.own, y, -0.02);
                        for (y0, y1) in [(1.78, 1.3), (1.3, 0.82)] {
                            let (x0, x1) = if y0 > 1.5 { (x - 0.3, x + 0.1) } else { (x + 0.1, x - 0.3) };
                            let mut q = [v(x0, y0), v(x0 + 0.3, y0), v(x1 + 0.3, y1), v(x1, y1)];
                            if p.own < 0.0 {
                                q = [q[1], q[0], q[3], q[2]];
                            }
                            draw.built(&[side(q, art::WHITE, [1.0, 1.0], [2.4; 3])], foot(p.at, 0.0), turn, false, a);
                        }
                    }
                }
            },
            Item::Rail(i, s) => {
                let n = t.at.len();
                let k = (i + 2) % n;
                let at = |i: usize, w: f32| {
                    let (p, q) = (t.at[i], right(t.dir[i]));
                    foot([p[0] + q[0] * s * w, p[1] + q[1] * s * w], 0.0)
                };
                let w = l.half + ROOM;
                let (p, q) = (at(i, w), at(k, w));
                let up = |v: V, y: f32| v + V(0.0, y, 0.0);
                let m = (q - p).cross(V(0.0, 1.0, 0.0)).unit();
                let m = if m.dot(draw.eye.at - p) < 0.0 { m * -1.0 } else { m };
                let white = inside(art::WHITE, 0.5, 0.5);
                let mut plate = |c: [V; 4], own: Rgb| {
                    let [Some(a0), Some(b), Some(c), Some(d)] = c.map(|v| draw.eye.see(v).map(|p| p.0)) else { return };
                    draw.quad([a0, b, c, d], [white; 4], [color(own, a); 4]);
                };
                let e = p + (q - p) * 0.035;
                plate([up(p, 0.85), up(e, 0.85), up(e, -0.2), up(p, -0.2)], tint(tint([0.42; 3], shade), light(m)));
                // Three bends of the metal, each of which meets the light another way.
                for (y0, y1, tilt) in [(0.84, 0.72, 0.8), (0.72, 0.56, -0.5), (0.56, 0.44, 0.5)] {
                    let c = tint(tint([0.72, 0.74, 0.77], shade), light((m + V(0.0, tilt, 0.0)).unit()));
                    plate([up(p, y0), up(q, y0), up(q, y1), up(p, y1)], c);
                }
            }
            Item::Puff(p) => {
                let fade = (1.0 - p.age / 0.9).clamp(0.0, 1.0);
                let size = p.big * (0.5 + p.age * 2.4);
                let c = if p.own == [0.0; 3] { dust } else { p.own };
                draw.sprite(p.at - V(0.0, size * 0.25, 0.0), size, size, art::PUFF, p.big * 17.0, color(c, 0.34 * fade));
            }
            Item::Gate => {
                let (p, dir) = (t.at[0], t.dir[0]);
                let turn = Turn::yaw(dir[0].atan2(dir[1]));
                let w = l.half + 2.2;
                let mut s = vec![];
                for x in [-w, w] {
                    block(&mut s, V(x - 0.2, -0.5, -0.2), V(x + 0.2, 5.6, 0.2), art::WHITE, 0.01, [0.3, 0.3, 0.33]);
                }
                let n = 24;
                for i in 0..n {
                    for j in 0..3 {
                        let (x, y) = (-w + i as f32 * 2.0 * w / n as f32, 4.5 + j as f32 * 0.4);
                        let c = if (i + j) % 2 == 0 { [0.95; 3] } else { [0.07; 3] };
                        block(&mut s, V(x, y, -0.12), V(x + 2.0 * w / n as f32, y + 0.4, 0.12), art::WHITE, 0.01, c);
                    }
                }
                draw.built(&s, foot(p, 0.0), turn, false, a);
            }
            Item::Arch(r) => {
                let (p, dir) = t.spot(r.s);
                let w = l.half + 0.9;
                let (mut s, glow) = (vec![], GLOWS[r.size]);
                // Two posts and a beam, with arrows that point ahead.
                for x in [-w, w] {
                    block(&mut s, V(x - 0.35, -1.0, -0.35), V(x + 0.35, 5.0, 0.35), art::WHITE, 0.01, [0.16, 0.17, 0.2]);
                    block(&mut s, V(x - 0.4, 0.4, -0.4), V(x + 0.4, 4.6, -0.3), art::WHITE, 0.01, glow);
                }
                block(&mut s, V(-w - 0.35, 5.0, -0.35), V(w + 0.35, 6.2, 0.35), art::WHITE, 0.01, [0.16, 0.17, 0.2]);
                for i in 0..r.size + 1 {
                    let x = (i as f32 - r.size as f32 / 2.0) * 1.9;
                    for j in 0..4 {
                        let y = 5.2 + j as f32 * 0.2;
                        let out = 0.62 - j as f32 * 0.17;
                        block(&mut s, V(x - out, y, -0.42), V(x + out, y + 0.19, -0.34), art::WHITE, 0.01, glow);
                    }
                }
                draw.built(&s, foot(p, 0.0), Turn::yaw(dir[0].atan2(dir[1])), false, a);
            }
            Item::Car(i) => {
                // One looks through cars that come between the eye and the own one.
                let c = &race.cars[i];
                let far = (c.at[0] - draw_at.0).hypot(c.at[1] - draw_at.2);
                let a = if i == race.me { a } else { a * ((far - 2.0) / 4.0).clamp(0.16, 1.0) };
                self.car(draw, c, tint(paint_of(i), shade), l, a);
            }
            Item::Bit(b) => draw.sprite(b.at, b.size, b.size, art::PUFF, b.age * 9.0, color(b.own, (4.0 * (1.0 - b.age / Bit::LASTS)).clamp(0.0, 1.0))),
            Item::Ramp(ramp, k) => {
                let n = pieces(ramp) as f32;
                let (u, w) = (k as f32 / n, (k + 1) as f32 / n);
                let at = |u: f32, x: f32, y: f32| on_ramp(t, l, ramp, u, x, y);
                let white = inside(art::WHITE, 0.5, 0.5);
                let mut plate = |q: [V; 4], c: Rgb| {
                    let n = (q[1] - q[0]).cross(q[3] - q[0]).unit();
                    let n = if n.dot(draw.eye.at - q[0]) < 0.0 { n * -1.0 } else { n };
                    let [Some(p0), Some(p1), Some(p2), Some(p3)] = q.map(|v| draw.eye.see(v).map(|p| p.0)) else { return };
                    draw.quad([p0, p1, p2, p3], [white; 4], [color(tint(tint(c, shade), light(n)), a); 4]);
                };
                let steel = [0.34, 0.36, 0.4];
                // What is farther away first: the back, the far side, the near side, the top.
                if k + 1 == n as usize {
                    plate([at(1.0, -1.0, 1.0), at(1.0, 1.0, 1.0), at(1.0, 1.0, -0.1), at(1.0, -1.0, -0.1)], steel);
                }
                let out = at(0.5, 1.0, 0.0) - at(0.5, -1.0, 0.0);
                let first = if out.dot(draw_at - at(0.5, 0.0, 0.0)) > 0.0 { -1.0 } else { 1.0 };
                for x in [first, -first] {
                    plate([at(u, x, 1.0), at(w, x, 1.0), at(w, x, -0.1), at(u, x, -0.1)], steel);
                }
                // Two planks with yellow arrows that show the way up.
                for i in 0..2 {
                    let (u0, u1) = (u + i as f32 / (2.0 * n), u + (i + 1) as f32 / (2.0 * n));
                    plate([at(u0, -1.0, 1.0), at(u1, -1.0, 1.0), at(u1, 1.0, 1.0), at(u0, 1.0, 1.0)], if i == 0 { [0.2, 0.22, 0.26] } else { [0.26, 0.28, 0.32] });
                }
                let (u0, u1) = (u + 0.18 / n, u + 0.6 / n);
                for s in [-1.0f32, 1.0] {
                    plate([at(u1, 0.0, 1.01), at(u1 + 0.3 / n, 0.0, 1.01), at(u0 + 0.3 / n, 0.72 * s, 1.01), at(u0, 0.72 * s, 1.01)], [1.1, 0.78, 0.06]);
                    plate([at(u, 0.9 * s, 1.01), at(w, 0.9 * s, 1.01), at(w, s, 1.01), at(u, s, 1.01)], if k % 2 == 0 { [1.0, 0.12, 0.08] } else { [0.95; 3] });
                }
            }
            Item::Thing(x) => {
                if x.kind == Kind::Boulder {
                    let c = tint([0.95, 0.92, 0.88], shade);
                    return draw.ball(&self.stones[(d < 45.0) as usize + (d < 80.0) as usize], foot(x.at, 0.5), V(1.25, 1.0, 1.15), Turn::yaw(x.turn), art::STONE, c, a);
                }
                let (which, r) = match x.kind {
                    Kind::Cone => (0, 0.2),
                    Kind::Barrel => (1, 0.36),
                    Kind::Tyres => (2, 0.44),
                    _ => (3, 0.55),
                };
                // It tips over on its rim.
                let (s, k) = x.tip.sin_cos();
                let base = Turn::yaw(x.turn);
                let turn = Turn([base.0[0], base.0[1] * k + base.0[2] * s, base.0[2] * k - base.0[1] * s]);
                let high = [0.8, 1.08, 0.8, 1.1][which];
                let lift = x.up + s.abs() * r + (-k).max(0.0) * high;
                draw.built(&shaded(&self.things[which], shade), foot(x.at, lift), turn, false, a);
            }
        }
    }

    fn car(&self, draw: &mut Draw, c: &Car, paint: Rgb, l: &Level, a: f32) {
        let eye = draw.eye;
        let foot = V(c.at[0], height(l, c.at[0], c.at[1]) + c.up, c.at[1]);
        let f = c.front();
        // On a ramp and in the air the nose goes up, then down.
        let nose = (c.climbs() / c.speed().abs().max(12.0)).clamp(-0.35, 0.35);
        let mut up = (normal(l, c.at[0], c.at[1]) - V(f[0], 0.0, f[1]) * if c.wreck > 0.0 { 0.0 } else { nose }).unit();
        let mut side = up.cross(V(f[0], 0.0, f[1])).unit();
        let mut front = side.cross(up).unit();
        let mut foot = foot;
        if c.tumble != 0.0 {
            // Turned over, it stands on its side, its nose or its roof, so its wheels are higher.
            let (s, k) = c.tumble.sin_cos();
            foot.1 += s.abs() * if c.over { 2.1 } else { 0.95 } + (-k).max(0.0) * 1.35;
            if c.over {
                (front, up) = (front * k - up * s, up * k + front * s);
            } else {
                (side, up) = (side * k - up * s, up * k + side * s);
            }
        }
        let flat = Turn([side, up, front]);
        // The body leans out of the curve.
        let lean = (c.steer * (c.speed() / 40.0).clamp(0.0, 1.0) * 0.055 + c.slip() * 0.05).clamp(-0.1, 0.1);
        let (s, k) = lean.sin_cos();
        let (side2, up2) = (side * k + up * s, up * k - side * s);
        let body = Turn([side2, up2, front]);

        let wheel = |draw: &mut Draw, x: f32, z: f32| {
            let steer = if z > 0.0 { c.steer * 0.4 - c.slip() * 0.5 } else { 0.0 };
            let (s, k) = steer.sin_cos();
            let mid = foot + flat.of(V(x, 0.34, z));
            let (axis, ahead) = (side * (x.signum() * k) - front * (s * x.signum()), side * s + front * k);
            let white = inside(art::WHITE, 0.5, 0.5);
            let p = |i: i32, r: f32, o: f32, turn: f32| {
                let t = i as f32 / 12.0 * std::f32::consts::TAU + turn;
                eye.see(mid + ahead * (t.sin() * r) + up * (t.cos() * r) + axis * o).map(|p| p.0)
            };
            let mut tri = |q: [Option<Pos2>; 4], own: Rgb| {
                if let [Some(a0), Some(b), Some(c), Some(d)] = q {
                    draw.quad([a0, b, c, d], [white; 4], [color(own, a); 4]);
                }
            };
            let k = if eye.far(mid) < 45.0 { 1 } else { 3 };
            for i in (0..12).step_by(k as usize) {
                let t = (i as f32 + k as f32 * 0.5) / 12.0 * std::f32::consts::TAU;
                let n = ahead * t.sin() + up * t.cos();
                if n.dot(eye.at - (mid + n * 0.34)) > 0.0 {
                    tri([p(i, 0.34, -0.14, 0.0), p(i + k, 0.34, -0.14, 0.0), p(i + k, 0.34, 0.12, 0.0), p(i, 0.34, 0.12, 0.0)], tint([0.1; 3], light(n)));
                }
            }
            if axis.dot(eye.at - mid) > 0.0 {
                let m = eye.see(mid + axis * 0.12).map(|p| p.0);
                for (r, own) in [(0.34, [0.09; 3]), (0.23, tint([0.62, 0.63, 0.66], light(axis)))] {
                    (0..6).for_each(|i| tri([m, p(i * 2, r, 0.12, 0.0), p(i * 2 + 1, r, 0.12, 0.0), p(i * 2 + 2, r, 0.12, 0.0)], own));
                }
                // The gaps between the spokes turn with it. From afar nobody sees them.
                for i in 0..if eye.far(mid) < 45.0 { 6 } else { 0 } {
                    tri([p(i * 2, 0.06, 0.12, c.wheel), p(i * 2, 0.2, 0.12, c.wheel), p(i * 2 + 1, 0.2, 0.12, c.wheel), p(i * 2 + 1, 0.06, 0.12, c.wheel)], [0.13; 3]);
                }
            }
        };
        const WHEELS: [(f32, f32); 4] = [(-0.84, 1.38), (0.84, 1.38), (-0.84, -1.34), (0.84, -1.34)];
        // Those on the side that one sees come after the body, the others before.
        let seen = |x: f32, z: f32| (side * x.signum()).dot(eye.at - (foot + flat.of(V(x, 0.3, z)))) > 0.0;
        // Far away nobody sees the farther wheels.
        let near = eye.far(foot) < 60.0;
        WHEELS.iter().filter(|w| near && !seen(w.0, w.1)).for_each(|w| wheel(draw, w.0, w.1));

        let white = inside(art::WHITE, 0.5, 0.5);
        let foot2 = foot + up * 0.02;
        let mut quads: Vec<_> = self
            .shell
            .0
            .iter()
            .filter_map(|(q, n, part)| {
                let at = q.map(|p| foot2 + body.of(dented(p, &c.dents)));
                let m = body.of((n[0] + n[1] + n[2] + n[3]).unit());
                let mid = (at[0] + at[1] + at[2] + at[3]) * 0.25;
                // Lights and the wing belong before what they are fixed to.
                let first = if matches!(part, Part::Rear | Part::Front) { 0.3 } else { 0.0 };
                (m.dot(eye.at - mid) > 0.0).then(|| (eye.far(mid) - first, at, n.map(|n| body.of(n)), *part))
            })
            .collect();
        quads.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, at, n, part) in quads {
            let see = at.map(|p| eye.see(p).map(|p| p.0));
            let [Some(p), Some(q), Some(r), Some(t)] = see else { continue };
            let cs = [0, 1, 2, 3].map(|i| {
                let look = (eye.at - at[i]).unit();
                // Lacquer and glass mirror the sun, and the sky towards their edges.
                let shine = n[i].dot((look + SUN).unit()).max(0.0);
                let edge = (1.0 - n[i].dot(look).clamp(0.0, 1.0)).powi(3);
                let sky = 0.35 + 0.45 * n[i].1.max(0.0);
                let c = match part {
                    Part::Body => {
                        let c = tint(paint, light(n[i]));
                        let s = shine.powi(60) * 0.8 + edge * sky * 0.35 + 0.03;
                        c.map(|v| v + s)
                    }
                    Part::Glass => {
                        let s = shine.powi(90) * 0.9 + sky * (0.16 + edge * 0.5);
                        [0.03 + s * 0.85, 0.04 + s * 0.95, 0.06 + s]
                    }
                    Part::Dark => tint([0.09, 0.09, 0.1], light(n[i])),
                    Part::Rear => [0.9, 0.06, 0.04],
                    Part::Front => [1.0, 0.98, 0.9],
                };
                color(c, a)
            });
            draw.quad([p, q, r, t], [white; 4], cs);
        }
        WHEELS.iter().filter(|w| seen(w.0, w.1)).for_each(|w| wheel(draw, w.0, w.1));
        // Fire from the exhaust while the boost lasts.
        if c.boost > 0.0 {
            for x in [-0.45, 0.45] {
                let p = foot + flat.of(V(x, 0.2, -2.5 - (c.wheel * 3.0).sin().abs() * 0.15));
                draw.sprite(p, 0.75, 0.62, art::PUFF, c.wheel, color([1.0, 0.5, 0.1], 0.85));
                draw.sprite(p + V(0.0, 0.12, 0.0), 0.36, 0.34, art::PUFF, -c.wheel, color([1.0, 0.95, 0.7], 0.95));
            }
        }
    }
}

