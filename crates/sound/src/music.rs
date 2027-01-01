//! Music that is made up while it plays, so it never repeats exactly.
//!
//! Each tune has its own scale, chords, speed and instruments. A short phrase comes back with small
//! changes, which is what makes it sound like a tune and not like random notes.

use crate::{
    Library, RATE,
    library::{Note, semitones},
};
use sim::noise::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tune {
    /// Slow and wide, for the planet seen from space.
    Stars,
    /// Thumb piano over soft chords.
    Morning,
    /// Flute and hand drums around the fire.
    Campfire,
    /// Something is wrong.
    Danger,
}

impl Tune {
    pub const ALL: [Self; 4] = [Self::Stars, Self::Morning, Self::Campfire, Self::Danger];
}

/// Eighth notes in a bar.
const BAR: usize = 8;
const PHRASE: usize = BAR * 2;
/// Music plays for this many bars, then rests, so it does not get tiring.
const PLAY: usize = 32;
const REST: usize = 8;

struct Style {
    /// Seconds for an eighth note.
    step: f32,
    /// Notes to choose from, in semitones above middle C.
    scale: &'static [i32],
    /// The three notes of the chord in each bar.
    chords: [[i32; 3]; 4],
    /// How often the melody plays on strong and on weak steps.
    busy: [f32; 2],
}

fn style(tune: Tune) -> Style {
    match tune {
        Tune::Stars => Style {
            step: 0.52,
            scale: &[0, 2, 4, 7, 9, 12, 14],
            chords: [[-7, 0, 4], [-5, 2, 7], [-3, 0, 4], [-7, -3, 2]],
            busy: [0.35, 0.10],
        },
        Tune::Morning => Style {
            step: 0.36,
            scale: &[0, 2, 4, 7, 9, 12, 14, 16],
            chords: [[-12, -5, 4], [-3, 0, 4], [-7, 0, 5], [-5, 2, 7]],
            busy: [0.75, 0.32],
        },
        Tune::Campfire => Style {
            step: 0.27,
            scale: &[-3, 0, 2, 4, 7, 9, 12],
            chords: [[-15, -8, 0], [-15, -8, 0], [-10, -3, 2], [-8, -1, 4]],
            busy: [0.7, 0.28],
        },
        Tune::Danger => Style {
            step: 0.42,
            scale: &[-3, 0, 2, 3, 7],
            chords: [[-15, -8, -3], [-16, -9, -4], [-15, -8, -3], [-17, -10, -5]],
            busy: [0.3, 0.05],
        },
    }
}

pub struct Composer {
    rng: Rng,
    tune: Tune,
    next: Tune,
    /// Samples until the next step.
    wait: u32,
    step: usize,
    bar: usize,
    /// The melody that comes back. Places in the scale.
    phrase: [Option<usize>; PHRASE],
    place: usize,
}

impl Composer {
    pub fn new(tune: Tune) -> Self {
        let mut composer = Self { rng: Rng::new(77), tune, next: tune, wait: 0, step: 0, bar: 0, phrase: [None; PHRASE], place: 2 };
        composer.write_phrase();
        composer
    }

    /// Changes at the next bar. A change also ends a rest.
    pub fn play(&mut self, tune: Tune) {
        self.next = tune;
    }

    /// Lets one sample pass. Gives the notes that start now.
    pub fn tick(&mut self, library: &Library, mut play: impl FnMut(Note)) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        if self.step == 0 && self.next != self.tune {
            self.tune = self.next;
            self.bar = 0;
            self.place = 2;
            self.write_phrase();
        }
        let style = style(self.tune);
        if self.bar % (PLAY + REST) < PLAY {
            self.write(&style, library, &mut play);
        }
        self.wait = (style.step * RATE as f32) as u32 - 1;
        self.step += 1;
        if self.step == BAR {
            self.step = 0;
            self.bar += 1;
            if self.bar.is_multiple_of(8) {
                self.write_phrase();
            }
        }
    }

    /// A walk through the scale, mostly in small steps.
    fn write_phrase(&mut self) {
        let style = style(self.tune);
        for k in 0..PHRASE {
            let chance = style.busy[k % 2] + if k == 0 { 0.3 } else { 0.0 };
            // Phrases breathe at the end.
            let sounds = k < PHRASE - 3 && self.rng.unit() < chance;
            self.phrase[k] = sounds.then(|| {
                let jump = [-2, -1, -1, 0, 1, 1, 2, 3][(self.rng.unit() * 8.0) as usize % 8];
                self.place = self.place.saturating_add_signed(jump).min(style.scale.len() - 1);
                self.place
            });
        }
    }

    fn write(&mut self, style: &Style, library: &Library, play: &mut impl FnMut(Note)) {
        let (bar, step, eighth) = (self.bar % PLAY, self.step, style.step);
        let chord = style.chords[bar % 4];
        let loose = self.rng.range(0.0, 0.012);
        let mut note = |clip: &crate::Clip, pitch: i32, volume: f32, echo: f32| {
            play(Note { clip: clip.clone(), after: loose, speed: semitones(pitch), volume, echo, spoken: false });
        };
        // The melody waits for the first two bars, and sits out now and then.
        let sings = bar >= 2 && bar % 16 < 14;
        let mut melody = self.phrase[(bar % 2) * BAR + step].filter(|_| sings);
        if let Some(place) = &mut melody
            && self.rng.unit() < 0.15
        {
            *place = (*place + 1).min(style.scale.len() - 1);
        }
        let melody = melody.map(|place| style.scale[place]);
        let soft = self.rng.range(0.75, 1.0);
        match self.tune {
            Tune::Stars => {
                if step == 0 {
                    chord.iter().for_each(|n| note(&library.pad, *n, 0.15, 0.7));
                }
                if let Some(pitch) = melody {
                    note(&library.bell, pitch - 12, 0.13 * soft, 0.9);
                }
            }
            Tune::Morning => {
                if step == 0 {
                    chord.iter().for_each(|n| note(&library.pad, *n, 0.07, 0.5));
                    note(&library.kalimba, chord[0], 0.28, 0.3);
                }
                // A rocking second hand.
                if step % 2 == 1 && bar >= 4 {
                    note(&library.marimba, chord[1 + step / 2 % 2], 0.12 * soft, 0.3);
                }
                if let Some(pitch) = melody {
                    note(&library.kalimba, pitch + 12, 0.27 * soft, 0.45);
                }
            }
            Tune::Campfire => {
                match step {
                    0 => note(&library.low_drum, 0, 0.42, 0.15),
                    3 | 6 => note(&library.high_drum, 0, 0.20 * soft, 0.2),
                    4 => note(&library.low_drum, 3, 0.26, 0.15),
                    _ => {}
                }
                note(&library.shaker, 0, if step % 2 == 0 { 0.10 } else { 0.18 } * soft, 0.1);
                if matches!(step, 0 | 3 | 6) {
                    note(&library.marimba, chord[step / 3] + 12, 0.18, 0.25);
                }
                if let Some(pitch) = melody {
                    // A long breath on the first note of a bar.
                    let clip = if step == 0 { &library.long_flute } else { &library.flute };
                    note(clip, pitch, 0.19 * soft, 0.5);
                }
            }
            Tune::Danger => {
                // A heartbeat.
                if matches!(step, 0 | 1 | 4) {
                    note(&library.low_drum, -2, if step == 1 { 0.26 } else { 0.42 }, 0.35);
                }
                if step == 0 {
                    chord.iter().for_each(|n| note(&library.pad, *n, 0.14, 0.5));
                }
                if let Some(pitch) = melody {
                    note(&library.long_flute, pitch, 0.15 * soft, 0.7);
                }
            }
        }
        // A last chord before the rest.
        if bar == PLAY - 1 && step == BAR - 1 {
            play(Note {
                clip: library.bell.clone(),
                after: eighth,
                speed: semitones(style.chords[0][2] - 12),
                volume: 0.16,
                echo: 0.8,
                spoken: false,
            });
        }
    }
}
