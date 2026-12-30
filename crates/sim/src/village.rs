//! Where things stand in the test village. Built from the terrain, so it is the same every time.

use crate::noise::Rng;
use crate::terrain::{Terrain, river_x};

pub type Point = (f32, f32);

pub const PLAZA: Point = (-2.5, 1.5);
pub const HOUSES: usize = 30;
/// North position of the bridge.
pub const BRIDGE_Y: f32 = 3.0;
/// Village things all lie within this distance of the site.
pub const REACH: f32 = 40.0;

#[derive(Clone, Debug)]
pub struct VillageLayout {
    pub huts: Vec<Point>,
}

pub fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Distance from a point to a line between two others.
pub fn distance_to_line(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    distance(p, (a.0 + t * dx, a.1 + t * dy))
}

impl VillageLayout {
    pub fn new(terrain: &Terrain) -> Self {
        let mut rng = Rng::new(4242);
        let mut huts: Vec<Point> = Vec::new();
        for k in 0..20000 {
            if huts.len() >= HOUSES {
                break;
            }
            let angle = k as f32 * 2.399_963;
            // A few houses near the plaza first. The rest fill in from the outside, where they block fewer paths.
            let r = if huts.len() < 9 { rng.range(6.0, 15.0) } else { 36.0 - 0.0014 * k as f32 - rng.range(0.0, 9.0) };
            if r > REACH - 4.0 {
                continue;
            }
            let p = (PLAZA.0 + r * angle.cos(), PLAZA.1 + r * angle.sin());
            // The house and the whole path to the plaza must be dry, so nobody wades through the river.
            let dry = (0..=12).all(|k| {
                let t = k as f32 / 12.0;
                let q = (p.0 + (PLAZA.0 - p.0) * t, p.1 + (PLAZA.1 - p.1) * t);
                terrain.height(terrain.site.direction(q.0, q.1)) > 1.5
            });
            let in_view_gap = p.0 > -5.5 && p.0 < 4.5 && p.1 < -1.0 && p.1 > -15.0;
            if dry
                && !in_view_gap
                && !in_field(p, 1.8)
                && river_x(p.1) - p.0 > 6.5
                && huts.iter().all(|&h| distance(h, p) > 3.5 && distance_to_line(p, h, PLAZA) > 1.3 && distance_to_line(h, p, PLAZA) > 1.3)
                && distance_to_line(p, PLAZA, bridge_end()) > 2.2
            {
                huts.push(p);
            }
        }
        Self { huts }
    }

    /// Distance to the nearest path or open square. Paths run from every door to the plaza.
    pub fn path_distance(&self, p: Point) -> f32 {
        let spokes = self.huts.iter().map(|&h| distance_to_line(p, h, PLAZA)).fold(f32::MAX, f32::min);
        spokes.min((distance(p, PLAZA) - 2.6).max(0.0)).min(distance_to_line(p, PLAZA, bridge_end()) - 0.3)
    }

    pub fn hut_distance(&self, p: Point) -> f32 {
        self.huts.iter().map(|&h| distance(h, p)).fold(f32::MAX, f32::min)
    }

    /// Room for trees and rocks.
    pub fn is_free(&self, p: Point, margin: f32) -> bool {
        self.hut_distance(p) > 1.6 + margin && self.path_distance(p) > 0.7 + margin && !in_field(p, margin)
    }
}

pub fn in_field(p: Point, margin: f32) -> bool {
    p.0 > -27.0 - margin && p.0 < -15.5 + margin && p.1 > -13.0 - margin && p.1 < -3.0 + margin
}

/// Far bank of the river, where the bridge path ends.
pub fn bridge_end() -> Point {
    (river_x(BRIDGE_Y) + 14.0, BRIDGE_Y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_gets_a_full_village_on_dry_land() {
        for seed in 0..5 {
            let terrain = Terrain::new(seed);
            let layout = VillageLayout::new(&terrain);
            assert_eq!(layout.huts.len(), HOUSES, "seed {seed}");
            for (i, &h) in layout.huts.iter().enumerate() {
                assert!(terrain.height(terrain.site.direction(h.0, h.1)) > 1.0);
                assert!(layout.huts[..i].iter().all(|&o| distance(o, h) >= 3.5));
            }
        }
    }
}
