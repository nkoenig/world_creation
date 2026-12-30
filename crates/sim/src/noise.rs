//! Small seeded noise. The same input always gives the same output.

use glam::Vec3;

/// Mixes three integers into a value from 0 to 1.
pub fn hash01(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(1_274_126_177)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth value noise from -1 to 1.
pub fn noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (x, y, z) = (cell.x as i32, cell.y as i32, cell.z as i32);
    let c = |dx, dy, dz| hash01(x + dx, y + dy, z + dz) * 2.0 - 1.0;
    let near = lerp(lerp(c(0, 0, 0), c(1, 0, 0), u.x), lerp(c(0, 1, 0), c(1, 1, 0), u.x), u.y);
    let far = lerp(lerp(c(0, 0, 1), c(1, 0, 1), u.x), lerp(c(0, 1, 1), c(1, 1, 1), u.x), u.y);
    lerp(near, far, u.z)
}

/// Layered noise, from -1 to 1.
pub fn fbm(mut p: Vec3, octaves: usize) -> f32 {
    let (mut amplitude, mut sum, mut total) = (0.5, 0.0, 0.0);
    for _ in 0..octaves {
        sum += amplitude * noise(p);
        total += amplitude;
        amplitude *= 0.5;
        p = p * 2.03 + Vec3::new(17.1, 3.7, 9.2);
    }
    sum / total
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Small random stream (xorshift). Not for the saved simulation streams, which come in M1.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }
}
