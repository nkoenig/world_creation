//! The list of things that make a sound, and how each one sounds.

use crate::{
    Clip, RATE,
    synth::{Filter, bell, drum, finish, flute, kalimba, marimba, noise, pad, record, repeat, shaker},
    voice::{Feeling, Spoken, Voice},
};
use sim::noise::{Rng, smoothstep};
use std::{f32::consts::TAU, sync::LazyLock};

/// Creatures sound close by, so their voices hardly echo.
const VOICE_ECHO: f32 = 0.015;

/// Something short that can be heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    /// A button.
    Tap,
    Rain,
    DrySpell,
    Lightning,
    Blessing,
    Whisper,
    /// Water where it should not be.
    Flood,
    Fire,
    Withered,
    Jealous,
    /// A village asks for something.
    Wish,
    Granted,
    /// They managed without help.
    Alone,
    Unsolved,
    /// Belief has grown by a good step.
    Belief,
    /// A yawn.
    Spoiled,
    Invention,
    /// A new village.
    Founded,
    /// A village has come to an end.
    Gone,
    Bird,
    Says(Feeling),
}

impl Cue {
    pub const ALL: [Self; 25] = [
        Self::Tap,
        Self::Rain,
        Self::DrySpell,
        Self::Lightning,
        Self::Blessing,
        Self::Whisper,
        Self::Flood,
        Self::Fire,
        Self::Withered,
        Self::Jealous,
        Self::Wish,
        Self::Granted,
        Self::Alone,
        Self::Unsolved,
        Self::Belief,
        Self::Spoiled,
        Self::Invention,
        Self::Founded,
        Self::Gone,
        Self::Bird,
        Self::Says(Feeling::Chatting),
        Self::Says(Feeling::Happy),
        Self::Says(Feeling::Asking),
        Self::Says(Feeling::Sad),
        Self::Says(Feeling::Scared),
    ];

    /// The signature sound of a power in `data/powers.json`.
    pub fn of_power(power: &str) -> Option<Self> {
        Some(match power {
            "rain" => Self::Rain,
            "dry_spell" => Self::DrySpell,
            "lightning" => Self::Lightning,
            "bless_home" => Self::Blessing,
            "whisper" => Self::Whisper,
            _ => return None,
        })
    }

    /// The sound of a power going wrong.
    pub fn of_flip_side(power: &str) -> Option<Self> {
        Some(match power {
            "rain" => Self::Flood,
            "dry_spell" => Self::Withered,
            "lightning" => Self::Fire,
            "bless_home" => Self::Jealous,
            _ => return None,
        })
    }

    pub fn rank(self) -> Rank {
        match self {
            Self::Bird | Self::Says(Feeling::Chatting) => Rank::Background,
            Self::Wish | Self::Flood | Self::Fire | Self::Unsolved | Self::Gone | Self::Lightning => Rank::Warning,
            _ => Rank::Normal,
        }
    }
}

/// Which sounds give way when there are too many.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rank {
    Background,
    Normal,
    /// Always heard.
    Warning,
}

/// One recording to play, as part of something bigger.
pub struct Note {
    pub clip: Clip,
    /// Seconds to wait.
    pub after: f32,
    /// 2 is an octave higher.
    pub speed: f32,
    pub volume: f32,
    /// How much of it echoes, from 0 to 1.
    pub echo: f32,
    /// The music steps back for these.
    pub spoken: bool,
}

/// Recordings that never change.
pub struct Library {
    pub kalimba: Clip,
    pub marimba: Clip,
    pub bell: Clip,
    pub flute: Clip,
    pub long_flute: Clip,
    pub pad: Clip,
    pub low_drum: Clip,
    pub high_drum: Clip,
    pub shaker: Clip,
    thunder: Clip,
    splash: Clip,
    rain: Clip,
    heat: Clip,
    flames: Clip,
    rustle: Clip,
    birds: [Clip; 3],
    /// One for each `Place`, in the same order.
    pub places: [Clip; 4],
}

static LIBRARY: LazyLock<Library> = LazyLock::new(Library::new);

/// How much faster to play a recording to raise it by some semitones.
pub fn semitones(count: i32) -> f32 {
    2.0_f32.powf(count as f32 / 12.0)
}

impl Library {
    /// Takes a moment the first time.
    pub fn get() -> &'static Self {
        &LIBRARY
    }

    fn new() -> Self {
        Self {
            kalimba: kalimba(),
            marimba: marimba(),
            bell: bell(),
            flute: flute(0.7),
            long_flute: flute(1.9),
            pad: pad(7.5),
            low_drum: drum(82.0, 0.22),
            high_drum: drum(190.0, 0.09),
            shaker: shaker(),
            thunder: thunder(),
            splash: splash(),
            rain: finish(rain(4.5, |t| smoothstep(0.0, 0.8, t) * (1.0 - smoothstep(2.5, 4.5, t))), 0.55),
            heat: heat(),
            flames: flames(),
            rustle: rustle(),
            birds: [bird(0), bird(1), bird(2)],
            places: [space(), wind(), water(), repeat(rain(9.0, |_| 1.0), 1.5, 0.35)],
        }
    }

    /// Everything to play for a cue.
    pub fn score(&self, cue: Cue, voice: &Voice, rng: &mut Rng) -> Vec<Note> {
        let note = |clip: &Clip, after: f32, speed: f32, volume: f32, echo: f32| Note {
            clip: clip.clone(),
            after,
            speed,
            volume,
            echo,
            spoken: false,
        };
        // Notes of a tune, in semitones above middle C.
        let tune = |clip: &Clip, notes: &[(f32, i32)], volume: f32| -> Vec<Note> {
            notes.iter().map(|(after, n)| note(clip, *after, semitones(*n), volume, 0.35)).collect()
        };
        let say = |feeling: Feeling, after: f32, volume: f32, rng: &mut Rng| -> Vec<Note> {
            let spoken = |s: Spoken| Note {
                clip: s.clip,
                after: after + s.after,
                speed: s.speed,
                volume: volume * 1.5,
                echo: VOICE_ECHO,
                spoken: true,
            };
            voice.say(feeling, rng).into_iter().map(spoken).collect()
        };
        match cue {
            Cue::Tap => vec![note(&self.marimba, 0.0, semitones(12), 0.22, 0.05)],
            Cue::Rain => {
                let mut notes = tune(&self.kalimba, &[(0.0, 19), (0.16, 16), (0.3, 12), (0.5, 9), (0.66, 7)], 0.3);
                notes.push(note(&self.rain, 0.1, 1.0, 0.8, 0.1));
                notes
            }
            Cue::DrySpell => {
                let mut notes = tune(&self.long_flute, &[(0.0, 1), (0.9, 0)], 0.25);
                notes.push(note(&self.heat, 0.0, 1.0, 0.6, 0.2));
                notes
            }
            Cue::Lightning => {
                let mut notes = vec![note(&self.thunder, 0.0, 1.0, 1.0, 0.3)];
                notes.extend(say(Feeling::Scared, 0.9, 0.4, rng));
                notes
            }
            Cue::Blessing => tune(&self.bell, &[(0.0, 0), (0.09, 4), (0.18, 7), (0.27, 12), (0.4, 16), (0.55, 19)], 0.28),
            Cue::Whisper => vec![Note { spoken: true, ..note(&voice.whisper, 0.0, 1.0, 0.8, 0.15) }],
            Cue::Flood => vec![note(&self.splash, 0.0, 1.0, 0.9, 0.2)],
            Cue::Fire => vec![note(&self.flames, 0.0, 1.0, 0.9, 0.1)],
            Cue::Withered => {
                let mut notes = tune(&self.marimba, &[(0.1, 3), (0.35, 0), (0.6, -2), (0.95, -5)], 0.4);
                notes.push(note(&self.rustle, 0.0, 1.0, 0.7, 0.1));
                notes
            }
            Cue::Jealous => say(Feeling::Sad, 0.0, 0.5, rng),
            Cue::Wish => {
                let mut notes = tune(&self.bell, &[(0.0, 7), (0.22, 12)], 0.36);
                notes.extend(say(Feeling::Asking, 0.45, 0.45, rng));
                notes
            }
            Cue::Granted => {
                let mut notes = tune(&self.kalimba, &[(0.0, 7), (0.12, 12), (0.24, 16), (0.36, 19), (0.6, 24)], 0.45);
                notes.extend(say(Feeling::Happy, 0.5, 0.5, rng));
                notes
            }
            Cue::Alone => {
                let mut notes = tune(&self.flute, &[(0.0, 7), (0.2, 12)], 0.35);
                notes.push(note(&self.low_drum, 0.0, 1.0, 0.6, 0.2));
                notes.extend(say(Feeling::Happy, 0.5, 0.45, rng));
                notes
            }
            Cue::Unsolved => {
                let mut notes = tune(&self.flute, &[(0.0, 3), (0.35, 0)], 0.35);
                notes.extend(say(Feeling::Sad, 0.9, 0.45, rng));
                notes
            }
            Cue::Belief => tune(&self.bell, &[(0.0, 12), (0.1, 19)], 0.14),
            Cue::Spoiled => vec![note(&voice.yawn, 0.0, 1.0, 0.8, VOICE_ECHO)],
            Cue::Invention => {
                let mut notes = tune(&self.kalimba, &[(0.0, 0), (0.0, 7), (0.18, 4), (0.36, 7), (0.54, 12), (0.54, 16), (0.9, 19)], 0.4);
                notes.extend([0.0, 0.18, 0.36, 0.54].map(|after| note(&self.high_drum, after, 1.0, 0.45, 0.2)));
                notes
            }
            Cue::Founded => {
                let mut notes = tune(&self.long_flute, &[(0.0, 0), (0.45, 7), (0.45, 12)], 0.28);
                notes.extend([0.0, 0.3, 0.45].map(|after| note(&self.low_drum, after, 1.0, 0.7, 0.2)));
                notes
            }
            Cue::Gone => tune(&self.long_flute, &[(0.0, 7), (0.8, 3), (1.6, 0)], 0.3),
            Cue::Bird => {
                let clip = &self.birds[(rng.unit() * 3.0) as usize % 3];
                vec![note(clip, 0.0, rng.range(0.85, 1.15), rng.range(0.05, 0.12), 0.45)]
            }
            Cue::Says(feeling) => say(feeling, 0.0, 0.5, rng),
        }
    }
}

fn thunder() -> Clip {
    let mut rng = Rng::new(11);
    let (mut crack, mut roll) = (Filter::default(), [Filter::default(), Filter::default()]);
    let bumps: Vec<(f32, f32)> = (0..9).map(|k| (0.1 + k as f32 * 0.24 + rng.range(0.0, 0.15), rng.range(0.3, 1.0))).collect();
    finish(
        record(3.6, |t| {
            let hiss = noise(&mut rng);
            let snap = crack.split(hiss, 2600.0 - 1900.0 * smoothstep(0.0, 0.25, t), 0.8).low * (-t / 0.07).exp();
            // Loud enough in the middle tones for a small phone speaker.
            let hertz = 330.0 - 180.0 * smoothstep(0.0, 2.5, t);
            let low = roll[0].split(hiss, hertz, 0.9).low;
            let low = roll[1].split(low, hertz * 1.5, 0.8).low;
            let swell: f32 = bumps.iter().filter(|b| t > b.0).map(|b| b.1 * (-(t - b.0) / 0.35).exp()).sum();
            snap * 1.3 + (low * 5.0 * swell * (1.0 - smoothstep(2.4, 3.6, t))).tanh()
        }),
        0.95,
    )
}

fn splash() -> Clip {
    let mut rng = Rng::new(12);
    let mut body = Filter::default();
    finish(
        record(2.6, |t| {
            let hertz = 500.0 + 1700.0 * smoothstep(0.0, 0.5, t) - 1500.0 * smoothstep(0.6, 2.6, t);
            let wave = smoothstep(0.0, 0.45, t) * (1.0 - smoothstep(0.7, 2.6, t));
            body.split(noise(&mut rng), hertz, 0.8).low * wave
        }),
        0.7,
    )
}

/// Steady rain with single drops in front.
fn rain(seconds: f32, strength: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut rng = Rng::new(13);
    let (mut far, mut near) = (Filter::default(), Filter::default());
    let (mut drop, mut pitch, mut phase) = (0.0_f32, 1000.0, 0.0);
    record(seconds, |t| {
        if rng.unit() < 60.0 / RATE as f32 {
            drop = rng.range(0.1, 0.5);
            pitch = rng.range(1200.0, 3200.0);
        }
        drop *= 0.9975;
        phase = (phase + TAU * pitch / RATE as f32) % TAU;
        let hiss = far.split(noise(&mut rng), 1800.0, 0.6).high;
        (near.split(hiss, 6500.0, 0.6).low * 0.5 + drop * phase.sin() * 0.4) * strength(t)
    })
}

/// Shimmering air, with insects.
fn heat() -> Clip {
    let mut rng = Rng::new(14);
    let mut air = Filter::default();
    finish(
        record(3.0, |t| {
            let buzz = (TAU * 3900.0 * t).sin() * (0.5 + 0.5 * (TAU * 43.0 * t).sin()).powi(3);
            let shape = smoothstep(0.0, 1.0, t) * (1.0 - smoothstep(1.8, 3.0, t));
            (buzz * 0.35 + air.split(noise(&mut rng), 3000.0 + 800.0 * (TAU * 0.7 * t).sin(), 4.0).band * 0.5) * shape
        }),
        0.35,
    )
}

fn flames() -> Clip {
    let mut rng = Rng::new(15);
    let (mut roar, mut snap) = (Filter::default(), Filter::default());
    let mut crack = 0.0_f32;
    finish(
        record(5.0, |t| {
            if rng.unit() < 14.0 / RATE as f32 {
                crack = rng.range(0.4, 1.5);
            }
            crack *= 0.994;
            let hiss = noise(&mut rng);
            let low = roar.split(hiss, 420.0 + 120.0 * (TAU * 1.7 * t).sin(), 0.8).low;
            (low * 0.9 + snap.split(hiss * crack, 2300.0, 1.2).band) * smoothstep(0.0, 0.3, t) * (1.0 - smoothstep(3.0, 5.0, t))
        }),
        0.7,
    )
}

/// Dry leaves.
fn rustle() -> Clip {
    let mut rng = Rng::new(16);
    let mut leaves = Filter::default();
    let mut stir = 0.0_f32;
    finish(
        record(1.6, |t| {
            if rng.unit() < 40.0 / RATE as f32 {
                stir = rng.range(0.3, 1.0);
            }
            stir *= 0.9985;
            leaves.split(noise(&mut rng) * stir, 4200.0, 0.9).band * (1.0 - smoothstep(0.8, 1.6, t))
        }),
        0.5,
    )
}

/// A few whistles that slide up or down.
fn bird(kind: u32) -> Clip {
    let (count, length, from, to) = [(3, 0.13, 2500.0, 3300.0), (5, 0.07, 3900.0, 3100.0), (2, 0.28, 2100.0, 2600.0)][kind as usize];
    let mut phase = 0.0;
    finish(
        record(count as f32 * length * 1.5, |t| {
            let x = t % (length * 1.5) / length;
            let hertz = from + (to - from) * smoothstep(0.0, 1.0, x) + 90.0 * (TAU * 28.0 * t).sin();
            phase = (phase + TAU * hertz / RATE as f32) % TAU;
            phase.sin() * smoothstep(0.0, 0.25, x) * (1.0 - smoothstep(0.6, 1.0, x))
        }),
        0.6,
    )
}

/// The quiet hum of a planet seen from far away.
fn space() -> Clip {
    let mut rng = Rng::new(17);
    let mut air = Filter::default();
    let sound = record(14.0, |t| {
        let hum = [(130.8, 0.5), (196.2, 0.4), (261.9, 0.22), (393.0, 0.1)];
        let hum: f32 = hum
            .iter()
            .enumerate()
            .map(|(k, (hertz, loud))| loud * (TAU * hertz * t).sin() * (0.65 + 0.35 * (TAU * t * (k + 1) as f32 / 12.0).sin()))
            .sum();
        hum * 0.5 + air.split(noise(&mut rng), 800.0 + 350.0 * (TAU * t / 6.0).sin(), 2.5).band * 0.35
    });
    repeat(sound, 2.0, 0.3)
}

fn wind() -> Clip {
    let mut rng = Rng::new(18);
    let mut air = [Filter::default(), Filter::default()];
    let sound = record(14.0, |t| {
        let gust = 0.5 + 0.3 * (TAU * t / 12.0).sin() + 0.2 * (TAU * t / 4.0 + 1.0).sin();
        let hiss = noise(&mut rng);
        let low = air[0].split(hiss, 260.0 + 380.0 * gust, 1.1).band;
        let whistle = air[1].split(hiss, 700.0 + 500.0 * gust, 5.0).band;
        (low + 0.22 * whistle * gust) * (0.35 + 0.65 * gust)
    });
    repeat(sound, 2.0, 0.4)
}

/// Waves that roll in and out, over running water.
fn water() -> Clip {
    let mut rng = Rng::new(19);
    let (mut wave, mut stream) = (Filter::default(), Filter::default());
    let sound = record(14.0, |t| {
        let roll = |period: f32, offset: f32| {
            let x = (t / period + offset).fract();
            smoothstep(0.0, 0.35, x) * (1.0 - smoothstep(0.35, 1.0, x))
        };
        let swell = 0.25 + 0.6 * roll(6.0, 0.0) + 0.35 * roll(4.0, 0.5);
        let hiss = noise(&mut rng);
        let babble = stream.split(hiss, 950.0 + 420.0 * (TAU * 2.0 * t).sin() * (TAU * 3.5 * t).sin(), 3.0).band;
        wave.split(hiss, 450.0 + 1300.0 * swell, 0.7).low * swell + 0.12 * babble
    });
    repeat(sound, 2.0, 0.4)
}
