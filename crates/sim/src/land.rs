//! The ground of the valley: soil, water, weather and floods.
//!
//! Every field covers the whole planet, but M1 only changes the tiles of one valley.

use crate::{
    TileGrid,
    noise::{noise, smoothstep},
    random::Stream,
    rules::Rules,
    terrain::{Terrain, river_x},
};
use serde::{Deserialize, Serialize};

pub const SEASON_TICKS: u64 = 30;
/// Ground wetter than this starts to flood where it is low.
const SOAKED: f32 = 84.0;
const LOW_GROUND: f32 = 9.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Land {
    /// Sea level is 0.
    pub height: Vec<f32>,
    /// 0 is freezing and 100 is hot.
    pub temperature: Vec<f32>,
    /// Usual wetness, 0 to 100.
    pub climate: Vec<f32>,
    /// Wetness now, without powers.
    pub moisture: Vec<f32>,
    /// 0 to 10.
    pub fertility: Vec<f32>,
    /// Depth of standing water on dry land, 0 to 100.
    pub flood: Vec<f32>,
    pub river: Vec<bool>,
    /// The tiles that are part of the game, nearest to the first village first.
    pub valley: Vec<u32>,
    /// How much wetter than usual this season is. Below 0 is dry.
    pub rainfall: f32,
    pub spells: Vec<Spell>,
}

/// A change to the ground that wears off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spell {
    pub power: String,
    pub center: u32,
    pub tiles: Vec<u32>,
    pub moisture: f32,
    pub fertility: f32,
    pub until: u64,
}

impl Land {
    pub fn new(grid: &TileGrid, terrain: &Terrain, rules: &Rules) -> Self {
        let count = grid.directions.len();
        let mut land = Self {
            height: Vec::with_capacity(count),
            temperature: Vec::with_capacity(count),
            climate: Vec::with_capacity(count),
            moisture: Vec::new(),
            fertility: Vec::with_capacity(count),
            flood: vec![0.0; count],
            river: Vec::with_capacity(count),
            valley: grid.within(grid.nearest(terrain.site.up, 0), rules.balance.valley.radius),
            rainfall: 0.0,
            spells: Vec::new(),
        };
        for &d in &grid.directions {
            let height = terrain.height(d);
            let temperature = (terrain.temperature(d, height) * 100.0).clamp(0.0, 100.0);
            let river = height > 0.0 && terrain.site.local(d).is_some_and(|(x, y)| y.abs() < 140.0 && (x - river_x(y)).abs() < 22.0);
            let soil = if height > 0.0 {
                let warm = smoothstep(15.0, 50.0, temperature) * (1.0 - 0.5 * smoothstep(85.0, 100.0, temperature));
                let flat = 1.0 - 0.9 * smoothstep(8.0, 32.0, height);
                (4.4 + 1.2 * noise(d * 60.0) + if river { 1.2 } else { 0.0 }) * warm * flat
            } else if height > -12.0 {
                // Fish in shallow water.
                2.4
            } else {
                1.0
            };
            land.height.push(height);
            land.temperature.push(temperature);
            land.climate.push((terrain.moisture(d) * 100.0).clamp(0.0, 100.0));
            land.fertility.push(soil.clamp(0.0, 10.0));
            land.river.push(river);
        }
        land.moisture = land.climate.clone();
        land
    }

    pub fn is_dry_land(&self, tile: u32) -> bool {
        self.height[tile as usize] > 0.5
    }

    pub fn is_low(&self, tile: u32) -> bool {
        self.is_dry_land(tile) && self.height[tile as usize] < LOW_GROUND
    }

    /// Wetness now, with the powers that are still working.
    pub fn wetness(&self, tile: u32) -> f32 {
        let spells: f32 = self.spells.iter().filter(|s| s.tiles.contains(&tile)).map(|s| s.moisture).sum();
        (self.moisture[tile as usize] + spells).clamp(0.0, 100.0)
    }

    /// How much grows here now, 0 to 10.
    pub fn harvest(&self, tile: u32) -> f32 {
        let soil = self.fertility[tile as usize];
        if !self.is_dry_land(tile) {
            return soil;
        }
        let wet = self.wetness(tile);
        let watered = 0.25 + 0.75 * smoothstep(12.0, 50.0, wet) - 0.3 * smoothstep(82.0, 100.0, wet);
        let spells: f32 = self.spells.iter().filter(|s| s.tiles.contains(&tile)).map(|s| s.fertility).sum();
        ((soil * watered + spells) * (1.0 - 0.8 * self.flood[tile as usize] / 100.0)).clamp(0.0, 10.0)
    }

    /// Runs once per season: next season's weather, and what it does to the ground.
    pub fn turn_season(&mut self, tick: u64, rules: &Rules, rng: &mut Stream) {
        let weather = &rules.balance.weather;
        // Two rolls make middling seasons more common than extreme ones.
        let roll = rng.range(-1.0, 1.0) + rng.range(-1.0, 1.0);
        self.rainfall = (self.rainfall * weather.memory + roll * weather.swing).clamp(-weather.limit, weather.limit);
        let year = tick / crate::clock::TICKS_PER_YEAR;
        if year < weather.first_dry_year {
            self.rainfall = self.rainfall.clamp(-8.0, 8.0);
        } else if year < weather.first_dry_year + 2 {
            self.rainfall = -weather.first_dry_amount;
        }
        // Spring is wetter and autumn is drier.
        let season = [6.0, 0.0, -6.0, 0.0][(tick / SEASON_TICKS % 4) as usize];
        for k in 0..self.valley.len() {
            let tile = self.valley[k] as usize;
            let target = (self.climate[tile] + self.rainfall + season).clamp(0.0, 100.0);
            self.moisture[tile] += (target - self.moisture[tile]) * 0.6;
        }
    }

    /// Runs every tick: spells wear off and floods rise and fall.
    pub fn update(&mut self, tick: u64, years: f32) {
        self.spells.retain(|s| s.until > tick);
        for k in 0..self.valley.len() {
            let tile = self.valley[k];
            if !self.is_low(tile) {
                continue;
            }
            let wet = self.wetness(tile);
            let flood = &mut self.flood[tile as usize];
            if wet > SOAKED {
                *flood += (wet - SOAKED) * 8.0 * years;
            } else {
                // Dry ground drains much faster.
                *flood -= (14.0 + (SOAKED - wet) * 1.2) * years;
            }
            *flood = flood.clamp(0.0, 100.0);
        }
    }
}
