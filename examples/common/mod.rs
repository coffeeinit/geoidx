//! Tiny helpers shared by the examples (no external crates needed).
#![allow(dead_code)]

use std::f64::consts::TAU;

/// Bengaluru city center (MG Road area).
pub const BENGALURU: (f64, f64) = (12.9716, 77.5946);

/// Small deterministic random number generator so every run prints the same output.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[0, 1)`.
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform integer in `[0, n)`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

/// Move a coordinate by meters north / east (good enough for city scale).
pub fn offset(lat: f64, lon: f64, north_m: f64, east_m: f64) -> (f64, f64) {
    let dlat = north_m / 111_320.0;
    let dlon = east_m / (111_320.0 * lat.to_radians().cos());
    (lat + dlat, lon + dlon)
}

/// A random point uniformly spread inside a disc of `radius_m` around `center`.
pub fn scatter(rng: &mut Rng, center: (f64, f64), radius_m: f64) -> (f64, f64) {
    let theta = rng.f64() * TAU;
    let d = radius_m * rng.f64().sqrt();
    offset(center.0, center.1, d * theta.sin(), d * theta.cos())
}

/// Straight-line ETA in minutes at a given average speed.
pub fn eta_min(distance_m: f64, kmh: f64) -> f64 {
    distance_m / 1000.0 / kmh * 60.0
}

pub fn banner(title: &str) {
    println!("\n{}\n{}\n{}", "=".repeat(74), title, "=".repeat(74));
}
