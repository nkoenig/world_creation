//! Compares a picture of the game with an approved one, so the look never changes by accident.
//!
//! Pictures are shrunk first. That hides the tiny differences between graphics drivers and keeps the files small.

/// Pixels per side that become one cell.
pub const CELL: usize = 4;
/// A cell has changed when any color channel moved by more than this, out of 255.
const NOTICEABLE: u8 = 16;
/// The picture has changed when more than this share of its cells did.
pub const ALLOWED: f32 = 0.01;

/// A small RGBA picture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Small {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Small {
    /// Averages blocks of an RGBA picture. Leftover pixels at the right and bottom are dropped.
    pub fn shrink(pixels: &[u8], full_width: usize) -> Self {
        let (width, height) = (full_width / CELL, pixels.len() / 4 / full_width / CELL);
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                for channel in 0..4 {
                    let sum: usize = (0..CELL * CELL)
                        .map(|k| {
                            let (px, py) = (x * CELL + k % CELL, y * CELL + k / CELL);
                            pixels[(py * full_width + px) * 4 + channel] as usize
                        })
                        .sum();
                    out.push((sum / (CELL * CELL)) as u8);
                }
            }
        }
        Self { width, height, pixels: out }
    }

    /// Share of cells that look different, from 0 to 1. Different sizes count as completely different.
    pub fn difference(&self, other: &Self) -> f32 {
        if (self.width, self.height) != (other.width, other.height) {
            return 1.0;
        }
        let cells = self.pixels.chunks(4).zip(other.pixels.chunks(4));
        let changed = cells.filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > NOTICEABLE)).count();
        changed as f32 / (self.width * self.height).max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 80 by 40 pixels, which is 200 cells.
    fn picture(color: impl Fn(usize, usize) -> u8) -> Small {
        let pixels: Vec<u8> = (0..40 * 80).flat_map(|k| [color(k % 80, k / 80); 4]).collect();
        Small::shrink(&pixels, 80)
    }

    #[test]
    fn shrinks_by_averaging() {
        let small = picture(|x, _| if x % 2 == 0 { 100 } else { 200 });
        assert_eq!((small.width, small.height), (20, 10));
        assert!(small.pixels.iter().all(|&v| v == 150));
    }

    #[test]
    fn ignores_driver_noise() {
        let noisy = picture(|x, y| 120 + ((x * 7 + y * 13) % 9) as u8);
        assert_eq!(noisy.difference(&picture(|_, _| 120)), 0.0);
    }

    #[test]
    fn notices_something_missing() {
        let with_house = picture(|x, y| if x < 12 && y < 8 { 220 } else { 90 });
        let difference = with_house.difference(&picture(|_, _| 90));
        assert!((difference - 0.03).abs() < 1e-5);
        assert!(difference > ALLOWED);
    }

    #[test]
    fn different_sizes_never_match() {
        let other = Small::shrink(&[0; 40 * 40 * 4], 40);
        assert_eq!(picture(|_, _| 0).difference(&other), 1.0);
    }
}
