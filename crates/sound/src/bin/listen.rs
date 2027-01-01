//! Writes the sounds of the game to WAV files, to listen to them without playing.
//!
//! `cargo run --release --bin listen` writes them all into `preview/sounds`.

use sim::{
    Species,
    species::{Body, Head, Legs},
};
use sound::{Cue, Feeling, Mixer, Order, RATE, Scene, Tune, Voice};
use std::{
    fs,
    io::Write,
    path::Path,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
};

/// Something to do at a moment, in seconds.
type Plan<'a> = Vec<(f32, Box<dyn Fn(&Sender<Order>) + 'a>)>;

fn main() {
    let folder = Path::new("preview/sounds");
    fs::create_dir_all(folder).expect("the folder can be made");
    let scene = |places: [f32; 4], music: f32, tune: Tune| Scene { volume: 1.0, places, music, tune };
    let quiet = scene([0.0; 4], 0.0, Tune::Stars);
    let play = |cue: Cue, volume: f32, side: f32| move |line: &Sender<Order>| line.send(Order::Play { cue, volume, side }).unwrap();

    let chatter = |from: f32, to: f32, volume: f32| -> Plan {
        let mut plan: Plan = Vec::new();
        let mut at = from;
        let mut k = 0;
        while at < to {
            let cue = if k % 4 == 3 { Cue::Bird } else { Cue::Says(Feeling::Chatting) };
            plan.push((at, Box::new(play(cue, volume, ((k * 7) % 5) as f32 * 0.3 - 0.6))));
            at += 1.7 + (k * 5 % 4) as f32 * 0.6;
            k += 1;
        }
        plan
    };
    write(folder, "1-stars", 45.0, scene([0.9, 0.0, 0.0, 0.0], Scene::MUSIC, Tune::Stars), Vec::new());
    write(folder, "2-morning-valley", 50.0, scene([0.0, 0.2, 0.2, 0.0], Scene::MUSIC, Tune::Morning), chatter(3.0, 46.0, 0.8));
    write(folder, "3-campfire", 45.0, scene([0.0, 0.2, 0.15, 0.0], Scene::MUSIC, Tune::Campfire), chatter(3.0, 42.0, 0.8));
    write(folder, "4-danger", 40.0, scene([0.0, 0.5, 0.0, 0.5], Scene::MUSIC, Tune::Danger), Vec::new());
    write(folder, "5-just-nature", 30.0, scene([0.0, 0.55, 0.7, 0.0], 0.0, Tune::Morning), chatter(2.0, 27.0, 0.5));

    let creatures = [
        (Body::TwoLegs, Head::LongEars, Legs::Paws),
        (Body::FourLegs, Head::Horns, Legs::Hooves),
        (Body::Slider, Head::Beak, Legs::Paws),
        (Body::FourLegs, Head::Snout, Legs::Stilts),
    ];
    let mut plan: Plan = Vec::new();
    for (k, (body, head, legs)) in creatures.into_iter().enumerate() {
        let voice = Arc::new(Voice::new(&Species { body, head, legs, ..Species::STARTER }));
        let start = 0.3 + k as f32 * 7.5;
        plan.push((start, Box::new(move |line| line.send(Order::Voice(voice.clone())).unwrap())));
        for (n, feeling) in [Feeling::Chatting, Feeling::Happy, Feeling::Asking, Feeling::Sad].into_iter().enumerate() {
            plan.push((start + n as f32 * 1.8, Box::new(play(Cue::Says(feeling), 1.0, 0.0))));
        }
    }
    write(folder, "6-four-creature-voices", 30.0, quiet, plan);
    for (k, cue) in Cue::ALL.into_iter().enumerate() {
        write(folder, &format!("cue-{k:02}-{cue:?}").replace(['(', ')'], "-"), 5.5, quiet, vec![(0.1, Box::new(play(cue, 1.0, 0.0)))]);
    }
}

fn write(folder: &Path, name: &str, seconds: f32, scene: Scene, mut plan: Plan) {
    let (line, orders) = channel();
    let mut mixer = Mixer::new(orders);
    line.send(Order::Scene(scene)).unwrap();
    plan.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut plan = plan.into_iter().peekable();
    let mut samples = Vec::new();
    let mut piece = [0.0; 960];
    while samples.len() < (seconds * RATE as f32) as usize * 2 {
        let now = samples.len() as f32 / 2.0 / RATE as f32;
        while let Some((_, act)) = plan.next_if(|p| p.0 <= now) {
            act(&line);
        }
        if now > seconds - 2.5 && scene.music + scene.places.iter().sum::<f32>() > 0.0 {
            // Long clips end softly.
            line.send(Order::Scene(Scene { places: [0.0; 4], music: 0.0, ..scene })).unwrap();
        }
        mixer.render(&mut piece, false);
        samples.extend(piece);
    }
    let size = samples.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1, 0, 2, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend([4, 0, 16, 0]);
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(samples.iter().flat_map(|s| ((s * 32_767.0) as i16).to_le_bytes()));
    fs::File::create(folder.join(format!("{name}.wav"))).and_then(|mut f| f.write_all(&file)).expect("the sound can be saved");
    println!("{name}");
}
