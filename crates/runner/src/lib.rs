//! Plays many worlds with automated players and no graphics (TDD-06 section 4).

pub mod players;

use players::Player;
use sim::{Event, TileGrid, WishEnding, World, clock::TICKS_PER_YEAR, noise::Rng};
use std::{fmt::Write, sync::Arc};

/// Inventions that end an age (AGE-1).
const AGE_INVENTIONS: usize = 5;

/// How one world went for one player.
#[derive(Default)]
pub struct Outcome {
    /// Year of the fifth invention.
    pub farming: Option<f32>,
    pub lowest_population: f32,
    /// Averages over the first 100 years, or all of them if the world is shorter.
    pub population: f32,
    pub grit: f32,
    pub wellbeing: f32,
    pub belief: f32,
    pub spoiled: f32,
    pub villages: f32,
    /// Opened, granted, eased, solved alone and unsolved.
    pub wishes: [u32; 5],
    /// Year of the first wish, and the longest wait between wishes in the first 40 years.
    pub first_wish: f32,
    pub longest_wait: f32,
    pub csv: String,
}

/// Plays a copy of a new world.
pub fn play(start: &World, player: Player, years: u64) -> Outcome {
    let mut world = start.clone();
    let seed = world.state().seed;
    let mut rng = Rng::new(u64::from(seed) * 31 + 7);
    let mut result = Outcome { lowest_population: f32::MAX, first_wish: f32::MAX, ..Default::default() };
    let early = years.min(100);
    let mut last_wish = 0.0;
    for tick in 0..years * TICKS_PER_YEAR {
        let command = if tick % 2 == 0 { player.act(&world, &mut rng) } else { None };
        for event in world.tick(command.as_slice()) {
            match event {
                Event::WishOpened { .. } => {
                    let year = world.state().year();
                    result.wishes[0] += 1;
                    result.first_wish = result.first_wish.min(year);
                    if year < 40.0 {
                        result.longest_wait = result.longest_wait.max(year - last_wish);
                    }
                    last_wish = year;
                }
                Event::WishClosed { ending, .. } => {
                    let slot = match ending {
                        WishEnding::Granted => 1,
                        WishEnding::Eased => 2,
                        WishEnding::Alone => 3,
                        WishEnding::Unsolved => 4,
                    };
                    result.wishes[slot] += 1;
                }
                _ => {}
            }
        }
        let state = world.state();
        if result.farming.is_none() && state.inventions.len() >= AGE_INVENTIONS {
            result.farming = Some(state.year());
        }
        if !(tick + 1).is_multiple_of(TICKS_PER_YEAR) {
            continue;
        }
        let year = (tick + 1) / TICKS_PER_YEAR;
        let count = state.villages.len() as f32;
        let average = |f: &dyn Fn(&sim::Village) -> f32| state.villages.iter().map(f).sum::<f32>() / count;
        let (grit, wellbeing, awe) = (average(&|v| v.grit), average(&|v| v.wellbeing), average(&|v| v.awe));
        result.lowest_population = result.lowest_population.min(state.population());
        if year <= early {
            let share = 1.0 / early as f32;
            result.population += state.population() * share;
            result.grit += grit * share;
            result.wellbeing += wellbeing * share;
            result.belief += world.belief_per_year() * 2.0 * share;
            result.spoiled += average(&|v| f32::from(v.spoiled)) * share;
            result.villages += count * share;
        }
        if year.is_multiple_of(10) {
            writeln!(
                result.csv,
                "{seed},{},{year},stone,{:.0},{count},1,{:.1},{grit:.1},{wellbeing:.1},{awe:.1},{},{},0",
                player.name(),
                state.population(),
                state.belief,
                result.wishes[1],
                result.wishes[3] + result.wishes[4],
            )
            .expect("writing to a string cannot fail");
        }
    }
    result
}

pub const CSV_HEADER: &str = "seed,player,year,age,population,villages,species,belief,average grit,average wellbeing,average awe,wishes granted,wishes ignored,chaos events\n";

/// Plays every world with every player. One list per player, in the order of `Player::ALL`.
pub fn play_all(worlds: u32, years: u64) -> Vec<Vec<Outcome>> {
    let rules = Arc::new(data::load().unwrap_or_else(|problems| panic!("problems in data/:\n{}", problems.join("\n"))));
    let grid = Arc::new(TileGrid::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let mut results: Vec<Vec<Outcome>> = Player::ALL.iter().map(|_| Vec::new()).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                let (rules, grid) = (rules.clone(), grid.clone());
                scope.spawn(move || {
                    let mut done = Vec::new();
                    for seed in (0..worlds).filter(|s| s % threads == worker) {
                        let start = World::new(seed, rules.clone(), grid.clone());
                        done.push(Player::ALL.map(|player| play(&start, player, years)));
                    }
                    done
                })
            })
            .collect();
        for worker in workers {
            for world in worker.join().expect("a world crashed") {
                for (list, outcome) in results.iter_mut().zip(world) {
                    list.push(outcome);
                }
            }
        }
    });
    results
}

/// The year in which a share of the worlds had reached the Farming age. Infinite if they had not.
pub fn farming_year(outcomes: &[Outcome], share: f32) -> f32 {
    let mut years: Vec<f32> = outcomes.iter().map(|o| o.farming.unwrap_or(f32::INFINITY)).collect();
    years.sort_by(f32::total_cmp);
    years[((years.len() - 1) as f32 * share) as usize]
}

/// A table for people to read.
pub fn report(results: &[Vec<Outcome>], years: u64) -> String {
    let mut out =
        format!("{} worlds of {years} years. Averages cover the first 100 years, and wishes are per 100 years.\n\n", results[0].len());
    out += "player            farming  range      people lowest villages grit happy spoiled belief/min  wishes granted eased alone unsolved  first gap\n";
    for (player, list) in Player::ALL.iter().zip(results) {
        let mean = |f: &dyn Fn(&Outcome) -> f32| list.iter().map(f).sum::<f32>() / list.len() as f32;
        let wish = |slot: usize| mean(&|r| r.wishes[slot] as f32) * 100.0 / years as f32;
        writeln!(
            out,
            "{:<17} {:>7.0} {:>4.0}-{:<4.0} {:>7.0} {:>6.0} {:>8.1} {:>4.0} {:>5.0} {:>6.0}% {:>10.1} {:>7.1} {:>7.1} {:>5.1} {:>5.1} {:>8.1} {:>6.1} {:>3.0}",
            player.name(),
            farming_year(list, 0.5),
            farming_year(list, 0.1),
            farming_year(list, 0.9),
            mean(&|r| r.population),
            list.iter().map(|r| r.lowest_population).fold(f32::MAX, f32::min),
            mean(&|r| r.villages),
            mean(&|r| r.grit),
            mean(&|r| r.wellbeing),
            mean(&|r| r.spoiled) * 100.0,
            mean(&|r| r.belief),
            wish(0),
            wish(1),
            wish(2),
            wish(3),
            wish(4),
            median(list.iter().map(|r| r.first_wish).collect()),
            median(list.iter().map(|r| r.longest_wait).collect()),
        )
        .expect("writing to a string cannot fail");
    }
    out
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pass marks in TDD-06: restraint wins, and so does paying attention.
    #[test]
    fn helping_wisely_beats_every_simple_plan() {
        let results = play_all(12, 460);
        let report = report(&results, 460);
        println!("{report}");
        let farming = |player: Player| farming_year(&results[Player::ALL.iter().position(|&p| p == player).unwrap()], 0.5);
        let balanced = farming(Player::Balanced);
        // Within 25% of the 180 years that the stone age should last.
        assert!((135.0..=225.0).contains(&balanced), "{report}");
        // A little looser than the marks for 100 worlds, because 12 worlds vary more.
        assert!(farming(Player::GrantEverything) >= balanced * 1.9, "{report}");
        assert!(farming(Player::DoNothing) >= balanced * 1.4, "{report}");
        assert!(farming(Player::OnlyDisasters) >= balanced * 1.35, "{report}");
        for outcome in results.iter().flatten() {
            assert!(outcome.lowest_population >= 9.99, "a last village was lost");
            assert_eq!(outcome.csv.lines().count(), 46);
            assert_eq!(outcome.csv.lines().next().unwrap().split(',').count(), CSV_HEADER.split(',').count());
        }
    }
}
