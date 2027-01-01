//! Pictures for the race: ground, stone, wood, plants and the sky. All are computed once, when the game opens.

use eframe::egui::ColorImage;

pub const SIZE: [usize; 2] = [2048, 1944];
/// How bright the ground tiles are on average. Their colour comes from the corners of each piece of ground.
pub const MEAN: f32 = 0.74;
/// Pixels of the sky for each radian, and the line of the horizon in it.
pub const SKY: [usize; 2] = [1024, 512];
pub const SKY_TURN: f32 = 450.0;
pub const SKY_LINE: f32 = 400.0;

/// Left, top, width and height in the big picture.
pub type Place = [f32; 4];
const fn tile(i: usize) -> Place {
    [i as f32 * 272.0 + 8.0, 8.0, 256.0, 256.0]
}
pub const GRASS: Place = tile(0);
pub const DIRT: Place = tile(1);
pub const STONE: Place = tile(2);
pub const WOOD: Place = tile(3);
pub const BRICK: Place = tile(4);
pub const ROOF: Place = tile(5);
pub const STRAW: Place = tile(6);
pub const GRASS_FAR: Place = [8.0, 280.0, 128.0, 128.0];
pub const DIRT_FAR: Place = [152.0, 280.0, 128.0, 128.0];
pub const TUFTS: [Place; 4] = [[400.0, 272.0, 128.0, 128.0], [536.0, 272.0, 128.0, 128.0], [672.0, 272.0, 128.0, 128.0], [808.0, 272.0, 128.0, 128.0]];
pub const BLOB: Place = [950.0, 272.0, 128.0, 128.0];
pub const PUFF: Place = [1086.0, 272.0, 128.0, 128.0];
pub const WHITE: Place = [1226.0, 276.0, 8.0, 8.0];
pub const HAY_END: Place = [1250.0, 272.0, 128.0, 128.0];
/// Each plant large and, for far away, small.
pub const PINE: [[Place; 2]; 2] = [[[0.0, 424.0, 300.0, 600.0], [1470.0, 424.0, 75.0, 150.0]], [[310.0, 424.0, 300.0, 600.0], [1555.0, 424.0, 75.0, 150.0]]];
pub const LEAFY: [Place; 2] = [[620.0, 424.0, 480.0, 600.0], [1640.0, 424.0, 120.0, 150.0]];
pub const BUSH: [[Place; 2]; 2] = [[[1110.0, 424.0, 340.0, 260.0], [1470.0, 584.0, 85.0, 65.0]], [[1110.0, 694.0, 340.0, 260.0], [1565.0, 584.0, 85.0, 65.0]]];
/// The grounds of the other biomes, near and far.
pub const SAND: [Place; 2] = [[8.0, 1040.0, 256.0, 256.0], [8.0, 1320.0, 128.0, 128.0]];
pub const SNOW: [Place; 2] = [[280.0, 1040.0, 256.0, 256.0], [152.0, 1320.0, 128.0, 128.0]];
pub const ASH: [Place; 2] = [[552.0, 1040.0, 256.0, 256.0], [296.0, 1320.0, 128.0, 128.0]];
pub const PALM: [Place; 2] = [[830.0, 1036.0, 300.0, 480.0], [1425.0, 1346.0, 75.0, 120.0]];
pub const SNOW_PINE: [Place; 2] = [[1140.0, 1036.0, 150.0, 300.0], [1140.0, 1346.0, 75.0, 150.0]];
pub const AUTUMN: [Place; 2] = [[1300.0, 1036.0, 240.0, 300.0], [1300.0, 1346.0, 120.0, 150.0]];
pub const DEAD: [Place; 2] = [[1550.0, 1036.0, 240.0, 400.0], [1550.0, 1440.0, 60.0, 100.0]];
/// Only the race has these.
pub const CHERRY: [Place; 2] = [[8.0, 1620.0, 240.0, 300.0], [256.0, 1620.0, 120.0, 150.0]];
pub const ACACIA: [Place; 2] = [[390.0, 1620.0, 400.0, 300.0], [800.0, 1620.0, 100.0, 75.0]];
pub const CACTUS: [Place; 2] = [[1800.0, 1036.0, 200.0, 300.0], [1800.0, 1346.0, 50.0, 75.0]];

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}
fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    ease(((x - a) / (b - a)).clamp(0.0, 1.0))
}
/// From 0 to 1. It repeats after `wrap` whole steps, unless that is 0.
pub fn noise(x: f32, y: f32, wrap: i32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy, tx, ty) = (fx as i32, fy as i32, ease(x - fx), ease(y - fy));
    let w = |i: i32| if wrap > 0 { i.rem_euclid(wrap) } else { i };
    let at = |a, b| hash(w(ix + a), w(iy + b), seed);
    mix(mix(at(0, 0), at(1, 0), tx), mix(at(0, 1), at(1, 1), tx), ty)
}
pub fn fbm(x: f32, y: f32, wrap: i32, steps: u32, seed: u32) -> f32 {
    let (mut sum, mut all, mut part) = (0.0, 0.0, 1.0);
    for i in 0..steps {
        let k = (1 << i) as f32;
        sum += noise(x * k, y * k, wrap << i, seed + i) * part;
        all += part;
        part *= 0.5;
    }
    sum / all
}

type Rgb = [f32; 3];
fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| mix(a[i], b[i], t))
}
fn times(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}

/// A picture while it is drawn, with its colours already multiplied by how solid they are.
struct Canvas {
    w: usize,
    px: Vec<[f32; 4]>,
}
/// A random number for each call.
struct Dice(i32);
impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 += 1;
        hash(self.0, 77, 5)
    }
    /// From -1 to 1.
    fn both(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
}
impl Canvas {
    fn over(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 {
            return;
        }
        if let Some(p) = self.px.get_mut(y as usize * self.w + x as usize) {
            for i in 0..3 {
                p[i] = p[i] * (1.0 - a) + c[i] * a;
            }
            p[3] = p[3] * (1.0 - a) + a;
        }
    }
    /// A soft dot that stays inside `b`. `turn`: what leaves on one side comes back on the other.
    fn dab(&mut self, b: Place, turn: bool, at: [f32; 2], r: f32, c: Rgb, a: f32) {
        for y in (at[1] - r - 0.5).floor() as i32..=(at[1] + r + 0.5).ceil() as i32 {
            for x in (at[0] - r - 0.5).floor() as i32..=(at[0] + r + 0.5).ceil() as i32 {
                let d = ((x as f32 - at[0]).powi(2) + (y as f32 - at[1]).powi(2)).sqrt();
                let cover = (r + 0.5 - d).clamp(0.0, 1.0) * a;
                let (w, h) = (b[2] as i32, b[3] as i32);
                let (x, y) = if turn { (x.rem_euclid(w), y.rem_euclid(h)) } else { (x, y) };
                if cover > 0.0 && x >= 0 && y >= 0 && x < w && y < h {
                    self.over(x + b[0] as i32, y + b[1] as i32, c, cover);
                }
            }
        }
    }
    fn stroke(&mut self, b: Place, turn: bool, from: [f32; 2], to: [f32; 2], r: f32, c: Rgb, a: f32) {
        let long = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
        let n = (long / (r * 0.9).max(0.6)).ceil().max(1.0);
        for i in 0..=n as i32 {
            let t = i as f32 / n;
            // Thinner towards the end.
            self.dab(b, turn, [mix(from[0], to[0], t), mix(from[1], to[1], t)], r * (1.0 - t * 0.5), c, a);
        }
    }
    fn fill(&mut self, b: Place, f: impl Fn(f32, f32) -> ([f32; 3], f32)) {
        for y in 0..b[3] as usize {
            for x in 0..b[2] as usize {
                let (c, a) = f(x as f32, y as f32);
                self.px[(y + b[1] as usize) * self.w + x + b[0] as usize] = [c[0] * a, c[1] * a, c[2] * a, a];
            }
        }
    }
    fn even(&mut self, b: Place) {
        let mut sum = 0.0;
        for y in 0..b[3] as usize {
            for x in 0..b[2] as usize {
                let p = self.px[(y + b[1] as usize) * self.w + x + b[0] as usize];
                sum += (p[0] + p[1] + p[2]) / 3.0;
            }
        }
        let k = MEAN * b[2] * b[3] / sum;
        for y in 0..b[3] as usize {
            for x in 0..b[2] as usize {
                let p = &mut self.px[(y + b[1] as usize) * self.w + x + b[0] as usize];
                (0..3).for_each(|i| p[i] = (p[i] * k).min(1.0));
            }
        }
    }
    /// Repeats the rim of a tile around it, so that no neighbour shows at its edges.
    fn rim(&mut self, b: Place) {
        let (x0, y0, w, h) = (b[0] as i32, b[1] as i32, b[2] as i32, b[3] as i32);
        for y in -8..h + 8 {
            for x in -8..w + 8 {
                if x < 0 || y < 0 || x >= w || y >= h {
                    let from = (y.rem_euclid(h) + y0) as usize * self.w + (x.rem_euclid(w) + x0) as usize;
                    self.px[(y + y0) as usize * self.w + (x + x0) as usize] = self.px[from];
                }
            }
        }
    }
    fn smaller(&mut self, from: Place, to: Place) {
        let k = (from[2] / to[2]) as usize;
        for y in 0..to[3] as usize {
            for x in 0..to[2] as usize {
                let mut s = [0.0; 4];
                for i in 0..k * k {
                    let p = self.px[(y * k + i / k + from[1] as usize) * self.w + x * k + i % k + from[0] as usize];
                    (0..4).for_each(|j| s[j] += p[j] / (k * k) as f32);
                }
                self.px[(y + to[1] as usize) * self.w + x + to[0] as usize] = s;
            }
        }
    }

    fn ground(&mut self) {
        let mut d = Dice(0);
        self.fill(GRASS, |x, y| {
            let n = fbm(x / 32.0, y / 32.0, 8, 4, 1);
            (times([0.92, 1.0, 0.86], 0.35 + n * 0.5), 1.0)
        });
        for _ in 0..7000 {
            let (x, y, l) = (d.roll() * 256.0, d.roll() * 256.0, 4.0 + d.roll() * 9.0);
            let k = 0.45 + d.roll() * 0.6;
            let c = if d.roll() < 0.18 { [k * 1.05, k * 0.95, k * 0.7] } else { [k * 0.92, k, k * 0.8] };
            self.stroke(GRASS, true, [x, y], [x + d.both() * 4.0, y - l], 0.8, c, 0.6);
        }
        self.fill(DIRT, |x, y| {
            let n = fbm(x / 32.0, y / 32.0, 8, 5, 20);
            let fine = noise(x / 2.0, y / 2.0, 128, 31);
            (times([1.0, 0.97, 0.93], 0.45 + n * 0.45 + fine * 0.14), 1.0)
        });
        for _ in 0..420 {
            let (x, y, r, k) = (d.roll() * 256.0, d.roll() * 256.0, 0.8 + d.roll().powi(3) * 4.5, 0.6 + d.roll() * 0.4);
            self.dab(DIRT, true, [x + r * 0.35, y + r * 0.4], r, [0.3, 0.27, 0.24], 0.55);
            self.dab(DIRT, true, [x, y], r, [k, k * 0.97, k * 0.92], 0.9);
            self.dab(DIRT, true, [x - r * 0.3, y - r * 0.3], r * 0.45, [1.0, 0.98, 0.94], 0.35);
        }
        for (t, far) in [(GRASS, GRASS_FAR), (DIRT, DIRT_FAR)] {
            self.even(t);
            self.smaller(t, far);
            self.rim(t);
            self.rim(far);
        }
    }
    fn materials(&mut self) {
        self.fill(STONE, |x, y| {
            let n = fbm(x / 64.0, y / 64.0, 4, 6, 40);
            let stain = fbm(x / 51.2, y / 51.2, 5, 3, 52);
            let crack = (fbm(x / 51.2, y / 51.2, 5, 4, 60) - 0.5).abs();
            let speck = hash(x as i32, y as i32, 9);
            let k = 0.32 + n * 0.72 + (speck - 0.5) * 0.1 - (1.0 - smooth(0.0, 0.02, crack)) * 0.1;
            let c = blend([0.98, 0.95, 0.9], [0.88, 0.85, 0.78], smooth(0.35, 0.75, stain));
            (times(c, k.clamp(0.1, 1.0)), 1.0)
        });
        self.fill(WOOD, |x, y| {
            let plank = (x / 64.0).floor();
            let inside = x - plank * 64.0;
            let grain = noise(inside / 3.0 + noise(x / 20.0, y / 40.0, 0, 3) * 5.0, y / 64.0, 0, 70 + plank as u32);
            let fine = noise(x / 1.5, y / 16.0, 0, 78);
            let gap = smooth(0.0, 2.5, inside) * smooth(64.0, 61.5, inside);
            let k = (0.5 + grain * 0.35 + fine * 0.18 + hash(plank as i32, 3, 3) * 0.12) * (0.25 + 0.75 * gap);
            ([k * 0.78, k * 0.6, k * 0.43], 1.0)
        });
        self.fill(BRICK, |x, y| {
            let row = (y / 32.0).floor();
            let sx = x + if row as i32 % 2 == 0 { 0.0 } else { 32.0 };
            let col = (sx / 64.0).floor();
            let wob = (noise(x / 8.0, y / 8.0, 32, 80) - 0.5) * 3.0;
            let (ix, iy) = (sx - col * 64.0 + wob, y - row * 32.0 + wob);
            let edge = smooth(1.0, 5.0, ix.min(64.0 - ix).min(iy).min(32.0 - iy));
            let own = hash((col as i32).rem_euclid(4), row as i32, 81);
            let k = (0.5 + own * 0.22 + fbm(x / 16.0, y / 16.0, 16, 4, 82) * 0.35) * (0.42 + 0.58 * edge);
            (times(blend([0.95, 0.92, 0.86], [0.84, 0.8, 0.74], own), k), 1.0)
        });
        self.fill(ROOF, |x, y| {
            let row = (y / 32.0).floor();
            let sx = x + if row as i32 % 2 == 0 { 0.0 } else { 16.0 };
            let col = (sx / 32.0).floor();
            let (ix, iy) = (sx - col * 32.0, y - row * 32.0);
            let own = hash((col as i32).rem_euclid(8), row as i32, 90);
            let k = (0.45 + own * 0.3 + noise(x / 3.0, y / 8.0, 0, 91) * 0.2) * (0.45 + 0.55 * iy / 32.0) * (0.5 + 0.5 * smooth(0.0, 2.5, ix.min(32.0 - ix)));
            ([k * 0.85, k * 0.47, k * 0.36], 1.0)
        });
        let mut d = Dice(90_000);
        self.fill(STRAW, |_, _| ([0.36, 0.27, 0.12], 1.0));
        for _ in 0..5200 {
            let (x, y, k) = (d.roll() * 256.0, d.roll() * 256.0, 0.45 + d.roll() * 0.55);
            self.stroke(STRAW, true, [x, y], [x + d.both() * 26.0, y + d.both() * 5.0], 0.8, [k, k * 0.82, k * 0.45], 0.75);
        }
        for t in [STONE, WOOD, BRICK, ROOF, STRAW] {
            self.rim(t);
        }
        for i in 0..3800 {
            // Rolled up, from the middle outwards.
            let (t, a) = ((i as f32 / 3800.0).sqrt(), d.roll() * std::f32::consts::TAU);
            let (r, k) = (t * 59.0, (0.4 + d.roll() * 0.55) * (0.72 + 0.28 * (t * 42.0).sin()));
            let at = |a: f32| [64.0 + a.cos() * r, 64.0 + a.sin() * r];
            self.stroke(HAY_END, false, at(a), at(a + 7.0 / r.max(5.0)), 1.3, [k, k * 0.82, k * 0.45], 0.95);
        }
        self.fill(BLOB, |x, y| {
            let d = ((x - 64.0).powi(2) + (y - 64.0).powi(2)).sqrt() / 62.0;
            ([0.0; 3], smooth(1.0, 0.25, d))
        });
        self.fill(PUFF, |x, y| {
            let d = ((x - 64.0).powi(2) + (y - 64.0).powi(2)).sqrt() / 62.0;
            ([1.0; 3], smooth(1.0, 0.2, d + (fbm(x / 20.0, y / 20.0, 0, 4, 95) - 0.5) * 0.9) * smooth(1.0, 0.7, d))
        });
        self.fill([WHITE[0] - 4.0, WHITE[1] - 4.0, 16.0, 16.0], |_, _| ([1.0; 3], 1.0));
    }
    fn plants(&mut self) {
        let mut d = Dice(200_000);
        for b in TUFTS {
            for i in 0..46 {
                let (x, high, lean) = (64.0 + d.both() * 26.0, 50.0 + d.roll() * 70.0, d.both() * 34.0);
                let k = 0.45 + i as f32 / 46.0 * 0.5;
                let c = if d.roll() < 0.3 { [k, k * 0.95, k * 0.62] } else { [k * 0.85, k, k * 0.6] };
                let foot = 126.0 - d.roll() * 13.0 - (x - 64.0).abs() * 0.25;
                let (mut from, n) = ([x, foot], 5);
                for s in 1..=n {
                    let t = s as f32 / n as f32;
                    let to = [x + lean * t * t, foot - high * 0.88 * t * (1.0 - 0.25 * t * (lean / 34.0).abs())];
                    self.stroke(b, false, from, to, 1.9 * (1.0 - t * 0.7), times(c, 0.55 + 0.45 * t), 0.95);
                    from = to;
                }
            }
        }
        for (i, [b, small]) in PINE.into_iter().enumerate() {
            for s in 0..60 {
                let y = 598.0 - s as f32 * 9.0;
                self.dab(b, false, [150.0, y], 9.0 * (y / 600.0) + 1.0, times([0.33, 0.25, 0.18], 0.7 + d.roll() * 0.4), 1.0);
            }
            // Low branches first: those above hang over them.
            let n = 620;
            for s in 0..n {
                let t = 1.0 - s as f32 / n as f32;
                let y = 14.0 + t * 510.0;
                let wide = (6.0 + t.powf(0.85) * 128.0) * (0.7 + 0.3 * (t * (41.0 + i as f32 * 9.0)).sin().abs()) * (0.75 + d.roll() * 0.35);
                let side = d.both();
                let tip = [150.0 + side * wide, y + wide * (0.16 + 0.2 * (1.0 - side.abs())) + d.both() * 6.0];
                let sun = 0.5 - side * 0.42 + d.both() * 0.14;
                for k in 0..15 {
                    let q = (k as f32 + d.roll()) / 15.0;
                    let at = [mix(150.0, tip[0], q), mix(y, tip[1], q * q)];
                    let bright = (0.24 + 0.5 * q) * (0.5 + 0.8 * sun) * (0.8 + d.roll() * 0.4);
                    let c = blend([0.30, 0.44, 0.22], [0.62, 0.68, 0.34], sun.clamp(0.0, 1.0) * q);
                    let long = 7.0 + 6.0 * t;
                    self.stroke(b, false, at, [at[0] + side * long * 0.8 + d.both() * 4.0, at[1] + long * (0.35 + d.roll() * 0.6)], 1.25, times(c, bright * 1.25), 0.95);
                }
            }
            self.smaller(b, small);
        }
        let mut leaves = |to: &mut Canvas, b: Place, lobes: &[[f32; 3]], n: usize, colors: [Rgb; 2], leaf: f32| {
            for pass in 0..3 {
                for _ in 0..n {
                    let [x, y, r] = lobes[(d.roll() * lobes.len() as f32) as usize % lobes.len()];
                    let (a, q) = (d.roll() * std::f32::consts::TAU, d.roll().sqrt());
                    let (nx, ny) = (a.cos() * q, a.sin() * q);
                    // The back first and dark, then what the sun meets at the left and above.
                    let light = match pass {
                        0 => 0.22,
                        1 => 0.42 + 0.25 * (-nx * 0.6 - ny * 0.8),
                        _ => 0.62 + 0.42 * (-nx * 0.6 - ny * 0.8),
                    };
                    let hole = noise((x + nx * r) / (r * 0.35), (y + ny * r) / (r * 0.35), 0, 120 + pass);
                    if pass > 0 && hole < 0.34 {
                        continue;
                    }
                    let c = times(blend(colors[0], colors[1], d.roll()), (light * (0.8 + d.roll() * 0.4)).max(0.12));
                    let at = [b[2] * 0.0 + x + nx * r * 1.05, y + ny * r];
                    to.stroke(b, false, at, [at[0] + d.both() * leaf, at[1] + d.both() * leaf], leaf * 0.5, c, 0.95);
                }
            }
        };
        for s in 0..70 {
            let t = s as f32 / 70.0;
            self.dab(LEAFY[0], false, [240.0 + (t * 5.0).sin() * 6.0, 598.0 - t * 330.0], 17.0 - t * 9.0, times([0.36, 0.29, 0.22], 0.7 + noise(0.0, t * 40.0, 0, 7) * 0.5), 1.0);
        }
        leaves(self, LEAFY[0], &[[240.0, 130.0, 105.0], [140.0, 210.0, 95.0], [340.0, 200.0, 100.0], [235.0, 255.0, 120.0], [110.0, 315.0, 80.0], [370.0, 310.0, 85.0], [240.0, 350.0, 100.0]], 4200, [[0.42, 0.55, 0.2], [0.66, 0.68, 0.3]], 4.2);
        self.smaller(LEAFY[0], LEAFY[1]);
        leaves(self, BUSH[0][0], &[[170.0, 110.0, 90.0], [85.0, 165.0, 75.0], [255.0, 160.0, 78.0], [170.0, 180.0, 75.0]], 2000, [[0.36, 0.54, 0.2], [0.62, 0.72, 0.3]], 4.6);
        leaves(self, BUSH[1][0], &[[120.0, 120.0, 85.0], [220.0, 135.0, 88.0], [75.0, 185.0, 68.0], [270.0, 188.0, 65.0], [170.0, 190.0, 66.0]], 2000, [[0.45, 0.5, 0.2], [0.74, 0.66, 0.3]], 4.6);
        for [b, small] in BUSH {
            self.smaller(b, small);
        }
    }
    /// Changes the colours of a picture: what it is now, from left to right and from above, all from 0 to 1.
    fn paint(&mut self, b: Place, f: impl Fn(Rgb, f32, f32) -> Rgb) {
        for y in 0..b[3] as usize {
            for x in 0..b[2] as usize {
                let p = &mut self.px[(y + b[1] as usize) * self.w + x + b[0] as usize];
                let a = p[3];
                if a > 0.0 {
                    let c = f([p[0] / a, p[1] / a, p[2] / a], x as f32 / b[2], y as f32 / b[3]);
                    (0..3).for_each(|i| p[i] = c[i].clamp(0.0, 1.0) * a);
                }
            }
        }
    }
    /// What the other biomes need.
    fn biomes(&mut self) {
        self.fill(SAND[0], |x, y| {
            let n = fbm(x / 64.0, y / 64.0, 4, 4, 200);
            // Ripples from the wind, which come back at the edges of the tile.
            let wave = ((y / 256.0 * 13.0 + (x / 256.0 * std::f32::consts::TAU).sin() * 0.25 + n * 1.5) * std::f32::consts::TAU).sin();
            (times([1.0, 0.97, 0.9], 0.58 + n * 0.3 + wave * 0.05 + hash(x as i32, y as i32, 201) * 0.09), 1.0)
        });
        self.fill(SNOW[0], |x, y| {
            let n = fbm(x / 64.0, y / 64.0, 4, 5, 210);
            let glint = (hash(x as i32, y as i32, 211) - 0.97).max(0.0) * 8.0;
            (times([0.95, 0.98, 1.0], 0.62 + n * 0.3 + glint), 1.0)
        });
        self.fill(ASH[0], |x, y| {
            let n = fbm(x / 32.0, y / 32.0, 8, 5, 220);
            let crack = (fbm(x / 64.0, y / 64.0, 4, 4, 230) - 0.5).abs();
            let hot = smooth(0.016, 0.0, crack) * smooth(0.45, 0.6, fbm(x / 64.0, y / 64.0, 4, 2, 240));
            let k = (0.16 + n * 0.3 + hash(x as i32, y as i32, 221) * 0.05) * (1.0 - smooth(0.04, 0.0, crack) * 0.5);
            (blend(times([1.0, 0.95, 0.93], k), [1.0, 0.46, 0.1], hot), 1.0)
        });
        for t in [SAND, SNOW, ASH] {
            if t != ASH {
                self.even(t[0]);
            }
            self.smaller(t[0], t[1]);
            self.rim(t[0]);
            self.rim(t[1]);
        }

        self.smaller(LEAFY[0], AUTUMN[0]);
        self.paint(AUTUMN[0], |c, x, y| {
            let k = noise(x * 7.0, y * 8.0, 0, 250);
            let leaf = blend([1.75, 0.62, 0.3], [1.9, 1.15, 0.35], k);
            if c[1] > c[0] * 1.02 || y < 0.7 { [0, 1, 2].map(|i| c[1] * leaf[i]) } else { c }
        });
        self.smaller(PINE[0][0], SNOW_PINE[0]);
        self.paint(SNOW_PINE[0], |c, x, y| {
            let light = (c[0] + c[1] + c[2]) / 3.0;
            let snow = smooth(0.13, 0.3, light + (noise(x * 16.0, y * 34.0, 0, 260) - 0.5) * 0.2);
            blend(times(c, 0.85), times([0.9, 0.95, 1.0], 0.62 + light), snow)
        });

        let mut d = Dice(400_000);
        // A palm: a bent stem with rings, and long leaves that hang down.
        let (b, top) = (PALM[0], [162.0, 150.0]);
        for s in 0..170 {
            let t = s as f32 / 170.0;
            let (x, y) = (140.0 + t * t * 22.0, 476.0 - t * 326.0);
            let ring = 0.62 + 0.38 * ((s % 7) as f32 / 7.0);
            self.dab(b, false, [x, y], 11.0 - t * 4.5, times([0.5, 0.41, 0.3], ring), 1.0);
            self.dab(b, false, [x - 4.0, y], 4.0 - t * 1.5, times([0.72, 0.6, 0.45], ring), 0.6);
        }
        for s in 0..17 {
            let a = (s as f32 * 0.618).fract() * 2.0 - 1.0;
            let (long, rise) = (118.0 + d.roll() * 22.0, 30.0 + d.roll() * 75.0);
            let light = 0.5 + s as f32 / 17.0 * 0.5;
            let spot = |t: f32| [top[0] + a * long * t, top[1] - rise * t * 2.2 + (rise * 2.0 + 60.0 + a.abs() * 20.0) * t * t];
            for k in 0..46 {
                let t = (k as f32 + 1.0) / 46.0;
                let at = spot(t);
                let leaf = 34.0 * (1.0 - (t * 2.0 - 0.9).powi(2) * 0.7).max(0.15);
                for dir in [-1.0f32, 1.0] {
                    let c = blend([0.24, 0.42, 0.14], [0.56, 0.7, 0.26], d.roll() * light);
                    self.stroke(b, false, at, [at[0] + dir * leaf * 0.5 + a * 8.0, at[1] + leaf * (0.5 + d.roll() * 0.4)], 1.7, times(c, light), 0.95);
                }
            }
        }
        // A cactus with two arms, and its ribs.
        let b = CACTUS[0];
        for (from, to, r) in [([100.0, 296.0], [100.0, 34.0], 27.0f32), ([42.0, 170.0], [42.0, 92.0], 16.0), ([44.0, 172.0], [96.0, 184.0], 15.0), ([158.0, 138.0], [158.0, 66.0], 15.0), ([104.0, 152.0], [156.0, 140.0], 14.0)] {
            let n = 90;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let at = [mix(from[0], to[0], t), mix(from[1], to[1], t)];
                let flat = (from[0] - to[0]).abs() > 20.0;
                for k in -12..=12 {
                    let q = k as f32 / 12.0;
                    let round = (1.0 - q * q).max(0.0).sqrt();
                    let rib = 0.72 + 0.28 * (q.asin() * 8.0).cos();
                    let light = (0.62 - q * 0.42) * rib * (0.9 + d.roll() * 0.2);
                    let p = if flat { [at[0], at[1] + q * r] } else { [at[0] + q * r, at[1] - round * r * 0.5] };
                    self.dab(b, false, p, 1.6, times([0.5, 0.76, 0.4], light), 1.0);
                }
            }
        }
        // A burnt tree: branches that split again and again.
        let b = DEAD[0];
        let mut next = vec![([120.0f32, 398.0f32], 0.0f32, 118.0f32, 11.0f32)];
        while let Some((at, lean, long, thick)) = next.pop() {
            let to = [at[0] + lean.sin() * long, at[1] - lean.cos() * long];
            self.stroke(b, false, at, to, thick, [0.15, 0.125, 0.115], 1.0);
            self.stroke(b, false, [at[0] - thick * 0.4, at[1]], [to[0] - thick * 0.2, to[1]], thick * 0.35, [0.36, 0.31, 0.28], 0.8);
            if thick > 1.5 {
                for side in [-1.0f32, 1.0] {
                    next.push((to, (lean + side * (0.25 + d.roll() * 0.4)).clamp(-1.5, 1.5), long * (0.62 + d.roll() * 0.16), thick * 0.56));
                }
            }
        }
        // A cherry tree in bloom, and an acacia with its flat crown.
        self.smaller(LEAFY[0], CHERRY[0]);
        self.paint(CHERRY[0], |c, x, y| {
            let k = noise(x * 9.0, y * 10.0, 0, 270);
            let bloom = blend([2.1, 1.25, 1.55], [2.5, 1.95, 2.1], k);
            if c[1] > c[0] * 1.02 || y < 0.7 { [0, 1, 2].map(|i| (c[1] * 0.85 + 0.09) * bloom[i]) } else { c }
        });
        let b = ACACIA[0];
        self.stroke(b, false, [200.0, 298.0], [196.0, 190.0], 9.0, [0.3, 0.23, 0.17], 1.0);
        for (x, y) in [(90.0, 92.0), (140.0, 72.0), (200.0, 64.0), (262.0, 74.0), (318.0, 96.0)] {
            self.stroke(b, false, [197.0, 196.0], [x, y], 5.5, [0.32, 0.25, 0.18], 1.0);
        }
        for s in 0..5200 {
            // Flat clouds of leaves, the lower ones first and darker.
            let t = s as f32 / 5200.0;
            let (cx, cy, w) = [(200.0, 88.0, 176.0), (110.0, 92.0, 92.0), (300.0, 94.0, 86.0), (200.0, 62.0, 138.0), (150.0, 54.0, 84.0), (256.0, 56.0, 80.0)][(t * 6.0) as usize % 6];
            let (a, q) = (d.both(), d.both());
            let at = [cx + a * w, cy + q * 24.0 * (1.0 - a * a).max(0.0).sqrt()];
            let light = 0.42 + 0.34 * (1.0 - q) + t * 0.16 + d.roll() * 0.16;
            self.dab(b, false, at, 1.8 + d.roll() * 2.8, times([0.42, 0.46, 0.19], light), 0.9);
        }
        for [b, small] in [AUTUMN, SNOW_PINE, PALM, CACTUS, DEAD, CHERRY, ACACIA] {
            self.smaller(b, small);
        }
    }
    fn image(self) -> ColorImage {
        let bytes: Vec<u8> = self.px.iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect();
        ColorImage::from_rgba_premultiplied([self.w, self.px.len() / self.w], &bytes)
    }
}

/// What far things fade to.
pub const HAZE: [f32; 3] = [0.77, 0.83, 0.87];

/// The right end goes on at the left one, so that the picture can surround the eye.
fn sky() -> ColorImage {
    let mut c = Canvas { w: SKY[0], px: vec![[0.0; 4]; SKY[0] * SKY[1]] };
    // For each row of mountains: how high, how rough, its colour and how much haze lies before it.
    let rows: [(f32, i32, f32, Rgb, f32); 4] = [(120.0, 7, 0.0, [0.46, 0.48, 0.54], 0.42), (66.0, 9, 300.0, [0.34, 0.4, 0.4], 0.36), (38.0, 11, 700.0, [0.25, 0.34, 0.22], 0.3), (20.0, 17, 900.0, [0.22, 0.32, 0.15], 0.3)];
    let ridge = |k: usize, x: f32| {
        let (high, times, at, ..) = rows[k];
        let n = fbm(x / SKY[0] as f32 * times as f32 + at, k as f32 * 7.3, times, 6, 130 + k as u32);
        let sharp = 1.0 - (n * 2.0 - 1.0).abs();
        high * (0.25 + 0.75 * if k < 2 { sharp * sharp } else { n }) + if k == 3 { noise(x / SKY[0] as f32 * 410.0, 0.0, 410, 8) * 5.0 } else { 0.0 }
    };
    let tops: Vec<[f32; 4]> = (0..SKY[0]).map(|x| [0, 1, 2, 3].map(|k| ridge(k, x as f32))).collect();
    let all = |x: f32, y: f32| {
        let up = SKY_LINE - y;
        let e = (up / SKY_LINE).clamp(0.0, 1.0);
        let mut col = blend(HAZE, [0.24, 0.46, 0.78], e.powf(0.5));
        // Clouds get smaller and closer together towards the horizon.
        let (cx, cy) = ((x - 512.0) / 260.0 / (e + 0.22), 1.25 / (e + 0.22));
        let n = fbm(cx, cy * 1.9, 0, 6, 150);
        let cover = smooth(0.5, 0.7, n) * smooth(0.03, 0.25, e);
        if cover > 0.0 {
            let lit = (n - fbm(cx - 0.09, cy * 1.9 - 0.13, 0, 5, 150)) * 3.2;
            let white = blend([0.68, 0.73, 0.8], [1.0, 0.98, 0.95], (0.62 + lit).clamp(0.0, 1.0));
            col = blend(col, white, cover * 0.92);
        }
        for (k, (high, _, _, own, haze)) in rows.iter().enumerate() {
            let top = tops[(x as i32).rem_euclid(SKY[0] as i32) as usize][k];
            let below = top - up;
            if below <= 0.0 {
                continue;
            }
            // Folds in the slopes, lit from the left.
            let f = |x: f32| fbm(x / 26.0 + below / 60.0, (y + x * 0.3) / 34.0, 0, 5, 160 + k as u32);
            let light = ((f(x) - f(x - 2.0)) * 9.0 + 0.55).clamp(0.12, 1.15);
            let mut m = times(*own, 0.45 + light);
            if k == 0 {
                let snow = smooth(0.52, 0.72, up / high + (f(x) - 0.5) * 0.5);
                m = blend(m, times([0.93, 0.96, 1.0], 0.55 + light * 0.45), snow);
            }
            if k >= 2 {
                m = times(m, 0.72 + noise(x / 2.0, y / 2.6, 0, 170) * 0.5);
            }
            let fog = haze + (1.0 - haze) * smooth(high * 0.8, 0.0, up) * 0.6;
            col = blend(col, blend(m, HAZE, fog), below.min(1.0));
        }
        col
    };
    let wide = SKY[0] as f32;
    c.fill([0.0, 0.0, wide, SKY[1] as f32], |x, y| {
        let over = smooth(wide - 170.0, wide, x);
        (if over > 0.0 { blend(all(x, y), all(x - wide, y), over) } else { all(x, y) }, 1.0)
    });
    c.image()
}

pub fn pictures() -> [ColorImage; 2] {
    let mut c = Canvas { w: SIZE[0], px: vec![[0.0; 4]; SIZE[0] * SIZE[1]] };
    c.ground();
    c.materials();
    c.plants();
    c.biomes();
    [c.image(), sky()]
}
/// One tile cut out, so that it can be repeated without an end.
pub fn cut(from: &ColorImage, p: Place) -> ColorImage {
    let (x, y, w, h) = (p[0] as usize, p[1] as usize, p[2] as usize, p[3] as usize);
    ColorImage::new([w, h], (0..w * h).map(|i| from.pixels()[(y + i / w) * from.resolution()[0] + x + i % w]).collect())
}
