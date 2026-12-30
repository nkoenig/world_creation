//! The planet's tiles: an icosahedron with every edge divided into 32 (TDD-02 section 2).

use glam::Vec3;
use std::collections::HashMap;

pub const EDGE_DIVISIONS: u32 = 32;
pub const TILE_COUNT: usize = 10 * (EDGE_DIVISIONS * EDGE_DIVISIONS) as usize + 2;
/// Marks the missing sixth neighbor of the 12 five-sided tiles.
pub const NO_TILE: u32 = u32::MAX;

/// Corner indices of the 20 faces, counter-clockwise seen from outside.
pub const FACES: [[usize; 3]; 20] = [
    [0, 11, 5],
    [0, 5, 1],
    [0, 1, 7],
    [0, 7, 10],
    [0, 10, 11],
    [1, 5, 9],
    [5, 11, 4],
    [11, 10, 2],
    [10, 7, 6],
    [7, 1, 8],
    [3, 9, 4],
    [3, 4, 2],
    [3, 2, 6],
    [3, 6, 8],
    [3, 8, 9],
    [4, 9, 5],
    [2, 4, 11],
    [6, 2, 10],
    [8, 6, 7],
    [9, 8, 1],
];

/// The 12 corners of a unit icosahedron.
pub fn corners() -> [Vec3; 12] {
    let g = (1.0 + 5f32.sqrt()) / 2.0;
    [
        (-1.0, g, 0.0),
        (1.0, g, 0.0),
        (-1.0, -g, 0.0),
        (1.0, -g, 0.0),
        (0.0, -1.0, g),
        (0.0, 1.0, g),
        (0.0, -1.0, -g),
        (0.0, 1.0, -g),
        (g, 0.0, -1.0),
        (g, 0.0, 1.0),
        (-g, 0.0, -1.0),
        (-g, 0.0, 1.0),
    ]
    .map(|(x, y, z)| Vec3::new(x, y, z).normalize())
}

/// A point on a face. `i` runs toward the second corner and `j` toward the third, out of `n`.
pub fn face_point(corners: &[Vec3; 12], face: usize, i: u32, j: u32, n: u32) -> Vec3 {
    let [a, b, c] = FACES[face].map(|k| corners[k]);
    (a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32)).normalize()
}

pub struct TileGrid {
    /// Unit direction from the planet's center to each tile.
    pub directions: Vec<Vec3>,
    pub neighbors: Vec<[u32; 6]>,
}

impl TileGrid {
    pub fn new() -> Self {
        let corners = corners();
        let n = EDGE_DIVISIONS;
        let mut directions = Vec::with_capacity(TILE_COUNT);
        let mut known: HashMap<[i32; 3], u32> = HashMap::with_capacity(TILE_COUNT);
        let mut neighbors = vec![[NO_TILE; 6]; TILE_COUNT];
        let mut tile = |p: Vec3| {
            let key = (p * 10_000.0).round().as_ivec3().to_array();
            // Points shared by two faces can round to different sides.
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(&id) = known.get(&[key[0] + dx, key[1] + dy, key[2] + dz]) {
                            return id;
                        }
                    }
                }
            }
            let id = directions.len() as u32;
            directions.push(p);
            known.insert(key, id);
            id
        };
        let mut link = |a: u32, b: u32| {
            let list = &mut neighbors[a as usize];
            if !list.contains(&b) {
                let slot = list.iter().position(|&t| t == NO_TILE).expect("at most 6 neighbors");
                list[slot] = b;
            }
        };
        for face in 0..20 {
            for i in 0..n {
                for j in 0..n - i {
                    let a = tile(face_point(&corners, face, i, j, n));
                    let b = tile(face_point(&corners, face, i + 1, j, n));
                    let c = tile(face_point(&corners, face, i, j + 1, n));
                    for (x, y) in [(a, b), (b, c), (c, a)] {
                        link(x, y);
                        link(y, x);
                    }
                }
            }
        }
        Self { directions, neighbors }
    }

    pub fn neighbors(&self, tile: u32) -> impl Iterator<Item = u32> + '_ {
        self.neighbors[tile as usize].iter().copied().filter(|&t| t != NO_TILE)
    }

    /// All tiles up to `steps` away, nearest first.
    pub fn within(&self, center: u32, steps: u32) -> Vec<u32> {
        let mut found = vec![center];
        let mut ring_start = 0;
        for _ in 0..steps {
            let ring_end = found.len();
            for k in ring_start..ring_end {
                for tile in self.neighbors(found[k]) {
                    if !found.contains(&tile) {
                        found.push(tile);
                    }
                }
            }
            ring_start = ring_end;
        }
        found
    }

    /// Finds the closest tile by walking downhill from `start`.
    pub fn nearest(&self, direction: Vec3, start: u32) -> u32 {
        let mut best = start;
        loop {
            let here = self.directions[best as usize].dot(direction);
            let next = self
                .neighbors(best)
                .max_by(|&a, &b| {
                    let score = |t: u32| self.directions[t as usize].dot(direction);
                    score(a).total_cmp(&score(b))
                })
                .expect("every tile has neighbors");
            if self.directions[next as usize].dot(direction) <= here {
                return best;
            }
            best = next;
        }
    }
}

impl Default for TileGrid {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_right_shape() {
        let grid = TileGrid::new();
        assert_eq!(grid.directions.len(), 10_242);
        let five_sided = (0..TILE_COUNT as u32).filter(|&t| grid.neighbors(t).count() == 5).count();
        let six_sided = (0..TILE_COUNT as u32).filter(|&t| grid.neighbors(t).count() == 6).count();
        assert_eq!((five_sided, six_sided), (12, 10_230));
    }

    #[test]
    fn neighbors_agree_and_are_close() {
        let grid = TileGrid::new();
        for t in 0..TILE_COUNT as u32 {
            for u in grid.neighbors(t) {
                assert!(grid.neighbors(u).any(|v| v == t));
                let gap = grid.directions[t as usize].distance(grid.directions[u as usize]) * 1000.0;
                assert!((25.0..50.0).contains(&gap), "gap {gap}");
            }
        }
    }

    #[test]
    fn nearest_matches_a_full_search() {
        let grid = TileGrid::new();
        let mut rng = crate::noise::Rng::new(3);
        for _ in 0..50 {
            let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize();
            let full = (0..TILE_COUNT).max_by(|&a, &b| grid.directions[a].dot(d).total_cmp(&grid.directions[b].dot(d)));
            assert_eq!(Some(grid.nearest(d, 0) as usize), full);
        }
    }
}
