//! The building blocks: filters, envelopes and instruments.

use crate::{Clip, RATE};
use sim::noise::{Rng, smoothstep};
use std::f32::consts::{PI, TAU};

/// The note that instruments are recorded at, middle C.
pub const C4: f32 = 261.63;

/// Records a sound. The closure gets the time in seconds.
pub fn record(seconds: f32, mut sample: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * RATE as f32) as usize).map(|k| sample(k as f32 / RATE as f32)).collect()
}

/// Makes the loudest moment exactly this loud, and the ends silent so that nothing clicks.
pub fn finish(mut sound: Vec<f32>, peak: f32) -> Clip {
    let ramp = (RATE as usize / 250).min(sound.len() / 2);
    let last = sound.len() - 1;
    for k in 0..ramp {
        let gain = k as f32 / ramp as f32;
        sound[last - k] *= gain;
        // Starts may be sharper than ends.
        sound[k] *= (gain * 4.0).min(1.0);
    }
    level(&mut sound, peak);
    sound.into()
}

fn level(sound: &mut [f32], peak: f32) {
    let loudest = sound.iter().fold(1e-9_f32, |a, s| a.max(s.abs()));
    sound.iter_mut().for_each(|s| *s *= peak / loudest);
}

/// Turns a recording into one that can repeat without a seam, by blending its end into its start.
pub fn repeat(mut sound: Vec<f32>, blend: f32, peak: f32) -> Clip {
    let blend = (blend * RATE as f32) as usize;
    let length = sound.len() - blend;
    for k in 0..blend {
        let (fade_in, fade_out) = (k as f32 / blend as f32 * PI / 2.0).sin_cos();
        sound[k] = sound[k] * fade_in + sound[length + k] * fade_out;
    }
    sound.truncate(length);
    level(&mut sound, peak);
    sound.into()
}

/// A filter that can change its tone while it runs.
#[derive(Default)]
pub struct Filter {
    a: f32,
    b: f32,
}

pub struct Bands {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

impl Filter {
    /// `narrow` is the resonance: 0.7 is flat, higher rings more.
    pub fn split(&mut self, input: f32, hertz: f32, narrow: f32) -> Bands {
        let g = (PI * hertz.min(RATE as f32 * 0.45) / RATE as f32).tan();
        let k = 1.0 / narrow;
        let v1 = (self.a + g * (input - self.b)) / (1.0 + g * (g + k));
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        Bands { low: v2, band: v1 * k, high: input - k * v1 - v2 }
    }
}

pub fn noise(rng: &mut Rng) -> f32 {
    rng.range(-1.0, 1.0)
}

fn tone(hertz: f32, t: f32) -> f32 {
    (TAU * hertz * t).sin()
}

/// Falls to about a third every `seconds`.
fn fading(t: f32, seconds: f32) -> f32 {
    (-t / seconds).exp()
}

/// A thumb piano: a plucked metal tongue on a wooden box.
pub fn kalimba() -> Clip {
    let mut rng = Rng::new(1);
    let mut wood = Filter::default();
    finish(
        record(2.2, |t| {
            let knock = wood.split(noise(&mut rng) * fading(t, 0.008), 900.0, 2.0).band;
            tone(C4, t) * fading(t, 0.55)
                + 0.22 * tone(C4 * 2.0, t) * fading(t, 0.3)
                + 0.10 * tone(C4 * 5.4, t) * fading(t, 0.07)
                + 0.5 * knock
        }),
        0.8,
    )
}

/// A wooden bar, shorter and darker than the kalimba.
pub fn marimba() -> Clip {
    finish(record(0.9, |t| tone(C4, t) * fading(t, 0.18) + 0.3 * tone(C4 * 4.0, t) * fading(t, 0.04)), 0.8)
}

pub fn bell() -> Clip {
    let parts = [(1.0, 1.0, 1.3), (2.0, 0.45, 0.9), (2.99, 0.28, 0.6), (4.17, 0.16, 0.35), (5.43, 0.10, 0.2)];
    finish(
        record(3.5, |t| {
            parts.iter().map(|(ratio, loud, fade)| loud * tone(C4 * 2.0 * ratio, t) * fading(t, *fade)).sum::<f32>()
                * smoothstep(0.0, 0.006, t)
        }),
        0.7,
    )
}

/// A wooden flute with breath in it.
pub fn flute(seconds: f32) -> Clip {
    let mut rng = Rng::new(2);
    let mut air = Filter::default();
    let mut phase = 0.0;
    finish(
        record(seconds, |t| {
            let shape = smoothstep(0.0, 0.09, t) * (1.0 - smoothstep(seconds - 0.25, seconds, t));
            let shake = 0.006 * smoothstep(0.25, 0.7, t) * tone(5.1, t);
            // Slides up into the note.
            let pitch = C4 * (1.0 + shake - 0.03 * fading(t, 0.03));
            phase += TAU * pitch / RATE as f32;
            let breath = air.split(noise(&mut rng), C4 * 3.0, 3.0).band;
            shape * (phase.sin() + 0.16 * (2.0 * phase).sin() + 0.09 * (3.0 * phase).sin() + 0.14 * breath)
        }),
        0.8,
    )
}

/// A slow, soft chord voice.
pub fn pad(seconds: f32) -> Clip {
    let waves: Vec<(f32, f32)> = [(1.0, 1.0), (2.0, 0.35), (3.0, 0.16), (4.0, 0.05)]
        .into_iter()
        .flat_map(|(ratio, loud)| [0.997, 1.0, 1.0035].map(|detune| (C4 * ratio * detune, loud)))
        .collect();
    finish(
        record(seconds, |t| {
            let shape = smoothstep(0.0, seconds * 0.35, t) * (1.0 - smoothstep(seconds * 0.5, seconds, t));
            shape * waves.iter().enumerate().map(|(k, (hertz, loud))| loud * (TAU * hertz * t + k as f32).sin()).sum::<f32>()
        }),
        0.8,
    )
}

/// A hand drum. Its pitch falls a little after the hit.
pub fn drum(hertz: f32, ring: f32) -> Clip {
    let mut rng = Rng::new(3);
    let mut skin = Filter::default();
    let mut phase = 0.0;
    finish(
        record(ring * 4.0, |t| {
            phase += TAU * hertz * (1.0 + 0.7 * fading(t, 0.025)) / RATE as f32;
            let slap = skin.split(noise(&mut rng) * fading(t, 0.012), 1400.0, 1.0).band;
            (phase.sin() + 0.35 * (1.59 * phase).sin() * fading(t, ring * 0.3)) * fading(t, ring) + 0.6 * slap
        }),
        0.9,
    )
}

/// Seeds in a dry pod.
pub fn shaker() -> Clip {
    let mut rng = Rng::new(4);
    let mut seeds = Filter::default();
    finish(record(0.12, |t| seeds.split(noise(&mut rng), 6500.0, 1.2).band * smoothstep(0.0, 0.02, t) * fading(t, 0.03)), 0.5)
}
