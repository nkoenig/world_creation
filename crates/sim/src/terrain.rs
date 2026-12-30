//! Shape of the land. M0 uses layered noise. Plates, rivers and climate come in M2.

use crate::noise::{Rng, fbm, noise, smoothstep};
use glam::Vec3;

/// Planet radius in world units. Sea level sits exactly on it.
pub const RADIUS: f32 = 1000.0;
pub const MAX_HEIGHT: f32 = 60.0;

/// A flat map around one point on the planet: `x` is east and `y` is north, in world units.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub up: Vec3,
    pub east: Vec3,
    pub north: Vec3,
}

impl Site {
    pub fn new(up: Vec3) -> Self {
        let east = Vec3::Y.cross(up).normalize();
        Self { up, east, north: up.cross(east) }
    }

    pub fn direction(&self, x: f32, y: f32) -> Vec3 {
        (self.up * RADIUS + self.east * x + self.north * y).normalize()
    }

    /// `None` when the point is too far around the planet for a flat map.
    pub fn local(&self, direction: Vec3) -> Option<(f32, f32)> {
        let k = direction.dot(self.up);
        if k < 0.9 {
            return None;
        }
        let p = direction / k * RADIUS;
        Some((p.dot(self.east), p.dot(self.north)))
    }
}

#[derive(Clone, Debug)]
pub struct Terrain {
    offset: Vec3,
    /// Where the first village stands.
    pub site: Site,
}

impl Terrain {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(u64::from(seed));
        let offset = if seed == 0 { Vec3::ZERO } else { Vec3::new(rng.range(-50.0, 50.0), rng.range(-50.0, 50.0), rng.range(-50.0, 50.0)) };
        let mut terrain = Self { offset, site: Site::new(Vec3::X) };
        terrain.site = terrain.find_site();
        terrain
    }

    /// Height before the village site is flattened.
    fn wild_height(&self, d: Vec3) -> f32 {
        let p = d + self.offset;
        let warp = Vec3::new(fbm(p * 2.0 + 5.0, 3), fbm(p * 2.0 + 25.0, 3), fbm(p * 2.0 + 45.0, 3));
        let land = fbm(p * 1.55 + warp * 0.55 + 3.3, 6) - 0.035;
        let mut h = if land > 0.0 { land * 70.0 } else { land * 120.0 };
        let mountains = smoothstep(0.12, 0.36, land);
        if mountains > 0.0 {
            let ridge = 1.0 - fbm(p * 5.0 + warp * 0.8 + 60.0, 4).abs() * 2.6;
            h += mountains * ridge.max(0.0).powf(1.8) * 52.0;
        }
        let bumps = smoothstep(-0.02, 0.08, land);
        if bumps > 0.0 {
            h += fbm(p * 40.0, 4) * 2.2 * bumps;
        }
        h.clamp(-100.0, MAX_HEIGHT)
    }

    /// Height above sea level in world units.
    pub fn height(&self, d: Vec3) -> f32 {
        let mut h = self.wild_height(d);
        if let Some((x, y)) = self.site.local(d) {
            let r = x.hypot(y);
            if r < 150.0 {
                let flat = 2.4 + 0.5 * noise(d * RADIUS * 0.09) + 0.016 * r;
                h += (flat - h) * (1.0 - smoothstep(26.0, 110.0, r));
                let half_width = 2.6 + 0.02 * y.abs();
                let gap = (x - river_x(y)).abs();
                let carve = (1.0 - smoothstep(half_width, half_width + 4.5, gap)) * (1.0 - smoothstep(70.0, 140.0, r));
                h += (-1.6 - h) * carve;
            }
        }
        h
    }

    /// 0 is freezing and 1 is hot.
    pub fn temperature(&self, d: Vec3, height: f32) -> f32 {
        1.05 - d.y * d.y * 1.1 - height.max(0.0) * 0.006 + 0.16 * fbm((d + self.offset) * 4.0 + 9.0, 3)
    }

    /// 0 is dry and 1 is wet.
    pub fn moisture(&self, d: Vec3) -> f32 {
        0.5 + 0.95 * fbm((d + self.offset) * 2.6 + 80.0, 4)
    }

    /// Picks green lowland by water, with mountains to look at.
    fn find_site(&self) -> Site {
        let mut rng = Rng::new(11);
        let mut best = (f32::MIN, Site::new(Vec3::X));
        for _ in 0..6000 {
            let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(0.05, 0.6), rng.range(-1.0, 1.0)).normalize();
            if !(0.5..0.68).contains(&self.moisture(d)) {
                continue;
            }
            let h = self.wild_height(d);
            if !(2.0..9.0).contains(&h) || !(0.55..0.85).contains(&self.temperature(d, h)) {
                continue;
            }
            let site = Site::new(d);
            let water = (0..24)
                .filter(|&k| {
                    let (sin, cos) = (k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                    self.wild_height(site.direction(cos * 95.0, sin * 95.0)) < -1.0
                })
                .count() as f32
                / 24.0;
            let mut peak = 0f32;
            for k in -4..=4 {
                for y in [110.0, 150.0, 190.0] {
                    peak = peak.max(self.wild_height(site.direction(k as f32 * 22.0, y)));
                }
            }
            let score = peak.min(55.0) - (water - 0.3).abs() * 60.0;
            if score > best.0 {
                best = (score, site);
            }
        }
        best.1
    }
}

/// Center of the village river at a given north position, in site coordinates.
pub fn river_x(y: f32) -> f32 {
    9.0 * (y * 0.075).sin() + 3.5 * (y * 0.19 + 1.0).sin() + 11.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TileGrid;

    #[test]
    fn same_seed_same_world() {
        let (a, b, c) = (Terrain::new(7), Terrain::new(7), Terrain::new(8));
        let d = Vec3::new(0.3, 0.5, -0.8).normalize();
        assert_eq!(a.height(d), b.height(d));
        assert_eq!(a.site.up, b.site.up);
        assert_ne!(a.height(d), c.height(d));
    }

    #[test]
    fn worlds_have_both_land_and_sea() {
        let grid = TileGrid::new();
        for seed in 0..5 {
            let terrain = Terrain::new(seed);
            let land = grid.directions.iter().filter(|&&d| terrain.height(d) > 0.0).count();
            let share = land as f32 / grid.directions.len() as f32;
            assert!((0.2..0.75).contains(&share), "seed {seed}: land {share}");
        }
    }

    #[test]
    fn site_round_trips() {
        let site = Site::new(Vec3::new(0.4, 0.3, 0.8).normalize());
        let (x, y) = site.local(site.direction(25.0, -40.0)).unwrap();
        assert!((x - 25.0).abs() < 0.01 && (y + 40.0).abs() < 0.01);
    }
}
