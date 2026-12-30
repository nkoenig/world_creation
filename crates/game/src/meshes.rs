//! Builds colored meshes from simple shapes. All M0 art is made here, in code.

use crate::look::{Rgb, dim, mix};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use sim::{
    grid,
    noise::{noise, smoothstep},
};
use std::{f32::consts::TAU, sync::LazyLock};

pub struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    parts: Vec<[f32; 2]>,
    pivots: Vec<[f32; 2]>,
    indices: Vec<u32>,
    /// Around and down, for `ball`.
    pub ball_detail: (u32, u32),
    /// Which moving part new points belong to. Only creatures use it.
    pub part: f32,
    /// The point that part turns around. Only creatures use it.
    pub pivot: Vec3,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            positions: vec![],
            normals: vec![],
            colors: vec![],
            parts: vec![],
            pivots: vec![],
            indices: vec![],
            ball_detail: (10, 7),
            part: 0.0,
            pivot: Vec3::ZERO,
        }
    }
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Lowest and highest corner of the box around everything.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let points = || self.positions.iter().map(|&p| Vec3::from(p));
        (points().fold(Vec3::INFINITY, Vec3::min), points().fold(Vec3::NEG_INFINITY, Vec3::max))
    }

    fn point(&mut self, p: Vec3, n: Vec3, c: Rgb) {
        self.positions.push(p.into());
        self.normals.push(n.into());
        self.colors.push([c[0], c[1], c[2], 1.0]);
        self.parts.push([self.part, self.pivot.x]);
        self.pivots.push([self.pivot.y, self.pivot.z]);
    }

    /// One flat-shaded triangle, counter-clockwise seen from outside.
    pub fn triangle(&mut self, corners: [Vec3; 3], colors: [Rgb; 3]) {
        let [a, b, c] = corners;
        self.triangle_with_normal(corners, colors, (b - a).cross(c - a).normalize_or_zero());
    }

    pub fn triangle_with_normal(&mut self, corners: [Vec3; 3], colors: [Rgb; 3], normal: Vec3) {
        for (p, c) in corners.into_iter().zip(colors) {
            self.indices.push(self.positions.len() as u32);
            self.point(p, normal, c);
        }
    }

    pub fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }

    /// Like `into_mesh`, and keeps the part numbers and pivots for the creature shader.
    pub fn into_creature_mesh(mut self) -> Mesh {
        let parts = std::mem::take(&mut self.parts);
        let pivots = std::mem::take(&mut self.pivots);
        self.into_mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, parts).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, pivots)
    }

    pub fn ball(&mut self, t: Transform, color: Rgb) {
        self.ball_blend(t, color, color);
    }

    /// Smooth ellipsoid. The color blends from bottom to top.
    pub fn ball_blend(&mut self, t: Transform, low: Rgb, high: Rgb) {
        let (around, down) = self.ball_detail;
        let base = self.positions.len() as u32;
        for v in 0..=down {
            let (sin_v, cos_v) = (v as f32 / down as f32 * TAU / 2.0).sin_cos();
            for u in 0..=around {
                let (sin_u, cos_u) = (u as f32 / around as f32 * TAU).sin_cos();
                let d = Vec3::new(sin_v * cos_u, cos_v, sin_v * sin_u);
                self.point(t.transform_point(d), (t.rotation * (d / t.scale)).normalize(), mix(low, high, smoothstep(-0.7, 0.5, d.y)));
            }
        }
        for v in 0..down {
            for u in 0..around {
                let a = base + v * (around + 1) + u;
                let b = a + around + 1;
                if v > 0 {
                    self.indices.extend([a, a + 1, b]);
                }
                if v + 1 < down {
                    self.indices.extend([a + 1, b + 1, b]);
                }
            }
        }
    }

    /// Spins a profile of (radius, height, color) around the up axis.
    pub fn lathe(&mut self, t: Transform, profile: &[(f32, f32, Rgb)], sides: u32) {
        for pair in profile.windows(2) {
            let ((r0, y0, c0), (r1, y1, c1)) = (pair[0], pair[1]);
            for k in 0..sides {
                let at = |r: f32, y: f32, k: u32| {
                    let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
                    t.transform_point(Vec3::new(r * cos, y, r * sin))
                };
                let (a, b, c, d) = (at(r0, y0, k), at(r0, y0, k + 1), at(r1, y1, k), at(r1, y1, k + 1));
                if r0 > 1e-4 {
                    self.triangle([a, c, b], [c0, c1, c0]);
                }
                if r1 > 1e-4 {
                    self.triangle([b, c, d], [c0, c1, c1]);
                }
            }
        }
    }

    pub fn cone(&mut self, t: Transform, color: Rgb, sides: u32) {
        self.lathe(t, &[(1.0, 0.0, dim(color, 0.8)), (0.0, 1.0, color)], sides);
    }

    pub fn cylinder(&mut self, t: Transform, color: Rgb, sides: u32) {
        self.lathe(t, &[(1.0, 0.0, color), (1.0, 1.0, color), (0.0, 1.0, color)], sides);
    }

    pub fn cube(&mut self, t: Transform, color: Rgb) {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for n in [axis, -axis] {
                let u = if axis == Vec3::Y { Vec3::X } else { Vec3::Y };
                let v = n.cross(u);
                let at = |a: f32, b: f32| t.transform_point((n + u * a + v * b) * 0.5);
                self.triangle([at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0)], [color; 3]);
                self.triangle([at(-1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], [color; 3]);
            }
        }
    }

    /// Chunky blob for leaves, rocks and clouds. Detail is 1 (20 triangles), 2 (80) or 3 (180).
    pub fn blob(&mut self, t: Transform, low: Rgb, high: Rgb, detail: usize, rough: f32, seed: f32) {
        for face in &UNIT_BLOBS[detail - 1] {
            let bumpy = face.map(|v| v * (1.0 + rough * noise(v * 2.3 + seed)));
            let middle = (face[0].y + face[1].y + face[2].y) / 3.0;
            self.triangle(bumpy.map(|v| t.transform_point(v)), [mix(low, high, smoothstep(-0.8, 0.8, middle)); 3]);
        }
    }

    pub fn star(&mut self, t: Transform, color: Rgb) {
        let rim = |k: u32| {
            let (sin, cos) = (k as f32 / 10.0 * TAU + TAU / 4.0).sin_cos();
            let r = if k.is_multiple_of(2) { 1.0 } else { 0.48 };
            t.transform_point(Vec3::new(r * cos, r * sin, 0.0))
        };
        let front = t.transform_point(Vec3::Z * 0.32);
        let back = t.transform_point(Vec3::Z * -0.32);
        for k in 0..10 {
            self.triangle([front, rim(k), rim(k + 1)], [color; 3]);
            self.triangle([back, rim(k + 1), rim(k)], [color; 3]);
        }
    }
}

static UNIT_BLOBS: LazyLock<[Vec<[Vec3; 3]>; 3]> = LazyLock::new(|| [1, 2, 3].map(sphere_faces));

/// Triangles of a sphere, with each icosahedron edge divided into `n`.
pub fn sphere_faces(n: u32) -> Vec<[Vec3; 3]> {
    let corners = grid::corners();
    let mut out = Vec::with_capacity((20 * n * n) as usize);
    for face in 0..20 {
        let at = |i, j| grid::face_point(&corners, face, i, j, n);
        for i in 0..n {
            for j in 0..n - i {
                out.push([at(i, j), at(i + 1, j), at(i, j + 1)]);
                if i + j + 1 < n {
                    out.push([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
    }
    out
}

/// Stands something on the planet. `yaw` turns it around its own up axis.
pub fn standing(position: Vec3, up: Vec3, yaw: f32, scale: Vec3) -> Transform {
    Transform { translation: position, rotation: Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(yaw), scale }
}

/// Same, and turned so that its front (+Z) points toward `target`.
pub fn facing(position: Vec3, up: Vec3, target: Vec3, scale: f32) -> Transform {
    let forward = (target - position).reject_from_normalized(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    Transform {
        translation: position,
        rotation: Quat::from_mat3(&Mat3::from_cols(up.cross(forward), up, forward)),
        scale: Vec3::splat(scale),
    }
}
