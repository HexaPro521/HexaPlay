//! Driving with a phone: buttons on the screen, or turning the phone like a steering wheel. HexaGames and HexaPlay have the
//! same file; change both.

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How somebody likes to drive on this phone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hands {
    /// Turning the phone steers.
    pub tilt: bool,
    /// The gas has a button. Otherwise it is always on.
    pub gas: bool,
}

/// How far the phone leans to the right, in degrees. Nothing without a sensor, or when the browser does not tell.
#[cfg(target_arch = "wasm32")]
pub fn lean() -> Option<f32> {
    Some(crate::web::tilt_lean() as f32).filter(|v| v.is_finite())
}
#[cfg(target_arch = "wasm32")]
pub fn can() -> bool {
    crate::web::tilt_can()
}
/// Listens to the sensor, or stops it. iPhones ask for permission at the next touch.
#[cfg(target_arch = "wasm32")]
pub fn want(on: bool) {
    crate::web::tilt_want(on);
}
#[cfg(not(target_arch = "wasm32"))]
thread_local!(static LEAN: std::cell::Cell<Option<Option<f32>>> = const { std::cell::Cell::new(None) });
#[cfg(not(target_arch = "wasm32"))]
pub fn lean() -> Option<f32> {
    LEAN.get().flatten()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn can() -> bool {
    LEAN.get().is_some()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn want(_: bool) {}
/// Whether to offer it: on phones, and on tablets.
pub fn offered(touch: bool) -> bool {
    can() || touch && cfg!(target_arch = "wasm32")
}
/// For tests: a phone with a sensor that says this, or nothing yet.
#[cfg(not(target_arch = "wasm32"))]
pub fn pretend(v: Option<f32>) {
    LEAN.set(Some(v));
}

/// From the lean to the wheel: a little does nothing, and 25 degrees are all of it.
pub fn wheel(lean: f32) -> f32 {
    ((lean.abs() - 2.0).max(0.0) / 23.0).min(1.0).copysign(lean)
}

/// The buttons on the screen: left, right, drift, brake and gas. Those without a size are not there.
pub struct Pads([(Pos2, f32); 5]);
impl Pads {
    /// `arrows`: left and right are needed though the phone steers, to choose something.
    pub fn new(r: Rect, h: Hands, drift: bool, arrows: bool) -> Pads {
        let b = (r.width() * 0.095).clamp(30.0, 48.0);
        let y = r.bottom() - b * 1.45;
        let (left, right) = (r.left(), r.right());
        let none = (r.center(), 0.0);
        let mut p = if h.tilt {
            let big = b * 1.3;
            let thumb = (pos2(right - b * 1.6, y), big);
            let wheel = |s: f32| if arrows { (pos2(r.center().x + s * b * 0.95, y), b * 0.85) } else { none };
            [wheel(-1.0), wheel(1.0), if h.gas { (pos2(right - b * 1.5, y - b * 2.6), b) } else { thumb }, (pos2(left + b * 1.6, y), big), if h.gas { thumb } else { none }]
        } else {
            let arrows = [(pos2(left + b * 1.3, y), b), (pos2(left + b * 3.6, y), b)];
            let (thumb, over) = ((pos2(right - b * 1.5, y), b * 1.2), (pos2(right - b * 1.4, y - b * 2.5), b * 0.85));
            if h.gas { [arrows[0], arrows[1], over, (pos2(right - b * 3.8, y + b * 0.2), b * 0.85), thumb] } else { [arrows[0], arrows[1], thumb, over, none] }
        };
        if !drift {
            p[2] = none;
        }
        Pads(p)
    }
    /// A finger beside a button counts too, as far as there is room.
    pub fn held(&self, fingers: &BTreeMap<u64, Pos2>) -> [bool; 5] {
        std::array::from_fn(|i| self.0[i].1 > 0.0 && fingers.values().any(|f| (*f - self.0[i].0).length() < self.0[i].1 * 1.2))
    }
    pub fn draw(&self, paint: &Painter, held: [bool; 5], accent: Color32, font: impl Fn(f32) -> FontId) {
        for (i, (at, b)) in self.0.iter().enumerate().filter(|(_, p)| p.1 > 0.0) {
            paint.circle(*at, *b, if held[i] { accent.gamma_multiply(0.55) } else { Color32::from_black_alpha(90) }, Stroke::new(1.5, Color32::from_white_alpha(120)));
            if i < 2 {
                let s = if i == 0 { -1.0 } else { 1.0 } * b * 0.4;
                paint.add(Shape::convex_polygon(vec![*at + vec2(s, 0.0), *at + vec2(-s * 0.7, -b * 0.42), *at + vec2(-s * 0.7, b * 0.42)], Color32::WHITE, Stroke::NONE));
            } else {
                let t = ["Drift", "Brake", "Gas"][i - 2];
                paint.text(*at + vec2(1.0, 1.5), Align2::CENTER_CENTER, t, font(b * 0.42), Color32::from_black_alpha(180));
                paint.text(*at, Align2::CENTER_CENTER, t, font(b * 0.42), Color32::WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_wheel() {
        assert!(wheel(1.0) == 0.0 && wheel(-1.5) == 0.0 && wheel(40.0) == 1.0 && wheel(-40.0) == -1.0);
        assert!(wheel(10.0) > 0.3 && wheel(10.0) < 0.4 && wheel(-10.0) == -wheel(10.0));
    }
    /// On every phone, upright and on its side, no two buttons touch and none leaves the screen.
    #[test]
    fn room_for_thumbs() {
        for (w, h) in [(300.0, 560.0), (366.0, 711.0), (800.0, 300.0), (1200.0, 700.0)] {
            let r = Rect::from_min_size(pos2(12.0, 80.0), vec2(w, h));
            for k in 0..8 {
                let p = Pads::new(r, Hands { tilt: k & 1 > 0, gas: k & 2 > 0 }, true, k & 4 > 0);
                let on: Vec<_> = p.0.iter().filter(|p| p.1 > 0.0).collect();
                assert_eq!(on.len(), if k & 1 > 0 { 2 } else { 4 } + (k & 2 > 0) as usize + if k & 5 == 5 { 2 } else { 0 });
                for (i, a) in on.iter().enumerate() {
                    assert!(r.contains_rect(Rect::from_center_size(a.0, vec2(a.1, a.1) * 2.0)), "{w} {k}");
                    assert!(on[..i].iter().all(|b| (a.0 - b.0).length() > a.1 + b.1), "{w} {k} {i}");
                }
            }
        }
    }
}
