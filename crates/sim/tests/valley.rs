//! The rules of One valley, tried on small set-up worlds.

use sim::{
    Action, Command, Event, Reason, Refusal, Rules, Species, State, TileGrid, WishEnding, World,
    rules::{Chance, Effect, Field},
};
use std::sync::{Arc, LazyLock};

static GRID: LazyLock<Arc<TileGrid>> = LazyLock::new(|| Arc::new(TileGrid::new()));
static RULES: LazyLock<Arc<Rules>> = LazyLock::new(|| Arc::new(data::load().expect("data is checked in its own crate")));

const YEAR: u32 = 120;

fn world(seed: u32) -> World {
    World::new(seed, RULES.clone(), GRID.clone())
}

/// A world with some facts changed.
fn set_up(change: impl FnOnce(&mut State)) -> World {
    with_rules(|_| (), change)
}

fn with_rules(rule: impl FnOnce(&mut Rules), change: impl FnOnce(&mut State)) -> World {
    let mut rules = (**RULES).clone();
    rule(&mut rules);
    let mut state = world(0).state().clone();
    change(&mut state);
    World::from_state(state, Arc::new(rules), GRID.clone())
}

/// Powers without their unlucky side, so that tests do not depend on dice.
fn no_flips(rules: &mut Rules) {
    rules.powers.values_mut().for_each(|p| p.flip_side.clear());
}

fn cast(world: &World, power: &str) -> Command {
    Command::CastPower { power: power.into(), tile: world.state().villages[0].tile, idea: None }
}

fn whisper(world: &World, idea: Action) -> Command {
    Command::CastPower { power: "whisper".into(), tile: world.state().villages[0].tile, idea: Some(idea) }
}

fn run(world: &mut World, ticks: u32) -> Vec<Event> {
    (0..ticks).flat_map(|_| world.tick(&[])).collect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.2
}

#[test]
fn the_same_world_repeats_exactly_and_continues_after_loading() {
    let mut first = world(5);
    let mut second = world(5);
    for tick in 0..60 * YEAR {
        let commands: &[Command] = if tick % 700 == 0 { &[cast(&first, "rain")] } else { &[] };
        assert_eq!(first.tick(commands), second.tick(commands));
        if tick == 30 * YEAR {
            second = World::from_bytes(&second.to_bytes(), RULES.clone(), GRID.clone()).expect("a good save loads");
        }
    }
    assert_eq!(first.hash(), second.hash());
    assert_ne!(first.hash(), world(6).hash());
    assert!(World::from_bytes(b"not a world", RULES.clone(), GRID.clone()).is_none());
}

#[test]
fn worlds_from_before_the_creature_builder_still_load() {
    let species = Species { skin: 0xffffff, ..Species::STARTER };
    let new = world(5).with_species(species);
    let bytes = new.to_bytes();
    let load = |bytes: &[u8]| World::from_bytes(bytes, RULES.clone(), GRID.clone());
    assert_eq!(load(&bytes).unwrap().state().species, species);
    // The species comes last: five parts of one byte and three colors of four. Older worlds end before it.
    let old = bytes.len() - 17;
    assert_eq!(load(&bytes[..old]).unwrap().state().species, Species::STARTER);
    assert!(load(&bytes[..bytes.len() - 2]).is_none(), "half a species is damage");
}

#[test]
fn nothing_breaks_in_500_years() {
    for seed in 0..10 {
        let mut world = world(seed);
        let mut random = sim::noise::Rng::new(u64::from(seed));
        let powers: Vec<String> = RULES.powers.keys().cloned().collect();
        for tick in 0..500 * YEAR {
            let mut commands = Vec::new();
            if tick % 97 == 0 {
                let mut pick = |n: usize| (random.unit() * n as f32) as usize;
                let valley = &world.state().land.valley;
                let (tile, idea) = (valley[pick(valley.len())], Some(Action::CHOICES[pick(5)]));
                commands.push(Command::CastPower { power: powers[pick(powers.len())].clone(), tile, idea });
            }
            world.tick(&commands);
            if tick % YEAR != 0 {
                continue;
            }
            let state = world.state();
            assert!((0.0..=100.0).contains(&state.belief));
            assert!(state.population() >= 9.99, "seed {seed}: the last village was lost");
            assert!((1..=4).contains(&state.villages.len()) && state.wishes.len() <= 3);
            for v in &state.villages {
                for value in [v.wellbeing, v.grit, v.awe, v.shelter, v.joy, v.safety, world.read(v, Field::Water)] {
                    assert!((0.0..=100.0).contains(&value), "seed {seed}: {v:?}");
                }
                assert!(v.population.is_finite() && (0.0..=2.0).contains(&v.food));
                assert!(state.land.is_dry_land(v.tile) || v.id == 1);
                assert!(state.villages.iter().all(|o| o.id == v.id || !GRID.within(v.tile, 2).contains(&o.tile)), "villages keep apart");
            }
        }
    }
}

#[test]
fn belief_follows_the_table_in_the_design() {
    let world = set_up(|s| {
        let v = &mut s.villages[0];
        (v.population, v.wellbeing, v.awe, v.grit) = (150.0, 60.0, 50.0, 50.0);
    });
    // Two years pass each minute.
    assert!(close(world.belief_per_year() * 2.0, 13.4));
}

#[test]
fn grit_lets_belief_through() {
    let share = |grit: f32, spoiled: bool| {
        let world = set_up(|s| (s.villages[0].grit, s.villages[0].spoiled) = (grit, spoiled));
        world.grit_share(&world.state().villages[0])
    };
    assert!(close(share(80.0, false), 1.0) && close(share(45.0, false), 1.0));
    assert!((share(35.0, false) - 0.625).abs() < 0.01);
    assert!((share(34.0, true) - 0.25).abs() < 0.01);
}

#[test]
fn three_gifts_in_a_row_spoil_a_village_and_time_heals_it() {
    let mut world = with_rules(no_flips, |s| (s.villages[0].grit, s.belief) = (50.0, 100.0));
    let mut reasons = Vec::new();
    for _ in 0..3 {
        let rain = cast(&world, "rain");
        reasons.extend(world.tick(&[rain]).into_iter().filter_map(|e| match e {
            Event::GritChanged { reason, .. } => Some(reason),
            _ => None,
        }));
    }
    assert_eq!(reasons, [Reason::GritGift, Reason::GritManyGifts, Reason::GritManyGifts]);
    let events = run(&mut world, 20);
    assert!(events.contains(&Event::Spoiled { village: 1 }));
    let v = &world.state().villages[0];
    assert!(v.spoiled && v.doing == Action::Lounge && world.ideas_per_year() == 0.0);

    // They will not listen while they are spoiled.
    let idea = whisper(&world, Action::Festival);
    world.tick(&[idea]);
    assert_eq!(world.state().villages[0].doing, Action::Lounge);
    let events = run(&mut world, 40 * YEAR);
    assert!(events.contains(&Event::NoLongerSpoiled { village: 1 }));
}

#[test]
fn powers_are_refused_with_a_reason_and_change_nothing() {
    let mut poor = set_up(|s| s.belief = 3.0);
    let rich = set_up(|s| s.belief = 100.0);
    let far = (0..).find(|t| !rich.state().land.valley.contains(t)).unwrap();
    let empty = *rich.state().land.valley.last().unwrap();
    let at = |power: &str, tile: u32| Command::CastPower { power: power.into(), tile, idea: None };
    assert_eq!(poor.check(&cast(&poor, "rain")), Err(Refusal::NotEnoughBelief));
    assert_eq!(rich.check(&cast(&rich, "snow")), Err(Refusal::UnknownPower));
    assert_eq!(rich.check(&at("rain", far)), Err(Refusal::OutsideValley));
    assert_eq!(rich.check(&at("lightning", empty)), Err(Refusal::NoVillageHere));
    assert_eq!(rich.check(&at("rain", empty)), Ok(()));
    assert_eq!(rich.check(&cast(&rich, "whisper")), Err(Refusal::NeedsIdea));
    assert_eq!(rich.check(&whisper(&rich, Action::Lounge)), Err(Refusal::NeedsIdea));
    assert_eq!(rich.check(&Command::DismissWish { wish: 9 }), Err(Refusal::WishIsGone));
    assert_eq!(rich.check(&Command::ReadWish { wish: None }), Ok(()));

    let mut quiet = poor.clone();
    let rain = cast(&poor, "rain");
    poor.tick(&[rain]);
    quiet.tick(&[]);
    assert_eq!(poor.hash(), quiet.hash());
}

#[test]
fn every_power_costs_what_the_card_says() {
    for (id, power) in &RULES.powers {
        let mut world = set_up(|s| s.belief = 90.0);
        let cost = world.cost(power);
        let command = if id == "whisper" { whisper(&world, Action::Gather) } else { cast(&world, id) };
        let before = world.state().villages[0].awe;
        let events = world.tick(&[command]);
        assert!(events.iter().any(|e| matches!(e, Event::PowerCast { cost: paid, .. } if *paid == cost)));
        assert!(close(world.state().belief, 90.0 - cost), "{id}");
        assert!(world.state().villages[0].awe > before + 5.0, "{id} is noticed");
    }
    assert_eq!(world(0).cost(&RULES.powers["rain"]), 12.0);
}

#[test]
fn a_repeated_power_impresses_less() {
    let mut world = with_rules(no_flips, |s| (s.belief, s.villages[0].awe) = (100.0, 20.0));
    let mut gains = Vec::new();
    for _ in 0..3 {
        let before = world.state().villages[0].awe;
        let bolt = cast(&world, "lightning");
        world.tick(&[bolt]);
        gains.push(world.state().villages[0].awe - before);
    }
    assert!(close(gains[0], 10.0) && close(gains[1], 5.0) && close(gains[2], 2.5), "{gains:?}");
}

#[test]
fn rain_ends_a_drought_and_can_flood() {
    let flood = |rules: &mut Rules| {
        let rain = rules.powers.get_mut("rain").unwrap();
        rain.flip_side = vec![Chance { chance: 1.0, delay_years: 0.5, effect: Effect::Flood { amount: 90.0 } }];
    };
    let mut world = with_rules(flood, |s| {
        s.belief = 100.0;
        s.land.moisture.fill(20.0);
    });
    let water = |w: &World| w.read(&w.state().villages[0], Field::Water);
    let (before, food) = (water(&world), world.capacity(&world.state().villages[0]));
    let rain = cast(&world, "rain");
    world.tick(&[rain]);
    assert!(water(&world) > before + 25.0);
    assert!(world.capacity(&world.state().villages[0]) > food);
    assert_eq!(world.read(&world.state().villages[0], Field::Flood), 0.0);
    let events = run(&mut world, YEAR / 2);
    assert!(events.iter().any(|e| matches!(e, Event::FlipSide { power, .. } if power == "rain")));
    assert!(world.read(&world.state().villages[0], Field::Flood) > 50.0);
    run(&mut world, 2 * YEAR);
    assert!(world.state().land.spells.is_empty(), "rain wears off");
}

#[test]
fn a_dry_spell_drains_a_flood_and_toughens_them() {
    let mut world = with_rules(no_flips, |s| {
        s.belief = 100.0;
        let tile = s.villages[0].tile as usize;
        s.land.flood[tile] = 80.0;
    });
    let mut waiting = world.clone();
    let dry = cast(&world, "dry_spell");
    let grit = world.state().villages[0].grit;
    world.tick(&[dry]);
    run(&mut world, YEAR);
    run(&mut waiting, YEAR + 1);
    let flood = |w: &World| w.read(&w.state().villages[0], Field::Flood);
    assert!(flood(&world) < 1.0 && flood(&waiting) > flood(&world) + 5.0);
    let events = run(&mut world, YEAR + 20);
    assert!(events.contains(&Event::GritChanged { village: 1, amount: 10.0, reason: Reason::GritSurvived }));
    assert!(world.state().villages[0].grit > grit);
}

#[test]
fn lightning_teaches_fire_and_burns_dry_villages_most() {
    let burn = |moisture: f32| {
        let mut world = with_rules(
            |r| r.powers.get_mut("lightning").unwrap().flip_side[0].chance = 1.0,
            |s| {
                s.belief = 100.0;
                s.land.moisture.fill(moisture);
            },
        );
        let bolt = cast(&world, "lightning");
        let events = world.tick(&[bolt]);
        assert!(events.contains(&Event::InventionMade { invention: "fire".into() }));
        let before = world.state().villages[0].shelter;
        run(&mut world, 7);
        // A second bolt teaches nothing new.
        let bolt = cast(&world, "lightning");
        assert!(!world.tick(&[bolt]).iter().any(|e| matches!(e, Event::InventionMade { .. })));
        before - world.state().villages[0].shelter
    };
    assert!(burn(20.0) > 25.0 && burn(90.0) < 8.0);
}

#[test]
fn blessing_a_home_works_from_the_fields_too() {
    let mut world = with_rules(no_flips, |s| s.belief = 100.0);
    let field = GRID.neighbors(world.state().villages[0].tile).next().unwrap();
    let (joy, shelter) = (world.state().villages[0].joy, world.state().villages[0].shelter);
    world.tick(&[Command::CastPower { power: "bless_home".into(), tile: field, idea: None }]);
    let v = &world.state().villages[0];
    assert!(v.joy > joy + 25.0 && v.shelter > shelter + 10.0);
}

#[test]
fn a_whisper_sways_a_village_unless_it_is_stubborn() {
    let festivals = |stubborn: f32| {
        let mut count = 0;
        let mut world = set_up(|s| {
            let v = &mut s.villages[0];
            (v.personality.stubborn, v.shelter, v.joy, v.food) = (stubborn, 80.0, 40.0, 1.0);
            v.personality.bold = 0.5;
        });
        for _ in 0..40 {
            let mut state = world.state().clone();
            (state.belief, state.villages[0].food, state.villages[0].joy) = (100.0, 1.0, 40.0);
            world = World::from_state(state, RULES.clone(), GRID.clone());
            let idea = whisper(&world, Action::Festival);
            let events = world.tick(&[idea]);
            let Some(Event::Decided { action, reasons, .. }) = events.iter().find(|e| matches!(e, Event::Decided { .. })) else {
                panic!("a whisper leads to a decision at once")
            };
            if *action == Action::Festival {
                assert!(!reasons.contains(&Reason::Contrary));
                count += 1;
            }
        }
        count
    };
    let (easy, stubborn) = (festivals(0.2), festivals(0.9));
    assert_eq!(easy, 40);
    assert!((15..39).contains(&stubborn), "{stubborn}");
    for action in Action::CHOICES {
        assert_ne!(action.opposite(), action);
    }
    assert_eq!(Action::Lounge.opposite(), Action::Move);
}

/// Sets how wet the land is, for good.
fn soak(state: &mut State, wetness: f32) {
    state.land.moisture.fill(wetness);
    state.land.climate.fill(wetness);
}

/// Opens a wish by making its cause true, and stops village decisions from getting in the way.
fn wishing(kind: &str, change: impl FnOnce(&mut State)) -> World {
    let mut world = with_rules(no_flips, |s| {
        s.belief = 100.0;
        s.tick = 58;
        change(s);
    });
    let events = run(&mut world, 2);
    assert!(events.iter().any(|e| matches!(e, Event::WishOpened { kind: k, .. } if k == kind)), "{kind}: {events:?}");
    world
}

fn ending(events: &[Event]) -> Option<WishEnding> {
    events.iter().find_map(|e| if let Event::WishClosed { ending, .. } = e { Some(*ending) } else { None })
}

#[test]
fn a_dry_river_wish_is_granted_by_rain() {
    let mut world = wishing("river_dried", |s| soak(s, 25.0));
    let rain = cast(&world, "rain");
    let events = world.tick(&[rain]);
    assert_eq!(ending(&events), Some(WishEnding::Granted));
    assert!(events.iter().any(|e| matches!(e, Event::GritChanged { reason: Reason::GritWish, .. })));
    assert!(world.state().wishes.is_empty());
}

#[test]
fn trouble_that_passes_by_itself_costs_no_grit() {
    let mut world = wishing("river_dried", |s| soak(s, 25.0));
    let mut state = world.state().clone();
    soak(&mut state, 60.0);
    world = World::from_state(state, RULES.clone(), GRID.clone());
    let events = world.tick(&[]);
    assert_eq!(ending(&events), Some(WishEnding::Eased));
    assert!(!events.iter().any(|e| matches!(e, Event::GritChanged { .. })));
}

#[test]
fn every_wish_comes_from_its_cause() {
    wishing("fields_empty", |s| s.villages[0].food = 0.1);
    wishing("water_rising", |s| {
        let tile = s.villages[0].tile as usize;
        s.land.flood[tile] = 95.0;
        s.land.moisture.fill(90.0);
    });
    wishing("want_sign", |s| s.villages[0].awe = 10.0);
    wishing("too_crowded", |s| s.villages[0].population = 120.0);
    wishing("breakfast_in_bed", |s| (s.villages[0].grit, s.villages[0].spoiled, s.villages[0].joy) = (10.0, true, 40.0));
}

#[test]
fn a_wish_waits_while_its_card_is_open() {
    let mut world = wishing("want_sign", |s| s.villages[0].awe = 5.0);
    let wish = world.state().wishes[0].id;
    let left = world.state().wishes[0].left;
    world.tick(&[Command::ReadWish { wish: Some(wish) }]);
    run(&mut world, 30);
    assert_eq!(world.state().wishes[0].left, left);
    world.tick(&[Command::ReadWish { wish: None }]);
    run(&mut world, 30);
    assert_eq!(world.state().wishes[0].left, left - 31);
}

#[test]
fn tough_villages_solve_more_by_themselves() {
    let alone = |grit: f32| {
        let mut count = 0;
        for tick in 0..60 {
            let mut world = wishing("want_sign", |s| {
                (s.villages[0].awe, s.villages[0].grit) = (5.0, grit);
            });
            // Different dice each time: other wishes roll first.
            for _ in 0..tick {
                let mut state = world.state().clone();
                state.wishes[0].id = 77;
                let mut other = World::from_state(state, RULES.clone(), GRID.clone());
                other.tick(&[Command::DismissWish { wish: 77 }]);
                let mut state = other.state().clone();
                state.wishes = world.state().wishes.clone();
                state.villages = world.state().villages.clone();
                state.reading = Some(state.wishes[0].id);
                world = World::from_state(state, RULES.clone(), GRID.clone());
            }
            let wish = world.state().wishes[0].id;
            let events = world.tick(&[Command::DismissWish { wish }]);
            let text = events.iter().find_map(|e| if let Event::WishClosed { text, .. } = e { Some(text.clone()) } else { None }).unwrap();
            assert!(!text.is_empty());
            count += u32::from(ending(&events) == Some(WishEnding::Alone));
        }
        count
    };
    let (soft, tough) = (alone(26.0), alone(95.0));
    assert!(tough > soft + 12, "{soft} soft and {tough} tough villages managed");
}

#[test]
fn an_ignored_wish_ends_after_its_time() {
    let mut world = wishing("want_sign", |s| s.villages[0].awe = 0.0);
    let events = run(&mut world, 6 * YEAR);
    assert!(matches!(ending(&events), Some(WishEnding::Alone | WishEnding::Unsolved)), "{events:?}");
}

#[test]
fn thirsty_villages_can_move_away() {
    let only_move = |r: &mut Rules| {
        let wish = r.wishes.get_mut("river_dried").unwrap();
        // Homes have to have another ending, so it is only made unlikely.
        wish.otherwise.iter_mut().filter(|o| !o.moves).for_each(|o| o.weight = 1e-6);
        (r.balance.wish.alone_base, r.balance.wish.alone_grit) = (0.0, 0.0);
    };
    let mut world = with_rules(only_move, |s| {
        s.tick = 58;
        soak(s, 22.0);
        let mut second = s.villages[0].clone();
        (second.id, second.tile) = (50, s.land.valley[40]);
        s.villages.push(second);
        s.wishes =
            [1, 50].map(|village| sim::Wish { id: village + 100, village, kind: "river_dried".into(), left: 500, helped: false }).to_vec();
    });
    let tiles = |w: &World| (w.state().villages[0].tile, w.state().villages[1].tile);
    let (home, from) = tiles(&world);
    let events = world.tick(&[Command::DismissWish { wish: 101 }, Command::DismissWish { wish: 150 }]);
    let (still_home, to) = tiles(&world);
    assert_eq!(home, still_home, "the first village never packs up");
    assert!(events.contains(&Event::VillageMoved { village: 50, from, to }) && from != to);
    assert_eq!(world.state().villages[1].doing, Action::Move);
}

#[test]
fn the_first_village_stays_for_years_unless_the_player_suggests_moving() {
    for seed in 0..10 {
        let mut world = world(seed);
        let home = world.state().villages[0].tile;
        run(&mut world, 100 * YEAR);
        assert_eq!((world.state().villages[0].id, world.state().villages[0].tile), (1, home), "seed {seed}");
    }
    let mut world = set_up(|s| {
        s.belief = 100.0;
        let home = s.villages[0].tile as usize;
        s.land.flood[home] = 90.0;
        s.villages[0].personality.stubborn = 0.0;
    });
    let tile = world.state().villages[0].tile;
    let events = world.tick(&[Command::CastPower { power: "whisper".into(), tile, idea: Some(Action::Move) }]);
    assert!(events.iter().any(|e| matches!(e, Event::VillageMoved { village: 1, .. })), "{events:?}");
}

#[test]
fn hunger_shrinks_a_village_but_the_last_one_survives() {
    let mut world = with_rules(
        |r| r.balance.valley.max_villages = 1,
        |s| {
            s.land.fertility.fill(0.0);
            s.villages[0].food = 0.0;
        },
    );
    let events = run(&mut world, 30 * YEAR);
    assert!(events.contains(&Event::StartedAgain { village: 1 }));
    let v = &world.state().villages[0];
    assert!(close(v.population, 10.0) && v.grit > 55.0);
    assert_eq!(events.iter().filter(|e| matches!(e, Event::StartedAgain { .. })).count(), 1);
}

#[test]
fn small_extra_villages_give_up() {
    let mut world = set_up(|s| {
        let mut second = s.villages[0].clone();
        (second.id, second.population) = (50, 2.0);
        second.tile = s.land.valley[40];
        s.villages.push(second);
        s.wishes.push(sim::Wish { id: 60, village: 50, kind: "want_sign".into(), left: 500, helped: false });
        s.villages[1].awe = 0.0;
        s.reading = Some(60);
    });
    let events = run(&mut world, 10);
    assert!(events.contains(&Event::VillageGone { village: 50 }));
    assert!(ending(&events).is_some() && world.state().wishes.is_empty() && world.state().reading.is_none());
    assert_eq!(world.state().villages.len(), 1);
}

#[test]
fn crowded_villages_split() {
    let mut world = set_up(|s| {
        s.belief = 100.0;
        (s.villages[0].population, s.villages[0].personality.stubborn) = (70.0, 0.0);
    });
    let settle = whisper(&world, Action::Settle);
    let events = world.tick(&[settle]);
    assert!(events.iter().any(|e| matches!(e, Event::VillageFounded { from: 1, .. })), "{events:?}");
    let villages = &world.state().villages;
    assert!(close(villages[0].population + villages[1].population, 70.0));
    assert_ne!(villages[0].name, villages[1].name);
    assert!(villages[1].last_seen().is_none());
}

#[test]
fn the_belief_jar_explains_itself() {
    let reason = |change: fn(&mut State)| set_up(change).belief_reason();
    assert_eq!(reason(|_| ()), Reason::BeliefGood);
    assert_eq!(reason(|s| s.belief = 100.0), Reason::BeliefFull);
    assert_eq!(reason(|s| s.villages[0].spoiled = true), Reason::BeliefSpoiled);
    assert_eq!(reason(|s| s.villages[0].awe = 20.0), Reason::BeliefUnnoticed);
    assert_eq!(reason(|s| s.villages[0].wellbeing = 20.0), Reason::BeliefUnhappy);
    assert_eq!(reason(|s| s.villages[0].population = 12.0), Reason::BeliefFew);
}

#[test]
fn villages_remember_gifts_and_powers() {
    let mut world = with_rules(no_flips, |s| s.belief = 100.0);
    let bolt = cast(&world, "lightning");
    world.tick(&[bolt]);
    assert_eq!((world.state().villages[0].last_seen(), world.state().villages[0].last_gift()), (Some(0), None));
    let rain = cast(&world, "rain");
    world.tick(&[rain]);
    assert_eq!(world.state().villages[0].last_gift(), Some(1));
    run(&mut world, 11 * YEAR);
    assert_eq!(world.state().villages[0].last_seen(), None);
    assert_eq!(world.rules().balance.valley.max_villages, 4);
    assert_eq!(world.grid().directions.len(), 10_242);
}

#[test]
fn villages_spread_in_every_seed() {
    for seed in 0..12 {
        let mut world = world(seed);
        run(&mut world, 120 * YEAR);
        assert!(world.state().villages.len() >= 2, "seed {seed}");
    }
}
