//! Colors of the world.

use crate::{Map, Place};
use bevy::prelude::*;
use sim::{
    noise::{fbm, noise, smoothstep},
    terrain::RADIUS,
    village::{REACH, in_field},
};
use std::sync::Arc;

/// Linear RGB.
pub type Rgb = [f32; 3];

pub fn hex(value: u32) -> Rgb {
    let c = Color::srgb_u8((value >> 16) as u8, (value >> 8) as u8, value as u8).to_linear();
    [c.red, c.green, c.blue]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

pub fn dim(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}

/// Ground color from place, height and slope. Slope is 0 when flat and 1 when vertical.
pub fn ground(map: &Map, places: &[Arc<Place>], d: Vec3, height: f32, slope: f32) -> Rgb {
    let sand_dry = hex(0xf0dca0);
    if height < 0.0 {
        return mix(hex(0xd9c48a), hex(0x2a6f86), smoothstep(0.0, 12.0, -height));
    }
    let warmth = map.terrain.temperature(d, height);
    let wet = map.terrain.moisture(d);
    let speckle = 0.5 + 0.5 * fbm(d * 90.0, 3);
    let grass = mix(hex(0x8fc04a), hex(0x5da23f), speckle);
    let desert = mix(hex(0xd8b45c), hex(0xe6c97a), speckle);
    let jungle = mix(hex(0x2f8a48), hex(0x44a052), speckle);
    let tundra = mix(hex(0x8fa57a), hex(0x7e9a86), speckle);
    let rock = mix(hex(0x9a8576), hex(0x7d7078), speckle);
    let mut c = mix(desert, grass, smoothstep(0.36, 0.5, wet));
    c = mix(c, jungle, smoothstep(0.55, 0.7, wet) * smoothstep(0.45, 0.65, warmth));
    c = mix(tundra, c, smoothstep(0.2, 0.36, warmth));
    c = mix(c, rock, smoothstep(0.22, 0.42, slope).max(smoothstep(24.0, 36.0, height)));
    c = mix(hex(0xf4f8ff), c, smoothstep(0.08, 0.17, warmth));
    let snow = smoothstep(36.0, 44.0, height + 6.0 * (speckle - 0.5)) * (1.0 - smoothstep(0.45, 0.7, slope));
    c = mix(c, hex(0xf8fbff), snow);
    c = mix(sand_dry, c, smoothstep(0.5, 1.5, height + 0.4 * speckle));
    places.iter().fold(c, |c, place| village_ground(place, d, height, c))
}

/// Paths, fields and soft shade under houses.
fn village_ground(place: &Place, d: Vec3, height: f32, wild: Rgb) -> Rgb {
    let Some(p) = place.plan.site.local(d) else { return wild };
    if height < 0.4 || p.0.hypot(p.1) > REACH + 8.0 {
        return wild;
    }
    let dirt = 1.0 - smoothstep(0.35, 0.95, place.layout.path_distance(p));
    let dust = mix(hex(0xe3c48c), hex(0xd2ab74), 0.5 + 0.5 * noise(d * RADIUS * 0.9));
    let mut c = mix(wild, dust, dirt * 0.9);
    if place.layout.first && in_field(p, 0.0) {
        c = if p.0.rem_euclid(1.6) < 0.8 { hex(0x8a5a3c) } else { hex(0x9e6a46) };
    }
    dim(c, 0.55 + 0.45 * smoothstep(0.9, 2.1, place.layout.hut_distance(p)))
}

pub fn sea(height: f32) -> Rgb {
    if height > -0.45 {
        return hex(0xf2fffb);
    }
    let shallow = mix(hex(0x4fd0c8), hex(0x1c86bd), smoothstep(1.0, 9.0, -height));
    mix(shallow, hex(0x14559c), smoothstep(8.0, 45.0, -height))
}
