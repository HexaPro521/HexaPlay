//! Chess pieces, card suits and signs, drawn from simple shapes.

use crate::theme;
use eframe::egui::{Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions};

type P = (f32, f32);

fn circle(p: P, c: P, r: f32) -> f32 {
    (p.0 - c.0).hypot(p.1 - c.1) - r
}
/// Distance to the edge of a shape, negative inside.
fn poly(p: P, v: &[P]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (e, w) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
        d = d.min((w.0 - e.0 * t).hypot(w.1 - e.1 * t));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < e.0 * w.1 / e.1 + a.0 {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}
fn bar(p: P, x: P, y: P) -> f32 {
    poly(p, &[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]) - 0.015
}
fn min(v: &[f32]) -> f32 {
    v.iter().copied().fold(f32::MAX, f32::min)
}

/// Pawn, knight, bishop, rook, queen and king.
fn piece(k: usize, p: P) -> f32 {
    let foot = min(&[bar(p, (0.24, 0.76), (0.81, 0.87)), bar(p, (0.31, 0.69), (0.73, 0.82))]);
    let body = |top: f32, y: f32, low: f32| poly(p, &[(0.5 - top, y), (0.5 + top, y), (0.5 + low, 0.78), (0.5 - low, 0.78)]);
    foot.min(match k {
        0 => min(&[circle(p, (0.5, 0.34), 0.125), bar(p, (0.4, 0.6), (0.46, 0.49)), body(0.055, 0.42, 0.16)]),
        1 => poly(
            p,
            &[(0.33, 0.78), (0.36, 0.63), (0.49, 0.5), (0.44, 0.48), (0.35, 0.53), (0.27, 0.58), (0.2, 0.52), (0.23, 0.43), (0.31, 0.31), (0.36, 0.23), (0.36, 0.12), (0.45, 0.19), (0.57, 0.22), (0.67, 0.33), (0.71, 0.48), (0.7, 0.78)],
        ),
        2 => {
            let drop = min(&[circle(p, (0.5, 0.41), 0.135), poly(p, &[(0.5, 0.2), (0.62, 0.35), (0.5, 0.45), (0.38, 0.35)])]);
            // The cut in the hat.
            let cut = poly(p, &[(0.53, 0.37), (0.62, 0.24), (0.66, 0.27), (0.565, 0.4)]);
            min(&[drop.max(-cut), circle(p, (0.5, 0.17), 0.045), bar(p, (0.39, 0.61), (0.55, 0.58)), body(0.07, 0.5, 0.17)])
        }
        3 => min(&[bar(p, (0.3, 0.7), (0.29, 0.38)), bar(p, (0.3, 0.38), (0.18, 0.33)), bar(p, (0.46, 0.54), (0.18, 0.33)), bar(p, (0.62, 0.7), (0.18, 0.33)), body(0.14, 0.36, 0.18)]),
        4 => {
            let crown = poly(p, &[(0.2, 0.3), (0.35, 0.47), (0.37, 0.22), (0.46, 0.45), (0.5, 0.18), (0.54, 0.45), (0.63, 0.22), (0.65, 0.47), (0.8, 0.3), (0.69, 0.66), (0.67, 0.78), (0.33, 0.78), (0.31, 0.66)]);
            let balls = [(0.2, 0.28), (0.37, 0.2), (0.5, 0.16), (0.63, 0.2), (0.8, 0.28)].map(|c| circle(p, c, 0.04));
            crown.min(min(&balls))
        }
        _ => min(&[
            bar(p, (0.485, 0.515), (0.09, 0.32)),
            bar(p, (0.43, 0.57), (0.15, 0.18)),
            circle(p, (0.36, 0.45), 0.145),
            circle(p, (0.64, 0.45), 0.145),
            poly(p, &[(0.5, 0.28), (0.6, 0.42), (0.76, 0.53), (0.67, 0.78), (0.33, 0.78), (0.24, 0.53), (0.4, 0.42)]),
        ]),
    })
}
fn heart(p: P) -> f32 {
    min(&[circle(p, (0.32, 0.36), 0.2), circle(p, (0.68, 0.36), 0.2), poly(p, &[(0.168, 0.49), (0.32, 0.34), (0.68, 0.34), (0.832, 0.49), (0.5, 0.88)])])
}
/// Spade, heart, diamond, club, mine and flag.
fn sign(k: usize, p: P) -> f32 {
    let stem = poly(p, &[(0.5, 0.55), (0.64, 0.9), (0.36, 0.9)]);
    match k {
        0 => heart((p.0, 0.96 - p.1)).min(stem),
        1 => heart(p),
        2 => poly(p, &[(0.5, 0.1), (0.82, 0.5), (0.5, 0.9), (0.18, 0.5)]),
        3 => min(&[circle(p, (0.5, 0.29), 0.18), circle(p, (0.29, 0.56), 0.18), circle(p, (0.71, 0.56), 0.18), circle(p, (0.5, 0.48), 0.12), stem]),
        4 => {
            let q = |a: f32| (0.5 + (p.0 - 0.5) * a.cos() - (p.1 - 0.5) * a.sin(), 0.5 + (p.0 - 0.5) * a.sin() + (p.1 - 0.5) * a.cos());
            let turn = std::f32::consts::FRAC_PI_4;
            let rays = [0.0, 1.0, 2.0, 3.0].map(|i| bar(q(i * turn), (0.14, 0.86), (0.485, 0.515)));
            // A small light on the ball.
            min(&rays).min(circle(p, (0.5, 0.5), 0.26)).max(-circle(p, (0.41, 0.41), 0.06))
        }
        _ => min(&[bar(p, (0.36, 0.4), (0.16, 0.84)), poly(p, &[(0.39, 0.16), (0.78, 0.33), (0.39, 0.52)]), bar(p, (0.25, 0.59), (0.81, 0.85))]),
    }
}

const N: usize = 128;
fn picture(f: impl Fn(P) -> Color32) -> ColorImage {
    let at = |i: usize| (i as f32 + 0.5) / N as f32;
    ColorImage::new([N, N], (0..N * N).map(|i| f((at(i % N), at(i / N)))).collect())
}
/// 1 inside, 0 outside, with a soft edge.
fn cover(d: f32) -> f32 {
    (0.5 - d * N as f32 / 1.5).clamp(0.0, 1.0)
}

pub const SPADE: usize = 0;
pub const MINE: usize = 4;
pub const FLAG: usize = 5;

pub struct Art {
    white: Vec<TextureHandle>,
    black: Vec<TextureHandle>,
    plain: Vec<TextureHandle>,
    signs: Vec<TextureHandle>,
    pub back: TextureHandle,
}

impl Art {
    pub fn new(ctx: &Context) -> Art {
        let load = |name: String, i: ColorImage| ctx.load_texture(name, i, TextureOptions::LINEAR);
        let pieces = |name: &str, fill: Color32, edge: Color32| {
            (0..6)
                .map(|k| {
                    let img = picture(|p| {
                        let d = piece(k, p);
                        let eye = if k == 1 { cover(circle(p, (0.385, 0.34), 0.028)) } else { 0.0 };
                        let c = edge.lerp_to_gamma(fill, cover(d + 0.012) * (1.0 - eye));
                        c.gamma_multiply(cover(d - 0.018))
                    });
                    load(format!("{name}{k}"), img)
                })
                .collect()
        };
        let mask = |d: f32| Color32::from_white_alpha((cover(d) * 255.0) as u8);
        Art {
            white: pieces("white", theme::PIECE_LIGHT, theme::PIECE_DARK),
            black: pieces("black", theme::PIECE_DARK, Color32::from_gray(0xC8)),
            plain: (0..6).map(|k| load(format!("plain{k}"), picture(|p| mask(piece(k, p))))).collect(),
            signs: (0..6).map(|k| load(format!("sign{k}"), picture(|p| mask(sign(k, p))))).collect(),
            back: load("back".into(), ColorImage::from_rgba_unmultiplied([N, N], &hexa_ui::icon::rgba(&hexa_ui::PLAY, N))),
        }
    }
    pub fn put(&self, paint: &Painter, t: &TextureHandle, r: Rect, c: Color32) {
        paint.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), c);
    }
    /// A chess piece as in `rules_chess`: positive for white.
    pub fn piece(&self, paint: &Painter, p: i8, r: Rect) {
        let k = p.unsigned_abs() as usize - 1;
        self.put(paint, if p > 0 { &self.white[k] } else { &self.black[k] }, r, Color32::WHITE);
    }
    pub fn plain(&self, paint: &Painter, k: usize, r: Rect, c: Color32) {
        self.put(paint, &self.plain[k], r, c);
    }
    pub fn sign(&self, paint: &Painter, k: usize, r: Rect, c: Color32) {
        self.put(paint, &self.signs[k], r, c);
    }
}
