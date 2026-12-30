//! Fixed-step world time (TDD-01 section 4).

pub const TICKS_PER_SECOND: f64 = 4.0;
pub const TICKS_PER_YEAR: u64 = 120;
/// After a slow frame, run at most this many ticks and drop the rest.
pub const MAX_CATCH_UP: u32 = 4;
/// A longer gap means the app was suspended. It counts as no time at all.
pub const SUSPEND_GAP: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Paused,
    Normal,
    Double,
}

#[derive(Clone, Debug)]
pub struct WorldClock {
    pub speed: Speed,
    tick: u64,
    pending: f64,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self { speed: Speed::Normal, tick: 0, pending: 0.0 }
    }
}

impl WorldClock {
    /// Adds real seconds and returns how many ticks to run now.
    pub fn advance(&mut self, real_seconds: f64) -> u32 {
        if !(0.0..=SUSPEND_GAP).contains(&real_seconds) {
            return 0;
        }
        let rate = match self.speed {
            Speed::Paused => return 0,
            Speed::Normal => TICKS_PER_SECOND,
            Speed::Double => TICKS_PER_SECOND * 2.0,
        };
        self.pending += real_seconds * rate;
        let due = self.pending.floor();
        self.pending -= due;
        let ticks = (due as u32).min(MAX_CATCH_UP);
        self.tick += u64::from(ticks);
        ticks
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn year(&self) -> u64 {
        self.tick / TICKS_PER_YEAR
    }

    /// 0 to 3, starting in spring.
    pub fn season(&self) -> u64 {
        self.tick % TICKS_PER_YEAR / (TICKS_PER_YEAR / 4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(clock: &mut WorldClock, seconds: f64) {
        for _ in 0..(seconds * 60.0) as u32 {
            clock.advance(1.0 / 60.0);
        }
    }

    #[test]
    fn a_year_is_thirty_seconds() {
        let mut clock = WorldClock::default();
        run(&mut clock, 30.1);
        assert_eq!(clock.year(), 1);
        clock.speed = Speed::Double;
        run(&mut clock, 30.0);
        assert_eq!(clock.year(), 3);
    }

    #[test]
    fn nothing_happens_while_paused_or_away() {
        let mut clock = WorldClock { speed: Speed::Paused, ..Default::default() };
        run(&mut clock, 60.0);
        clock.speed = Speed::Normal;
        clock.advance(8.0 * 3600.0);
        assert_eq!(clock.tick(), 0);
    }

    #[test]
    fn slow_frames_slow_the_world_down() {
        let mut clock = WorldClock { speed: Speed::Double, ..Default::default() };
        assert_eq!(clock.advance(1.0), MAX_CATCH_UP);
        assert_eq!(clock.advance(0.0), 0);
    }
}
