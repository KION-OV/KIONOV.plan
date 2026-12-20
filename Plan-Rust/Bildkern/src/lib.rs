//! Gemeinsamer lokaler Bildkern. Rechtshändig in Metern. X nach rechts,
//! Z nach oben, das Y des CAD-Grundrisses wird am Übergang negiert.
use serde::{Deserialize, Serialize};
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::sync::atomic::{AtomicBool, Ordering};
pub type R<T> = Result<T, String>;
pub mod ausgabe;
pub mod baum;
pub mod cycles;
pub use ausgabe::{Card, Image, Route};
mod abschattung;
pub mod fassade;
pub mod kamera;
pub mod licht;
pub mod strahlen;
pub mod umfeld;
pub const SHADER: &str = include_str!("render.wgsl");
pub mod szene;
pub use baum::Tree;
pub use kamera::{Camera, Frame, Lens};
pub use licht::{Light, Paint, Recipe, Role};
pub use strahlen::{Quality, Raster, Shot};
pub use szene::{Face, Model};
#[repr(C)]
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Default,
    Serialize,
    Deserialize,
    bytemuck::Pod,
    bytemuck::Zeroable,
)]
pub struct V(pub f32, pub f32, pub f32);
impl V {
    pub const X: Self = Self(1., 0., 0.);
    pub const Y: Self = Self(0., 1., 0.);
    pub const Z: Self = Self(0., 0., 1.);
    pub const ZERO: Self = Self(0., 0., 0.);
    pub const ONE: Self = Self(1., 1., 1.);
    pub fn from(v: [f32; 3]) -> Self {
        Self(v[0], v[1], v[2])
    }
    pub fn xyz(self) -> [f32; 3] {
        [self.0, self.1, self.2]
    }
    pub fn dot(self, v: Self) -> f32 {
        self.0 * v.0 + self.1 * v.1 + self.2 * v.2
    }
    pub fn cross(self, v: Self) -> Self {
        Self(
            self.1 * v.2 - self.2 * v.1,
            self.2 * v.0 - self.0 * v.2,
            self.0 * v.1 - self.1 * v.0,
        )
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> Self {
        self / self.length().max(1e-14)
    }
    pub fn mulv(self, v: Self) -> Self {
        Self(self.0 * v.0, self.1 * v.1, self.2 * v.2)
    }
    pub fn component(self, n: usize) -> f32 {
        [self.0, self.1, self.2][n]
    }
    pub fn min(self, v: Self) -> Self {
        Self(self.0.min(v.0), self.1.min(v.1), self.2.min(v.2))
    }
    pub fn max(self, v: Self) -> Self {
        Self(self.0.max(v.0), self.1.max(v.1), self.2.max(v.2))
    }
    pub fn abs(self) -> Self {
        Self(self.0.abs(), self.1.abs(), self.2.abs())
    }
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self(f(self.0), f(self.1), f(self.2))
    }
    pub fn valid(self) -> bool {
        self.xyz().iter().all(|v| v.is_finite() && v.abs() < 2.0e6)
    }
    pub fn mix(self, b: Self, t: f32) -> Self {
        self * (1. - t) + b * t
    }
}
impl Add for V {
    type Output = Self;
    fn add(self, v: Self) -> Self {
        Self(self.0 + v.0, self.1 + v.1, self.2 + v.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, v: Self) -> Self {
        Self(self.0 - v.0, self.1 - v.1, self.2 - v.2)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, v: f32) -> Self {
        Self(self.0 * v, self.1 * v, self.2 * v)
    }
}
impl Div<f32> for V {
    type Output = Self;
    fn div(self, v: f32) -> Self {
        Self(self.0 / v, self.1 / v, self.2 / v)
    }
}
impl Neg for V {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0, -self.1, -self.2)
    }
}
pub fn active(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Acquire) {
        Err("Berechnung abgebrochen.".into())
    } else {
        Ok(())
    }
}
pub fn digest(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(b))
}
