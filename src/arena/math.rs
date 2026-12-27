//! Numbers that come out the same on every device: only basic operations and square roots, no sine of the system.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn v(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}
pub const O: V3 = v(0.0, 0.0, 0.0);
impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V3 {
        let l = self.len();
        if l < 1e-6 { O } else { self * (1.0 / l) }
    }
    /// Without the height.
    pub fn flat(self) -> V3 {
        v(self.x, 0.0, self.z)
    }
    /// A quarter turn seen from above.
    pub fn side(self) -> V3 {
        v(-self.z, self.y, self.x)
    }
    pub fn at(self, y: f32) -> V3 {
        v(self.x, y, self.z)
    }
    pub fn mix(self, o: V3, k: f32) -> V3 {
        self + (o - self) * k
    }
}
impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        self * -1.0
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl SubAssign for V3 {
    fn sub_assign(&mut self, o: V3) {
        *self = *self - o;
    }
}

pub const TAU: f32 = std::f32::consts::TAU;
pub const PI: f32 = std::f32::consts::PI;
/// Close enough to a sine for games, and the same everywhere.
pub fn sin(x: f32) -> f32 {
    let x = x - (x / TAU + 0.5).floor() * TAU;
    let y = 4.0 / PI * x - 4.0 / (PI * PI) * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}
pub fn cos(x: f32) -> f32 {
    sin(x + PI / 2.0)
}
/// On the floor: 0 is to the right, a quarter turn is towards the viewer.
pub fn dir(a: f32) -> V3 {
    v(cos(a), 0.0, sin(a))
}
/// Up and down between 0 and 1, evenly.
pub fn swing(t: f32) -> f32 {
    let f = t - t.floor();
    if f < 0.5 { f * 2.0 } else { 2.0 - f * 2.0 }
}
