//! Measures what a player would hear.

use sim::{
    Species,
    noise::Rng,
    species::{Body, Head, Legs},
};
use sound::{Clip, Cue, Feeling, Library, Mixer, Order, RATE, Scene, Tune, Voice, mixer::MOST_SOUNDS, voice::Sound};
use std::sync::{
    Arc,
    mpsc::{Sender, channel},
};

const QUIET: Scene = Scene { volume: 1.0, places: [0.0; 4], music: 0.0, tune: Tune::Stars };

fn mixer(scene: Scene) -> (Sender<Order>, Mixer) {
    let (line, orders) = channel();
    line.send(Order::Scene(scene)).unwrap();
    (line, Mixer::new(orders))
}

fn listen(mixer: &mut Mixer, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE as f32) as usize * 2];
    mixer.render(&mut out, false);
    out
}

fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |a, s| a.max(s.abs()))
}

/// The average strength, which is close to how loud it seems.
fn power(sound: &[f32]) -> f32 {
    (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The pitch of a steady sound, found by comparing it with itself a little later.
fn pitch(clip: &[f32]) -> f32 {
    let middle = &clip[clip.len() * 2 / 5..clip.len() * 3 / 5];
    let alike = |shift: usize| middle.iter().zip(&middle[shift..]).map(|(a, b)| a * b).sum::<f32>() / (middle.len() - shift) as f32;
    let (from, to) = (RATE as usize / 800, RATE as usize / 120);
    let best = (from..to).map(alike).fold(0.0, f32::max);
    // The first good match, because twice the time matches just as well.
    let mut shift = (from..to).find(|s| alike(*s) > best * 0.9).unwrap();
    while alike(shift + 1) > alike(shift) {
        shift += 1;
    }
    RATE as f32 / shift as f32
}

fn every_species() -> impl Iterator<Item = Species> {
    Body::ALL.iter().flat_map(|body| {
        Head::ALL
            .iter()
            .flat_map(move |head| Legs::ALL.iter().map(move |legs| Species { body: *body, head: *head, legs: *legs, ..Species::STARTER }))
    })
}

#[test]
fn every_cue_is_heard_and_ends() {
    for cue in Cue::ALL {
        let (line, mut mixer) = mixer(QUIET);
        line.send(Order::Play { cue, volume: 1.0, side: 0.0 }).unwrap();
        let sound = listen(&mut mixer, 1.5);
        assert!(sound.iter().all(|s| s.is_finite()));
        assert!(loudest(&sound) > 0.02, "{cue:?} can not be heard");
        assert!(loudest(&sound) < 0.9, "{cue:?} is too loud");
        listen(&mut mixer, 6.0);
        assert_eq!(mixer.sounds(), 0, "{cue:?} never ends");
    }
}

#[test]
fn recordings_have_no_clicks_at_their_ends() {
    let library = Library::get();
    let clips: [&Clip; 8] = [
        &library.kalimba,
        &library.marimba,
        &library.bell,
        &library.flute,
        &library.pad,
        &library.low_drum,
        &library.high_drum,
        &library.shaker,
    ];
    for clip in clips {
        assert!(clip[0].abs() < 0.01 && clip[clip.len() - 1].abs() < 0.01);
    }
    // The end of a place runs into its start.
    for (k, clip) in library.places.iter().enumerate() {
        let usual = clip.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((clip[0] - clip[clip.len() - 1]).abs() <= usual, "place {k} has a seam");
    }
}

#[test]
fn all_voices_stay_in_a_pleasant_range() {
    let pitches: Vec<f32> = every_species().map(|s| Sound::of(&s).pitch).collect();
    let (low, high) = pitches.iter().fold((f32::MAX, 0.0_f32), |(low, high), p| (low.min(*p), high.max(*p)));
    assert!(low > 195.0 && high < 330.0, "{low} to {high}");
    let of = |body, head| Sound::of(&Species { body, head, ..Species::STARTER });
    assert!(of(Body::FourLegs, Head::Horns).pitch < of(Body::TwoLegs, Head::LongEars).pitch);
    assert!(of(Body::TwoLegs, Head::LongEars).pitch < of(Body::Slider, Head::Beak).pitch);
}

/// Every word of every species is on a note of the scale that the music uses.
#[test]
fn creatures_sing_in_tune_with_the_music() {
    let mut rng = Rng::new(1);
    let highest = Species { body: Body::Slider, head: Head::Beak, ..Species::STARTER };
    let lowest = Species { body: Body::FourLegs, head: Head::Horns, legs: Legs::Stilts, ..Species::STARTER };
    for species in [Species::STARTER, highest, lowest] {
        let voice = Voice::new(&species);
        for feeling in [Feeling::Chatting, Feeling::Happy, Feeling::Asking, Feeling::Sad, Feeling::Scared] {
            let words = voice.say(feeling, &mut rng);
            assert!(words.len() >= 3);
            for word in &words {
                let hertz = pitch(&word.clip) * word.speed;
                assert!((155.0..540.0).contains(&hertz), "{feeling:?} reaches {hertz} hertz");
                let note = ((hertz / 261.63).log2() * 12.0).rem_euclid(12.0);
                let off = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0].iter().map(|n| (note - n).abs()).fold(12.0, f32::min);
                assert!(off < 0.45, "{feeling:?}: {hertz} hertz is {off} semitones off");
            }
        }
        let rises = |feeling, rng: &mut Rng| {
            let words = voice.say(feeling, rng);
            words[words.len() - 1].speed / words[0].speed
        };
        for _ in 0..20 {
            assert!(rises(Feeling::Happy, &mut rng) > 1.1 && rises(Feeling::Asking, &mut rng) > 1.1);
            assert!(rises(Feeling::Sad, &mut rng) < 0.95);
        }
    }
}

#[test]
fn voices_stand_out_from_the_music() {
    let village = |music: f32, talks: bool| {
        let (line, mut mixer) = mixer(Scene { music, tune: Tune::Morning, ..QUIET });
        listen(&mut mixer, 12.0);
        if talks {
            line.send(Order::Play { cue: Cue::Says(Feeling::Chatting), volume: 0.8, side: 0.0 }).unwrap();
        }
        listen(&mut mixer, 1.0)
    };
    let voice = power(&village(0.0, true));
    let music = village(Scene::MUSIC, false);
    assert!(voice > power(&music) * 1.5, "voice {voice}, music {}", power(&music));
}

#[test]
fn the_music_steps_back_while_someone_speaks() {
    let hear = |music: f32, talks: bool| {
        let (line, mut mixer) = mixer(Scene { music, tune: Tune::Stars, ..QUIET });
        listen(&mut mixer, 12.0);
        if talks {
            // A whisper is always the same, so it can be taken out again.
            line.send(Order::Play { cue: Cue::Whisper, volume: 0.8, side: 0.0 }).unwrap();
        }
        listen(&mut mixer, 0.9).split_off(RATE as usize / 2)
    };
    let (both, voice, music) = (hear(1.0, true), hear(0.0, true), hear(1.0, false));
    let rest: Vec<f32> = both.iter().zip(&voice).map(|(b, v)| b - v).collect();
    assert!(power(&rest) < power(&music) * 0.75, "{} of {}", power(&rest), power(&music));
}

#[test]
fn another_species_has_another_voice() {
    let hello = |species: &Species| {
        let (line, mut mixer) = mixer(QUIET);
        line.send(Order::Voice(Arc::new(Voice::new(species)))).unwrap();
        line.send(Order::Play { cue: Cue::Says(Feeling::Happy), volume: 1.0, side: 0.0 }).unwrap();
        listen(&mut mixer, 1.0)
    };
    let starter = hello(&Species::STARTER);
    assert_eq!(starter, hello(&Species::STARTER));
    assert_ne!(starter, hello(&Species { head: Head::Beak, ..Species::STARTER }));
}

#[test]
fn a_sound_on_the_left_is_louder_in_the_left_ear() {
    let (line, mut mixer) = mixer(QUIET);
    line.send(Order::Play { cue: Cue::Says(Feeling::Chatting), volume: 1.0, side: -0.8 }).unwrap();
    let sound = listen(&mut mixer, 1.0);
    let ear = |k: usize| power(&sound.iter().skip(k).step_by(2).copied().collect::<Vec<_>>());
    assert!(ear(0) > ear(1) * 2.0);
}

#[test]
fn every_tune_plays_rests_and_plays_again() {
    for tune in Tune::ALL {
        let (_line, mut mixer) = mixer(Scene { music: 1.0, tune, ..QUIET });
        listen(&mut mixer, 5.0);
        let seconds: Vec<f32> = (0..220).map(|_| power(&listen(&mut mixer, 1.0))).collect();
        assert!(seconds[..40].iter().all(|p| *p > 0.002), "{tune:?} has a hole");
        let silent = seconds.iter().filter(|p| **p < 0.002).count();
        assert!((3..60).contains(&silent), "{tune:?} rests for {silent} seconds");
        assert!(seconds.iter().all(|p| *p < 0.3), "{tune:?} is too loud");
    }
}

#[test]
fn tunes_change_while_they_play() {
    let notes = |change: bool| {
        let (line, mut mixer) = mixer(Scene { music: 1.0, tune: Tune::Morning, ..QUIET });
        listen(&mut mixer, 5.0);
        if change {
            line.send(Order::Scene(Scene { music: 1.0, tune: Tune::Danger, ..QUIET })).unwrap();
        }
        // Long enough for the next bar to begin.
        listen(&mut mixer, 6.0)
    };
    assert_ne!(notes(true), notes(false));
}

#[test]
fn places_fade_in_and_sound_different_in_each_ear() {
    for place in 0..4 {
        let mut places = [0.0; 4];
        places[place] = 1.0;
        let (_line, mut mixer) = mixer(Scene { places, ..QUIET });
        let start = power(&listen(&mut mixer, 0.05));
        listen(&mut mixer, 2.0);
        let sound = listen(&mut mixer, 3.0);
        assert!(power(&sound) > 0.01 && power(&sound) > start * 2.0, "place {place}");
        assert!(sound.chunks(2).any(|s| (s[0] - s[1]).abs() > 0.01));
    }
}

#[test]
fn warnings_are_heard_in_any_crowd() {
    let (line, mut mixer) = mixer(QUIET);
    for _ in 0..30 {
        line.send(Order::Play { cue: Cue::Says(Feeling::Chatting), volume: 0.0, side: 0.0 }).unwrap();
    }
    listen(&mut mixer, 0.01);
    assert_eq!(mixer.sounds(), MOST_SOUNDS);
    line.send(Order::Play { cue: Cue::Lightning, volume: 1.0, side: 0.0 }).unwrap();
    listen(&mut mixer, 0.01);
    assert_eq!(mixer.sounds(), MOST_SOUNDS, "chatter gave way");
    assert!(loudest(&listen(&mut mixer, 0.3)) > 0.3);
    // Chatter does not push a warning out again.
    for _ in 0..30 {
        line.send(Order::Play { cue: Cue::Bird, volume: 0.0, side: 0.0 }).unwrap();
    }
    assert!(loudest(&listen(&mut mixer, 1.0)) > 0.1);
}

#[test]
fn many_loud_sounds_are_rounded_off() {
    let (line, mut mixer) = mixer(QUIET);
    for _ in 0..8 {
        line.send(Order::Play { cue: Cue::Lightning, volume: 1.0, side: 0.0 }).unwrap();
    }
    let sound = loudest(&listen(&mut mixer, 1.0));
    assert!(sound > 0.9 && sound <= 1.0);
}

#[test]
fn losing_the_right_to_be_heard_is_silence_at_once() {
    let scene = Scene { music: 1.0, places: [1.0; 4], ..QUIET };
    let (line, mut mixer) = mixer(scene);
    listen(&mut mixer, 3.0);
    let mut out = vec![0.0; RATE as usize / 5];
    mixer.render(&mut out, true);
    assert!(loudest(&out[..100]) > 0.01, "it fades instead of clicking");
    assert_eq!(loudest(&out[out.len() * 4 / 5..]), 0.0, "silent within a tenth of a second");
    // Nothing is saved up for later.
    line.send(Order::Scene(Scene::SILENT)).unwrap();
    line.send(Order::Play { cue: Cue::Lightning, volume: 1.0, side: 0.0 }).unwrap();
    assert_eq!(loudest(&listen(&mut mixer, 0.5)), 0.0);
    line.send(Order::Scene(scene)).unwrap();
    assert!(loudest(&listen(&mut mixer, 1.0)) > 0.01);
}
