//! Builds a creature's mesh from swappable parts (TDD-03 section 5).
//!
//! Every shape here is a placeholder. To replace a part, change only its own function: the body decides
//! where the other parts attach, so a new head or tail fits every body.

use crate::{
    look::{Rgb, dim, hex, mix},
    meshes::Shape,
};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// How a point moves. The shader has the same numbers.
pub mod part {
    pub const BODY: f32 = 0.0;
    pub const HEAD: f32 = 1.0;
    pub const ARM_LEFT: f32 = 2.0;
    pub const ARM_RIGHT: f32 = 3.0;
    pub const LEG_LEFT: f32 = 4.0;
    pub const LEG_RIGHT: f32 = 5.0;
    pub const TAIL: f32 = 6.0;
}

/// Colors shared by every creature.
const WHITE: u32 = 0xffffff;
const EYE: u32 = 0x2a2238;
const CHEEK: u32 = 0xff9aa0;
const NOSE: u32 = 0x5a3a48;
const MOUTH: u32 = 0x8a3a48;
const HORN: u32 = 0xf0e6d8;

macro_rules! kind {
    ($(#[$doc:meta])* $name:ident { $($option:ident),* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name { $($option),* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$option),*];
        }
    };
}

kind!(
    /// The body plan. It decides where everything else attaches.
    Body { TwoLegs, FourLegs, Slider }
);
kind!(Head { LongEars, Snout, Horns, Beak });
kind!(
    /// Sliders have none, whatever this says.
    Legs { Paws, Hooves, Webbed, Stilts }
);
kind!(Tail { Beads, Plume, Stub, Spikes });
kind!(Pattern { Belly, Plain, Stripes, Spots, Socks });

/// Everything that decides how one species looks. Colors are sRGB hex values from the palette in `docs/ART.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Species {
    pub body: Body,
    pub head: Head,
    pub legs: Legs,
    pub tail: Tail,
    pub pattern: Pattern,
    pub skin: u32,
    pub belly: u32,
    pub accent: u32,
}

impl Species {
    /// The creature from the approved prototype pictures.
    pub const STARTER: Self = Self {
        body: Body::TwoLegs,
        head: Head::LongEars,
        legs: Legs::Paws,
        tail: Tail::Beads,
        pattern: Pattern::Belly,
        skin: 0x54b8b0,
        belly: 0xf6ecc8,
        accent: 0xf28c5a,
    };

    /// Six very different placeholders. Together they use every part.
    pub const PLACEHOLDERS: [Self; 6] = [
        Self::STARTER,
        Self {
            body: Body::FourLegs,
            head: Head::Snout,
            legs: Legs::Hooves,
            tail: Tail::Plume,
            pattern: Pattern::Stripes,
            skin: 0xffc860,
            belly: 0xf6ecc8,
            accent: 0x7a5238,
        },
        Self {
            body: Body::Slider,
            head: Head::Horns,
            legs: Legs::Paws,
            tail: Tail::Stub,
            pattern: Pattern::Spots,
            skin: 0xb58cff,
            belly: 0xf6ecc8,
            accent: 0xffc4d4,
        },
        Self {
            body: Body::TwoLegs,
            head: Head::Beak,
            legs: Legs::Webbed,
            tail: Tail::Plume,
            pattern: Pattern::Belly,
            skin: 0x1c86bd,
            belly: 0xf2fffb,
            accent: 0xffc23a,
        },
        Self {
            body: Body::FourLegs,
            head: Head::Horns,
            legs: Legs::Stilts,
            tail: Tail::Spikes,
            pattern: Pattern::Plain,
            skin: 0x8ecb4e,
            belly: 0xf6ecc8,
            accent: 0x2f7d3c,
        },
        Self {
            body: Body::TwoLegs,
            head: Head::Snout,
            legs: Legs::Paws,
            tail: Tail::Stub,
            pattern: Pattern::Socks,
            skin: 0xd8688c,
            belly: 0xf6ecc8,
            accent: 0x5a3a48,
        },
    ];

    /// Feet at zero, front toward +Z, about 1 unit tall. `near` is the detailed version.
    pub fn shape(&self, near: bool) -> Shape {
        let mut kit = Kit {
            s: Shape::default(),
            near,
            skin: hex(self.skin),
            shade: dim(hex(self.skin), 0.62),
            belly: hex(self.belly),
            accent: hex(self.accent),
            limb: hex(if self.pattern == Pattern::Socks { self.accent } else { self.skin }),
        };
        let frame = kit.torso(self.body);
        kit.pattern(self.pattern, &frame);
        kit.head(self.head, frame.neck);
        if self.body != Body::FourLegs {
            kit.arms(frame.shoulder);
        }
        for &(hip, swaps) in &frame.hips {
            kit.legs(self.legs, hip, swaps);
        }
        kit.tail(self.tail, frame.tail);
        kit.s
    }
}

/// A stretched ball: middle, then half its width, height and depth.
fn ball(at: Vec3, w: f32, h: f32, d: f32) -> Transform {
    Transform::from_translation(at).with_scale(Vec3::new(w, h, d))
}

/// Where parts attach to a body.
struct Frame {
    middle: Vec3,
    size: Vec3,
    neck: Vec3,
    /// The right one. The left one is its mirror image.
    shoulder: Vec3,
    /// Right hip of each pair of legs, and whether that pair steps opposite to the other one.
    hips: Vec<(Vec3, bool)>,
    tail: Vec3,
    /// Lies along Z instead of standing up.
    long: bool,
}

struct Kit {
    s: Shape,
    near: bool,
    skin: Rgb,
    shade: Rgb,
    belly: Rgb,
    accent: Rgb,
    /// Arms and legs.
    limb: Rgb,
}

impl Kit {
    fn big(&mut self) {
        self.s.ball_detail = if self.near { (11, 8) } else { (6, 4) };
    }

    fn small(&mut self) {
        self.s.ball_detail = if self.near { (6, 4) } else { (4, 3) };
    }

    /// Following points belong to a part that turns around `pivot`.
    fn part(&mut self, part: f32, pivot: Vec3) {
        self.s.part = part;
        self.s.pivot = pivot;
    }

    fn torso(&mut self, body: Body) -> Frame {
        let frame = match body {
            Body::TwoLegs => Frame {
                middle: Vec3::new(0.0, 0.42, 0.0),
                size: Vec3::new(0.27, 0.29, 0.25),
                neck: Vec3::new(0.0, 0.66, 0.0),
                shoulder: Vec3::new(0.27, 0.52, 0.05),
                hips: vec![(Vec3::new(0.13, 0.26, 0.0), false)],
                tail: Vec3::new(0.0, 0.24, -0.2),
                long: false,
            },
            Body::FourLegs => Frame {
                middle: Vec3::new(0.0, 0.42, -0.06),
                size: Vec3::new(0.25, 0.23, 0.38),
                neck: Vec3::new(0.0, 0.58, 0.2),
                shoulder: Vec3::ZERO,
                hips: vec![(Vec3::new(0.14, 0.28, 0.14), true), (Vec3::new(0.14, 0.28, -0.26), false)],
                tail: Vec3::new(0.0, 0.42, -0.4),
                long: true,
            },
            Body::Slider => Frame {
                middle: Vec3::new(0.0, 0.32, 0.0),
                size: Vec3::new(0.25, 0.32, 0.23),
                neck: Vec3::new(0.0, 0.58, 0.0),
                shoulder: Vec3::new(0.24, 0.44, 0.05),
                hips: vec![],
                tail: Vec3::new(0.0, 0.1, -0.45),
                long: false,
            },
        };
        self.part(part::BODY, Vec3::ZERO);
        self.big();
        let (shade, skin) = (self.shade, self.skin);
        self.s.ball_blend(Transform::from_translation(frame.middle).with_scale(frame.size), shade, skin);
        if body == Body::Slider {
            self.small();
            self.s.ball_blend(ball(Vec3::new(0.0, 0.11, -0.12), 0.31, 0.11, 0.42), shade, skin);
        }
        frame
    }

    fn pattern(&mut self, pattern: Pattern, frame: &Frame) {
        let Frame { middle, size, long, .. } = *frame;
        let accent = self.accent;
        match pattern {
            Pattern::Plain | Pattern::Socks => {}
            Pattern::Belly => {
                self.big();
                let offset = if long { Vec3::new(0.0, -0.045, 0.02) } else { Vec3::new(0.0, -0.03, 0.085) };
                let shrink = if long { Vec3::new(0.88, 0.86, 0.93) } else { Vec3::new(0.76, 0.776, 0.76) };
                self.s.ball(Transform::from_translation(middle + offset).with_scale(size * shrink), self.belly);
            }
            Pattern::Stripes => {
                let sides = if self.near { 11 } else { 6 };
                let stripes: &[f32] = if self.near { &[-0.5, 0.0, 0.5] } else { &[-0.35, 0.35] };
                for &along in stripes {
                    let wide = (1.0 - along * along).sqrt();
                    let stripe = if long {
                        Transform::from_translation(middle + Vec3::Z * along * size.z)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::new(size.x * wide, 0.06, size.y * wide))
                    } else {
                        ball(middle + Vec3::Y * along * size.y, size.x * wide, 0.05, size.z * wide)
                    };
                    // A band around the body, thickest in the middle.
                    self.s.lathe(stripe, &[(0.94, -1.0, accent), (1.06, 0.0, accent), (0.94, 1.0, accent)], sides);
                }
            }
            Pattern::Spots => {
                self.s.ball_detail = if self.near { (6, 3) } else { (3, 2) };
                for (x, y, z) in
                    [(0.75, 0.3, 0.6), (-0.8, -0.1, 0.55), (0.1, -0.3, 1.0), (0.85, 0.1, -0.5), (-0.7, 0.45, -0.55), (0.0, 0.3, -0.95)]
                {
                    let out = Vec3::new(x, y, z).normalize();
                    let turn = Quat::from_rotation_arc(Vec3::Z, (out / size).normalize());
                    self.s.ball(ball(middle + out * size * 0.985, 0.065, 0.065, 0.02).with_rotation(turn), accent);
                }
            }
        }
    }

    fn head(&mut self, head: Head, neck: Vec3) {
        let (near, skin, belly, accent) = (self.near, self.skin, self.belly, self.accent);
        self.part(part::HEAD, neck);
        let at = |x: f32, y: f32, z: f32| neck + Vec3::new(x, y, z);

        self.big();
        self.s.ball_blend(ball(at(0.0, 0.18, 0.05), 0.32, 0.27, 0.27), mix(self.shade, skin, 0.5), skin);
        self.small();
        for side in [-1.0f32, 1.0] {
            self.s.ball(ball(at(0.135 * side, 0.21, 0.255), 0.085, 0.1, 0.07), hex(WHITE));
            self.s.ball(ball(at(0.128 * side, 0.21, 0.298), 0.055, 0.07, 0.04), hex(EYE));
            if near {
                self.s.ball(ball(at(0.112 * side, 0.242, 0.334), 0.02, 0.02, 0.02), hex(WHITE));
                self.s.ball(ball(at(0.2 * side, 0.105, 0.25), 0.045, 0.028, 0.03), hex(CHEEK));
            }
        }
        match head {
            Head::LongEars => {
                self.muzzle(neck, 0.0);
                for side in [-1.0f32, 1.0] {
                    let lean = Quat::from_rotation_z(-0.55 * side);
                    self.s.ball_blend(ball(at(0.21 * side, 0.45, 0.03), 0.085, 0.2, 0.05).with_rotation(lean), skin, accent);
                    if near {
                        let inside = mix(belly, accent, 0.4);
                        self.s.ball(ball(at(0.21 * side, 0.44, 0.072), 0.05, 0.13, 0.03).with_rotation(lean), inside);
                    }
                }
            }
            Head::Snout => {
                self.muzzle(neck, 0.1);
                for side in [-1.0f32, 1.0] {
                    self.s.ball(ball(at(0.24 * side, 0.38, 0.0), 0.1, 0.1, 0.05), accent);
                }
            }
            Head::Horns => {
                self.muzzle(neck, 0.0);
                for side in [-1.0f32, 1.0] {
                    let lean = Quat::from_rotation_z(-0.45 * side);
                    self.s.cone(
                        ball(at(0.15 * side, 0.36, 0.05), 0.06, 0.26, 0.06).with_rotation(lean),
                        hex(HORN),
                        if near { 7 } else { 4 },
                    );
                    self.s.ball(ball(at(0.32 * side, 0.24, 0.0), 0.11, 0.05, 0.04), skin);
                }
            }
            Head::Beak => {
                let forward = Quat::from_rotation_x(FRAC_PI_2);
                self.s.cone(ball(at(0.0, 0.11, 0.26), 0.1, 0.24, 0.07).with_rotation(forward), accent, if near { 8 } else { 4 });
                for (lean, high) in [(0.1f32, 0.2f32), (-0.45, 0.17), (-0.95, 0.13)] {
                    let turn = Quat::from_rotation_x(lean);
                    self.s.ball(ball(at(0.0, 0.18, 0.05) + turn * Vec3::Y * 0.3, 0.04, high, 0.07).with_rotation(turn), accent);
                }
            }
        }
    }

    /// Cheeks, nose and mouth. `longer` pushes them forward.
    fn muzzle(&mut self, neck: Vec3, longer: f32) {
        self.s.ball_detail = if self.near { (8, 5) } else { (4, 3) };
        self.s.ball(ball(neck + Vec3::new(0.0, 0.09, 0.2 + longer * 0.5), 0.19 - longer * 0.4, 0.12, 0.15 + longer * 0.6), self.belly);
        self.small();
        if self.near {
            self.s.ball(ball(neck + Vec3::new(0.0, 0.145, 0.35 + longer), 0.035, 0.025, 0.025), hex(NOSE));
            self.s.ball(ball(neck + Vec3::new(0.0, 0.06, 0.335 + longer), 0.05, 0.018, 0.02), hex(MOUTH));
        }
    }

    fn arms(&mut self, shoulder: Vec3) {
        self.small();
        for (side, part) in [(-1.0f32, part::ARM_LEFT), (1.0, part::ARM_RIGHT)] {
            let pivot = shoulder * Vec3::new(side, 1.0, 1.0);
            self.part(part, pivot);
            self.s.ball(ball(pivot + Vec3::new(0.02 * side, -0.13, 0.0), 0.065, 0.16, 0.065), self.limb);
            self.s.ball(ball(pivot + Vec3::new(0.03 * side, -0.28, 0.0), 0.072, 0.072, 0.072), self.accent);
        }
    }

    /// One pair. Legs reach from the hip to the ground.
    fn legs(&mut self, legs: Legs, hip: Vec3, swaps: bool) {
        self.small();
        let shade = dim(self.limb, 0.62);
        let accent = self.accent;
        let sides = if self.near { 7 } else { 4 };
        for side in [-1.0f32, 1.0] {
            let pivot = hip * Vec3::new(side, 1.0, 1.0);
            // Front and back legs on one side step at different times.
            self.part(if (side > 0.0) != swaps { part::LEG_RIGHT } else { part::LEG_LEFT }, pivot);
            let foot = Vec3::new(pivot.x, 0.0, pivot.z);
            let thick = if legs == Legs::Stilts { 0.055 } else { 0.09 };
            self.s.ball(ball(foot + Vec3::Y * (hip.y - 0.1), thick, 0.14, thick), shade);
            match legs {
                Legs::Paws => self.s.ball(ball(foot + Vec3::new(0.0, 0.05, 0.06), 0.1, 0.055, 0.15), accent),
                Legs::Hooves => self.s.lathe(
                    Transform::from_translation(foot),
                    &[(0.105, 0.0, accent), (0.08, 0.11, accent), (0.0, 0.11, accent)],
                    sides,
                ),
                Legs::Webbed => {
                    self.s.ball_detail = if self.near { (6, 3) } else { (4, 3) };
                    self.s.ball(ball(foot + Vec3::new(0.0, 0.03, 0.05), 0.12, 0.03, 0.13), accent);
                    self.small();
                    // The toes are too small to see from far away.
                    let toes: &[f32] = if self.near { &[-0.6, 0.0, 0.6] } else { &[] };
                    for &turn in toes {
                        let forward = Quat::from_rotation_y(turn) * Quat::from_rotation_x(FRAC_PI_2);
                        let toe = foot + Vec3::new(0.06 * turn, 0.03, 0.08);
                        self.s.cone(ball(toe, 0.055, 0.19, 0.03).with_rotation(forward), accent, 4);
                    }
                }
                Legs::Stilts => self.s.ball(ball(foot + Vec3::new(0.0, 0.035, 0.03), 0.07, 0.035, 0.09), accent),
            }
        }
    }

    fn tail(&mut self, tail: Tail, base: Vec3) {
        let (skin, accent) = (self.skin, self.accent);
        self.part(part::TAIL, base);
        self.small();
        let at = |y: f32, z: f32| base + Vec3::new(0.0, y, z);
        match tail {
            Tail::Beads => {
                let beads = if self.near { 5 } else { 2 };
                for k in 0..beads {
                    let f = k as f32 / (beads - 1) as f32;
                    let last = k + 1 == beads;
                    let size = 0.1 - 0.045 * f + if last { 0.055 } else { 0.0 };
                    let place = at(0.42 * f * f, -0.02 - 0.3 * f + 0.1 * f * f);
                    self.s.ball(ball(place, size, size, size), if last { accent } else { skin });
                }
            }
            Tail::Plume => {
                self.s.ball_detail = if self.near { (8, 5) } else { (4, 3) };
                let turn = Quat::from_rotation_x(-0.6);
                self.s.ball_blend(ball(at(0.2, -0.14), 0.13, 0.27, 0.11).with_rotation(turn), skin, accent);
            }
            Tail::Stub => self.s.ball(ball(at(0.03, -0.06), 0.1, 0.1, 0.1), accent),
            Tail::Spikes => {
                self.s.ball(ball(at(0.02, -0.14), 0.07, 0.065, 0.2), skin);
                for (z, high) in [(-0.06f32, 0.1f32), (-0.16, 0.13), (-0.26, 0.1)] {
                    self.s.cone(ball(at(0.05, z), 0.03, high, 0.05), accent, 4);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every way to put parts together.
    fn all() -> Vec<Species> {
        let mut out = vec![];
        for &body in Body::ALL {
            for &head in Head::ALL {
                for &legs in Legs::ALL {
                    for &tail in Tail::ALL {
                        for &pattern in Pattern::ALL {
                            out.push(Species { body, head, legs, tail, pattern, ..Species::STARTER });
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_combination_fits_the_triangle_budget() {
        let kinds = all();
        assert_eq!(kinds.len(), 960);
        for species in kinds {
            let (near, far) = (species.shape(true).triangles(), species.shape(false).triangles());
            assert!(near <= 1500, "{near} near triangles in {species:?}");
            assert!(far <= 400, "{far} far triangles in {species:?}");
        }
    }

    #[test]
    fn every_combination_stands_on_the_ground_and_is_the_right_size() {
        for species in all() {
            for near in [true, false] {
                let (low, high) = species.shape(near).bounds();
                assert!((-0.02..0.03).contains(&low.y), "feet at {} in {species:?}", low.y);
                assert!((0.9..1.45).contains(&high.y), "{} tall in {species:?}", high.y);
                assert!((low.x + high.x).abs() < 0.03, "lopsided {species:?}");
                assert!(high.x < 0.5 && low.z > -0.95 && high.z < 0.8, "too wide or long {species:?}");
            }
        }
    }

    #[test]
    fn placeholders_use_every_part() {
        let has = |test: &dyn Fn(&Species) -> bool| Species::PLACEHOLDERS.iter().any(test);
        assert!(Body::ALL.iter().all(|&x| has(&|s| s.body == x)));
        assert!(Head::ALL.iter().all(|&x| has(&|s| s.head == x)));
        assert!(Legs::ALL.iter().all(|&x| has(&|s| s.legs == x)));
        assert!(Tail::ALL.iter().all(|&x| has(&|s| s.tail == x)));
        assert!(Pattern::ALL.iter().all(|&x| has(&|s| s.pattern == x)));
    }

    #[test]
    fn creature_colors_are_in_the_palette() {
        let guide = include_str!("../../../docs/ART.md");
        let palette: Vec<u32> = guide.split("`#").skip(1).filter_map(|rest| u32::from_str_radix(rest.get(..6)?, 16).ok()).collect();
        assert_eq!(palette.len(), 32, "the palette has 32 colors");
        let shared = [WHITE, EYE, CHEEK, NOSE, MOUTH, HORN];
        for color in Species::PLACEHOLDERS.iter().flat_map(|s| [s.skin, s.belly, s.accent]).chain(shared) {
            assert!(palette.contains(&color), "{color:06x} is not in docs/ART.md");
        }
    }
}
