//! Creature voices: made-up words, half spoken and half sung. They depend on what the creature is made of.
//!
//! Everyone sings in the scale that the music uses, so voices and music always fit together.

use crate::{
    Clip, RATE,
    library::semitones,
    synth::{C4, Filter, finish, noise, record},
};
use sim::{
    Species,
    noise::{Rng, smoothstep},
    species::{Body, Head, Legs},
};
use std::f32::consts::TAU;

const SYLLABLES: usize = 8;
/// The voice has at most this many overtones.
const OVERTONES: usize = 22;
/// The mouth moves this often, in samples.
const STEP: usize = 48;

/// What makes one species sound different from another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// How high it speaks, in hertz. Big creatures are deeper, but all of them stay within
    /// half an octave, because very deep and very high voices are not nice to listen to.
    pub pitch: f32,
    /// How long the throat is. Above 1 sounds bigger.
    pub throat: f32,
    /// How much air is in it, from 0 to 1.
    pub breath: f32,
    /// A growl, from 0 to 1.
    pub growl: f32,
    /// How far the pitch slides into a syllable.
    pub chirp: f32,
    /// How much of it comes out of the nose, from 0 to 1.
    pub nose: f32,
}

impl Sound {
    pub fn of(species: &Species) -> Self {
        let (pitch, throat) = match species.body {
            Body::Slider => (295.0, 0.95),
            Body::TwoLegs => (270.0, 1.0),
            Body::FourLegs => (230.0, 1.08),
        };
        let tall = match species.legs {
            _ if species.body == Body::Slider => 1.0,
            Legs::Stilts => 0.95,
            Legs::Hooves => 0.97,
            Legs::Paws => 1.0,
            Legs::Webbed => 1.03,
        };
        let base = Self { pitch: pitch * tall, throat: throat / tall.sqrt(), breath: 0.10, growl: 0.0, chirp: 0.05, nose: 0.0 };
        match species.head {
            Head::LongEars => Self { breath: 0.16, ..base },
            Head::Snout => Self { pitch: base.pitch * 0.95, nose: 0.6, ..base },
            Head::Horns => Self { pitch: base.pitch * 0.92, throat: base.throat * 1.08, growl: 0.2, ..base },
            Head::Beak => Self { pitch: base.pitch * 1.07, throat: base.throat * 0.97, chirp: 0.12, breath: 0.05, ..base },
        }
    }
}

/// The first two tones of a vowel, in hertz.
const AH: [f32; 2] = [850.0, 1400.0];
const EE: [f32; 2] = [330.0, 2500.0];
const OO: [f32; 2] = [370.0, 850.0];
const OH: [f32; 2] = [520.0, 980.0];
const EH: [f32; 2] = [600.0, 1950.0];

#[derive(Clone, Copy, PartialEq)]
enum Start {
    /// b, d
    Pop,
    /// m, n
    Hum,
    /// w, y
    Glide,
}

/// The first note of a tune is between these steps of the scale, which are G3 and D4.
const LOWEST_HOME: i32 = -2;
const HIGHEST_HOME: i32 = 1;

/// How a creature says something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feeling {
    Chatting,
    Happy,
    Asking,
    Sad,
    Scared,
}

/// Everything one species can say.
pub struct Voice {
    pub sound: Sound,
    syllables: Vec<Clip>,
    pub yawn: Clip,
    pub whisper: Clip,
}

/// One syllable of a sentence.
pub struct Spoken {
    pub clip: Clip,
    /// Seconds after the start of the sentence.
    pub after: f32,
    pub speed: f32,
}

impl Voice {
    pub fn new(species: &Species) -> Self {
        let sound = Sound::of(species);
        // Each species also has its own favorite syllables.
        let mut rng = Rng::new(7 + species.head as u64 * 31 + species.body as u64 * 7 + species.legs as u64);
        let vowels = [AH, EE, OO, OH, EH];
        let pick = |rng: &mut Rng, count: usize| (rng.unit() * count as f32) as usize % count;
        let syllables = (0..SYLLABLES)
            .map(|k| {
                let start = [Start::Pop, Start::Hum, Start::Glide][pick(&mut rng, 3)];
                let (from, to) = (vowels[k % vowels.len()], vowels[pick(&mut rng, vowels.len())]);
                let length = rng.range(0.24, 0.34);
                // Some notes are reached from below and some from above.
                let slide = if k % 3 == 2 { sound.chirp } else { -sound.chirp };
                let melody = |t: f32| {
                    let shake = 0.012 * smoothstep(0.35, 0.8, t) * (TAU * 5.5 * t * length).sin();
                    1.0 + slide * (1.0 - smoothstep(0.0, 0.3, t)) + shake
                };
                finish(speak(&sound, length, start, from, to, melody, k as u64), 0.7)
            })
            .collect();
        let yawn = speak(&sound, 1.5, Start::Glide, OH, AH, |t| 0.75 + 0.45 * smoothstep(0.0, 0.25, t) - 0.65 * t, 90);
        let airy = Sound { breath: 1.0, growl: 0.0, ..sound };
        let mut whisper = Vec::new();
        for (k, pair) in [[OO, EE], [AH, OO], [EE, AH], [OO, OO]].into_iter().enumerate() {
            whisper.extend(speak(&airy, 0.26, Start::Glide, pair[0], pair[1], |_| 1.0, 80 + k as u64));
        }
        Self { sound, syllables, yawn: finish(yawn, 0.7), whisper: finish(whisper, 0.5) }
    }

    /// Makes up a sentence. The melody carries the feeling.
    pub fn say(&self, feeling: Feeling, rng: &mut Rng) -> Vec<Spoken> {
        let pick = |rng: &mut Rng, count: usize| (rng.unit() * count as f32) as usize % count;
        // Steps in the scale, and how long a note is held.
        let (steps, pace): (&[i32], f32) = match feeling {
            Feeling::Chatting => ([&[0, 2, 1, 2][..], &[2, 1, 0], &[0, 1, 2, 1, 0], &[1, 2, 0, 1], &[2, 0, 2, 1]][pick(rng, 5)], 1.0),
            Feeling::Happy => ([&[0, 1, 2, 4][..], &[2, 1, 2, 4], &[0, 2, 1, 3, 4]][pick(rng, 3)], 0.85),
            Feeling::Asking => ([&[1, 0, 3][..], &[0, 0, 2], &[2, 1, 3]][pick(rng, 3)], 1.1),
            Feeling::Sad => ([&[2, 1, 0][..], &[1, 0, -1]][pick(rng, 2)], 1.5),
            Feeling::Scared => (&[3, 4, 3, 4], 0.6),
        };
        // Creatures of one village sing in slightly different ranges.
        let home = (nearest_step(self.sound.pitch) + pick(rng, 3) as i32 - 1).clamp(LOWEST_HOME, HIGHEST_HOME);
        let mut after = 0.0;
        let last = steps.len() - 1;
        steps
            .iter()
            .enumerate()
            .map(|(k, step)| {
                let clip = self.syllables[pick(rng, SYLLABLES)].clone();
                let speed = hertz_of_step(home + step) / self.sound.pitch * rng.range(0.993, 1.007);
                let spoken = Spoken { after, speed, clip };
                // Long and short notes take turns, as in a nursery rhyme.
                let swing = if k % 2 == 0 { 1.12 } else { 0.84 };
                // A tiny breath before the last word.
                let breath = if k + 1 == last { 0.05 } else { 0.0 };
                after += (0.28 * swing + breath) * pace;
                spoken
            })
            .collect()
    }
}

/// The five notes that the music is made of, as steps above middle C. Steps below zero go down.
fn hertz_of_step(step: i32) -> f32 {
    const SCALE: [i32; 5] = [0, 2, 4, 7, 9];
    C4 * semitones(12 * step.div_euclid(5) + SCALE[step.rem_euclid(5) as usize])
}

fn nearest_step(hertz: f32) -> i32 {
    (-10..10).min_by(|a, b| (hertz_of_step(*a) / hertz).ln().abs().total_cmp(&(hertz_of_step(*b) / hertz).ln().abs())).unwrap_or(0)
}

/// How loud a tone is after passing the mouth.
fn mouth(hertz: f32, tones: [f32; 2], sound: &Sound) -> f32 {
    let peak = |center: f32, width: f32| 1.0 / (1.0 + ((hertz - center / sound.throat) / width).powi(2));
    let open = peak(tones[0], 130.0) + 0.55 * peak(tones[1], 190.0) + 0.16 * peak(3300.0, 400.0) + 0.02;
    let nose = 0.9 * peak(300.0, 110.0) + 0.45 * peak(1150.0, 120.0);
    open * (1.0 - 0.55 * sound.nose) + nose * sound.nose
}

/// One syllable. `melody` gives the pitch, and its time runs from 0 to 1.
fn speak(sound: &Sound, seconds: f32, start: Start, from: [f32; 2], to: [f32; 2], melody: impl Fn(f32) -> f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(500 + seed);
    let mut phase = 0.0_f32;
    let mut loud = [0.0_f32; OVERTONES];
    let mut aim = [0.0_f32; OVERTONES];
    let mut air = [Filter::default(), Filter::default()];
    let mut tones = from;
    let mut k = 0;
    record(seconds, |time| {
        let t = time / seconds;
        let pitch = sound.pitch * melody(t);
        if k % STEP == 0 {
            let open = match start {
                Start::Pop => smoothstep(0.0, 0.04, time),
                Start::Hum => 0.25 + 0.75 * smoothstep(0.045, 0.08, time),
                Start::Glide => 0.45 + 0.55 * smoothstep(0.0, 0.09, time),
            };
            let blend = smoothstep(0.25, 0.9, t);
            tones = [0, 1].map(|f| (from[f] + (to[f] - from[f]) * blend) * (0.45 + 0.55 * open));
            for (n, aim) in aim.iter_mut().enumerate() {
                let hertz = pitch * (n + 1) as f32;
                let fits = 1.0 - smoothstep(9000.0, 12_000.0, hertz);
                *aim = mouth(hertz, tones, sound) * fits * open / (n + 1) as f32;
            }
        }
        k += 1;
        phase = (phase + TAU * pitch / RATE as f32) % (TAU * 2.0);
        let mut voiced = 0.0;
        for (n, (loud, aim)) in loud.iter_mut().zip(&aim).enumerate() {
            *loud += (aim - *loud) * 0.02;
            voiced += *loud * (phase * (n + 1) as f32).sin();
        }
        // Every second pulse of a growl is weaker.
        voiced *= 1.0 - sound.growl * 0.5 * (1.0 + (phase * 0.5).cos());
        let hiss = noise(&mut rng);
        let breath: f32 = air.iter_mut().zip(tones).map(|(f, hertz)| f.split(hiss, hertz / sound.throat, 6.0).band).sum();
        let shape = smoothstep(0.0, 0.012, time) * (1.0 - smoothstep(0.6, 1.0, t));
        shape * (voiced * (1.0 - sound.breath) + breath * 0.5 * sound.breath)
    })
}
