//! Houses, trees and small things.

use crate::{
    look::{Rgb, dim, hex, mix},
    meshes::Shape,
};
use bevy::prelude::*;
use std::f32::consts::PI;

fn put(position: Vec3, rotation: Quat, scale: Vec3) -> Transform {
    Transform { translation: position, rotation, scale }
}

fn at(x: f32, y: f32, z: f32, scale: Vec3) -> Transform {
    put(Vec3::new(x, y, z), Quat::IDENTITY, scale)
}

/// About 2 units wide, with its door toward +Z. Windows go into `glow`.
pub fn house(solid: &mut Shape, glow: &mut Shape, t: Transform, look: usize, height: f32) {
    let wall = [hex(0xf2dfc0), hex(0xe8c9a0), hex(0xf0e6d8)][look % 3];
    let roof = [hex(0xd9704a), hex(0xd99a3c), hex(0x5e9aa8), hex(0xb8586a)][look % 4];
    let wood = hex(0x7a5238);
    let h = height;
    solid.lathe(t, &[(1.12, -0.6, hex(0x9a9088)), (1.1, 0.14, hex(0xb0a498)), (1.0, 0.14, dim(wall, 0.7)), (0.96, h, wall)], 12);
    solid.lathe(
        t,
        &[
            (0.9, h - 0.12, dim(roof, 0.4)),
            (1.42, h - 0.12, dim(roof, 0.6)),
            (1.45, h, dim(roof, 0.85)),
            (1.05, h + 0.42, roof),
            (1.08, h + 0.44, dim(roof, 0.85)),
            (0.62, h + 0.95, roof),
            (0.65, h + 0.97, dim(roof, 0.9)),
            (0.0, h + 1.65, mix(roof, hex(0xffffff), 0.15)),
        ],
        12,
    );
    solid.ball_detail = (6, 4);
    solid.ball(t * at(0.0, h + 1.7, 0.0, Vec3::splat(0.12)), hex(0xffd766));
    solid.cube(t * at(0.0, 0.42, 0.94, Vec3::new(0.58, 0.85, 0.16)), wood);
    solid.cylinder(t * put(Vec3::new(0.0, 0.84, 0.86), Quat::from_rotation_x(PI / 2.0), Vec3::new(0.29, 0.16, 0.29)), wood, 10);
    solid.cube(t * at(0.0, 0.40, 0.98, Vec3::new(0.42, 0.75, 0.14)), hex(0x4d3326));
    solid.cube(t * at(0.0, 0.03, 1.2, Vec3::new(0.7, 0.16, 0.34)), hex(0xb0a498));
    for angle in [-1.0f32, 1.0, 2.4, -2.4] {
        let r = Quat::from_rotation_y(angle);
        let on_wall = |x: f32, y: f32, z: f32, scale: Vec3| t * put(r * Vec3::new(x, y, z), r, scale);
        solid.cube(on_wall(0.0, 0.72, 0.95, Vec3::new(0.46, 0.46, 0.12)), wood);
        glow.cube(on_wall(0.0, 0.72, 0.985, Vec3::new(0.34, 0.34, 0.08)), hex(0xffc860));
        solid.cube(on_wall(0.0, 0.72, 1.0, Vec3::new(0.05, 0.36, 0.09)), wood);
        solid.cube(on_wall(0.0, 0.46, 1.04, Vec3::new(0.46, 0.1, 0.18)), wood);
        for (k, flower) in [0xff7fa0, 0xffe27a, 0xffffff].into_iter().enumerate() {
            solid.ball(on_wall((k as f32 - 1.0) * 0.14, 0.56, 1.05, Vec3::splat(0.075)), hex(flower));
        }
    }
    let chimney = Quat::from_rotation_y(2.2) * Vec3::X * 0.62;
    solid.cylinder(t * put(chimney + Vec3::Y * (h + 0.5), Quat::IDENTITY, Vec3::new(0.16, 0.75, 0.16)), hex(0xa89a90), 8);
}

#[derive(Clone, Copy)]
pub enum Tree {
    Leafy,
    Pine,
    Blossom,
}

/// Detail 0 is for far away, 1 for nearby and 2 for the village.
pub fn tree(out: &mut Shape, t: Transform, kind: Tree, detail: u8, variety: f32) {
    if detail > 0 {
        out.lathe(t, &[(0.15, -0.4, hex(0x7c5a40)), (0.12, 1.2, hex(0x7c5a40))], if detail == 2 { 6 } else { 4 });
    }
    let seed = variety * 50.0;
    let mut leaves = |x: f32, y: f32, z: f32, scale: Vec3, (low, high): (Rgb, Rgb)| {
        out.blob(t * at(x, y, z, scale), low, high, if detail == 2 { 2 } else { 1 }, 0.25, seed + x * 5.0);
    };
    match kind {
        Tree::Leafy | Tree::Blossom => {
            let colors = if matches!(kind, Tree::Blossom) {
                (hex(0xd8688c), hex(0xffc4d4))
            } else {
                [(hex(0x2f7d3c), hex(0x8ecb4e)), (hex(0x3b8a3a), hex(0xb4d455)), (hex(0x2b7550), hex(0x74bf62))][(variety * 2.99) as usize]
            };
            if detail == 0 {
                leaves(0.0, 1.45, 0.0, Vec3::new(1.15, 1.25, 1.15), colors);
            } else {
                leaves(0.0, 1.9, 0.0, Vec3::new(1.0, 0.95, 1.0), colors);
                leaves(0.55, 1.45, 0.2, Vec3::splat(0.65), colors);
            }
            if detail == 2 {
                leaves(-0.5, 1.55, -0.3, Vec3::splat(0.62), colors);
            }
        }
        Tree::Pine => {
            let (low, high) = (hex(0x1f5f4a), hex(0x4c9a62));
            let (layers, sides) = [(1, 5), (2, 6), (4, 8)][detail as usize];
            for k in 0..layers {
                let f = k as f32 * 4.0 / layers as f32;
                let tall = 1.05 * (4.0 / layers as f32).min(2.6);
                out.lathe(t * at(0.0, 0.5 + f * 0.62, 0.0, Vec3::ONE), &[(1.0 - f * 0.21, 0.0, low), (0.0, tall, high)], sides);
            }
        }
    }
}

pub fn rock(out: &mut Shape, t: Transform, seed: f32) {
    out.blob(t, hex(0x7f7a86), hex(0xc2bcc0), 2, 0.4, seed);
}

pub fn grass(out: &mut Shape, t: Transform, seed: f32) {
    let color = hex(if seed.fract().abs() < 0.5 { 0x6db548 } else { 0x93cc55 });
    for k in 0..4 {
        let (sin, cos) = (k as f32 * 1.7 + seed).sin_cos();
        let lean = Quat::from_rotation_x(0.35 * cos) * Quat::from_rotation_z(0.35 * sin);
        out.cone(t * put(Vec3::new(0.09 * cos, -0.02, 0.09 * sin), lean, Vec3::new(0.05, 0.3, 0.05)), color, 3);
    }
}

pub fn flowers(out: &mut Shape, t: Transform, seed: f32) {
    let color = hex([0xff6f91, 0xffd84f, 0xffffff, 0xb58cff][(seed.abs() * 7.3) as usize % 4]);
    out.ball_detail = (5, 3);
    for k in 0..3 {
        let (sin, cos) = (k as f32 * 2.1 + seed).sin_cos();
        out.cone(t * at(0.16 * cos, 0.0, 0.16 * sin, Vec3::new(0.02, 0.24, 0.02)), hex(0x4f9040), 3);
        out.ball(t * at(0.16 * cos, 0.22, 0.16 * sin, Vec3::new(0.06, 0.035, 0.06)), color);
    }
}
