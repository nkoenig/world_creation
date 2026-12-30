//! The M0 speed test: fly between space and the village, then hold still at each level.

use crate::{
    WorldMap,
    camera::{Rig, View},
};
use bevy::prelude::*;
use std::fmt::Write;

const TRIPS: usize = 10;
const FLIGHT_SECONDS: f32 = 3.0;
const HOLD_SECONDS: f32 = 10.0;
/// Let new terrain settle before measuring a hold.
const SETTLE_SECONDS: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Fly { trip: usize, down: bool },
    Hold(usize),
}

const HOLDS: [&str; 3] = ["Space", "Region", "Village"];

#[derive(Default, Clone)]
pub struct Frames(Vec<f32>);

impl Frames {
    pub fn push(&mut self, seconds: f32) {
        self.0.push(seconds * 1000.0);
    }

    /// Average frames per second, the frame time that 95% of frames beat, and the slowest frame.
    pub fn summary(&self) -> (f32, f32, f32) {
        if self.0.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut sorted = self.0.clone();
        sorted.sort_by(f32::total_cmp);
        let average = sorted.iter().sum::<f32>() / sorted.len() as f32;
        let slow = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)];
        (1000.0 / average, slow, sorted[sorted.len() - 1])
    }
}

#[derive(Resource, Default)]
pub struct SpeedTest {
    step: Option<Step>,
    time: f32,
    flying: Frames,
    holds: [Frames; 3],
    pub report: Option<String>,
}

impl SpeedTest {
    pub fn start(&mut self) {
        *self = Self { step: Some(Step::Fly { trip: 0, down: true }), ..default() };
    }

    pub fn stop(&mut self) {
        self.step = None;
    }

    pub fn progress(&self) -> Option<String> {
        Some(match self.step? {
            Step::Fly { trip, .. } => format!("Testing: trip {} of {TRIPS}", trip + 1),
            Step::Hold(k) => format!("Testing: {}", HOLDS[k]),
        })
    }

    fn write_report(&self) -> String {
        let mut text = String::new();
        let rows = std::iter::once(("Zooming", &self.flying)).chain(HOLDS.into_iter().zip(&self.holds));
        for (name, frames) in rows {
            let (fps, slow, worst) = frames.summary();
            let good = if slow <= 1000.0 / 30.0 && worst <= 100.0 { "PASS" } else { "SLOW" };
            let _ = writeln!(text, "{name}: {fps:.0} fps, 95% under {slow:.0} ms, worst {worst:.0} ms  {good}");
        }
        text
    }
}

pub struct SpeedTestPlugin;

impl Plugin for SpeedTestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpeedTest>().add_systems(Update, run.before(crate::camera::CameraSet));
    }
}

fn run(time: Res<Time<Real>>, map: Res<WorldMap>, mut test: ResMut<SpeedTest>, mut rig: ResMut<Rig>) {
    let Some(step) = test.step else { return };
    let site = &map.0.terrain.site;
    let dt = time.delta_secs();
    if test.time == 0.0 {
        match step {
            Step::Fly { down, .. } => rig.fly_in(if down { View::village(site) } else { View::space(site) }, FLIGHT_SECONDS),
            Step::Hold(k) => rig.fly_in([View::space(site), View::region(site), View::village(site)][k], 0.5),
        }
    }
    test.time += dt.max(1e-6);
    let next = match step {
        Step::Fly { trip, down } => {
            test.flying.push(dt);
            if test.time < FLIGHT_SECONDS + 0.2 {
                return;
            } else if down {
                Some(Step::Fly { trip, down: false })
            } else if trip + 1 < TRIPS {
                Some(Step::Fly { trip: trip + 1, down: true })
            } else {
                Some(Step::Hold(0))
            }
        }
        Step::Hold(k) => {
            if test.time > SETTLE_SECONDS {
                test.holds[k].push(dt);
            }
            if test.time < HOLD_SECONDS + SETTLE_SECONDS {
                return;
            } else if k + 1 < HOLDS.len() {
                Some(Step::Hold(k + 1))
            } else {
                None
            }
        }
    };
    test.step = next;
    test.time = 0.0;
    if next.is_none() {
        let report = test.write_report();
        info!("speed test\n{report}");
        test.report = Some(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_finds_slow_frames() {
        let mut frames = Frames::default();
        for _ in 0..99 {
            frames.push(0.010);
        }
        frames.push(0.200);
        let (fps, slow, worst) = frames.summary();
        assert!((80.0..100.0).contains(&fps));
        assert!((slow - 10.0).abs() < 0.01);
        assert!((worst - 200.0).abs() < 0.01);
    }
}
