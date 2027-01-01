# TDD-02: Simulation

**Status:** 1.0, 2026-12-29.
**Covers:** the planet's data, villages, belief, grit, evolution, free will and species.
**Depends on:** [TDD-01](TDD-01-architecture.md). Powers, wishes, chaos and ages are in [TDD-04](TDD-04-gameplay-systems.md).

All constants live in `data/balance.json`. Values here are starting guesses.

## 1. What we simulate

We simulate **villages and species**, not individual creatures. The creatures you see at village level are actors showing what their village is doing. This keeps thousands of creatures affordable, and fits the decision to have no heroes.

| Thing | Maximum |
|---|---|
| Tiles | 10,242 |
| Regions | about 256, each about 40 tiles |
| Villages | 60 |
| Living species | 24 |
| Creatures (as numbers) | about 20,000 |

## 2. The planet's data

The sphere is an icosahedron with each edge divided into 32. That gives 10 x 32² + 2 = **10,242 tiles**. Each tile has 6 neighbors, except 12 tiles that have 5. Neighbors are stored in a table, so no rule needs to know about the poles.

Tile fields are stored as one `Vec` per field:

| Field | Range | Notes |
|---|---|---|
| `height` | -100 to 100 | Sea level is 0 |
| `temperature`, `moisture` | 0 to 100 | Move toward climate targets |
| `fertility` | 0 to 10 | |
| `water_flow`, `downhill` | | Rivers |
| `biome` | id | Worked out from the fields above |
| `cover` | 0 to 100 | Trees or grass |
| `ore`, `ash`, `scar` | 0 to 100 | Results of events |
| `region`, `village` | id | -1 for none |

### World generation

1. Pick 8 to 12 plates by seeded flood fill. Plate edges make mountains and trenches.
2. Add noise, then set sea level so land covers 35 to 45% of the planet.
3. Temperature comes from latitude and height. Moisture comes from distance to sea and prevailing wind.
4. Rivers flow downhill from wet highlands. Fill hollows so that every river reaches a lake or the sea.
5. Assign biomes: ocean, beach, grassland, forest, jungle, swamp, desert, tundra, ice, mountain.
6. Group tiles into regions that follow coasts and ridges.
7. Score starting places for the chosen home biome. Require fresh water, food and at least 3 different biomes within 12 tiles.

If no place passes, try the next seed, up to 20 times. Target: under 3 seconds on the target device, behind a "world forming" animation.

## 3. Order of systems

Each tick runs in a fixed order so results can be repeated:

1. Apply commands
2. Climate, water and spreading effects (part of the planet)
3. Food, population and wellbeing (villages take turns, each once per 10 ticks)
4. Belief and grit
5. Wishes
6. Chaos
7. Once a year per village: free will decision, inventions
8. Every 4 years per species: evolution check
9. Codex and events

### One valley (M1)

M1 plays in one valley: the tiles within 6 steps of the first village. Tile fields already cover the whole planet, so M2 can open the rest without changing the save.

**Weather.** Each season the valley gets wetter or drier than usual, and most of that carries over to the next season, so droughts and wet years last a while. Wet low ground floods. A new world always has a dry spell in years 4 and 5, so the first wishes have a real cause early on.

## 4. Villages

```rust
pub struct Village {
    pub id: VillageId,
    pub tile: TileId,
    pub species: SpeciesId,
    pub population: f32,
    pub food: f32,          // years of food stored
    pub wellbeing: f32,     // 0 to 100
    pub grit: f32,          // 0 to 100, starts at 60
    pub awe: f32,           // 0 to 100, how much they notice you. Starts at 50
    pub personality: Personality,               // bold, curious, stubborn, friendly: 0 to 1
    pub relations: BTreeMap<VillageId, f32>,    // -100 to 100
    pub recent_gifts: Vec<(Tick, PowerId)>,
    pub admires: Admired,                       // You, or a landmark such as a volcano
}
```

### Food and population

```
capacity   = sum of fertility over the village tile and its 6 neighbors * age_food
population += growth * population * (1 - population / capacity)   per year
growth     = 0.09
```

After M1 balancing, a point of fertility feeds 1.6 creatures in the Stone age, not 2.0, and a new village takes 40% of its parent.

| | Stone | Farming | Metal | Machine | Electric | Space |
|---|---|---|---|---|---|---|
| `age_food` | 2.0 | 3.0 | 4.5 | 6.5 | 8.5 | 12.0 |
| Villages expected | 3 | 8 | 16 | 25 | 35 | 45 |
| Population expected | 150 | 600 | 1,800 | 4,000 | 7,500 | 13,000 |

Traits, seasons, weather and events change fertility and capacity. When food stores are empty, population falls by up to 10% a year.

### Wellbeing

```
target    = 40% food + 30% health and shelter + 20% safety + 10% joy
wellbeing moves 25% of the way to target each year
```

## 5. Belief

One tank for the whole world.

```
income per year = sqrt( sum over villages of  population * wellbeing/100 * awe/100 * g(grit) )

g(grit) = 0.25                                at 25 or below
        = rises in a straight line to 1.0     from 25 to 45
        = 1.0                                 above 45
```

The square root keeps early villages important and stops late worlds from flooding the player with belief. Villages that admire something else count for zero.

**Check at expected populations**, with wellbeing 60, awe 50 and healthy grit:

| Age | Population | Belief per minute at 1x | Tank | Minutes to fill |
|---|---|---|---|---|
| Stone | 150 | 13.4 | 100 | 7.5 |
| Farming | 600 | 26.8 | 200 | 7.5 |
| Metal | 1,800 | 46.5 | 350 | 7.5 |
| Machine | 4,000 | 69.3 | 550 | 7.9 |
| Electric | 7,500 | 94.9 | 800 | 8.4 |
| Space | 13,000 | 124.9 | 1,100 | 8.8 |

This meets the 7 to 9 minute goal in BEL-4. A new world with 30 creatures earns about 6 a minute, so it starts with 50 belief already in the tank.

**Awe**

- Seeing a power adds awe: village level +10, region +15, planet +20, wonder +40.
- Each use of the same power in the last 10 years halves the gain (BEL-5).
- Awe drifts toward 20 by 3 points a year.

## 6. Grit

| Cause | Change |
|---|---|
| Village-level gift | -4 |
| Region-level gift | -8 to each village affected |
| Planet-level gift | -6 to each village that benefits |
| Wonder | -20 across the region, -3 everywhere else |
| Granting a wish | -6 on top of the power used |
| Survived a disaster | +10 |
| Survived a chaos event | +12 |
| Solved its own wish | +6 |
| Drift | 1 point a year toward 50 |

**Gifts close together:** multiply the loss by `1 + 0.9 * (gifts in the last 10 years)`, up to 3.0 (GRT-3).

**What this means in play:** drift only repairs a village that is below 50, by 10 points every 5 minutes. One region gift to the same village every 10 years, or 5 minutes, is sustainable. Three in a row spoil it: 50 falls to 42, then 27, then 4.

**Hardship without help:** a village that gets through at least 9 months of thirst, hunger or flood gains 10 grit if the player did not step in. Repeats within 10 years, and repeats of the same disaster power, earn half as much each time.

**When trouble passes by itself,** the wish closes without costing grit, because the player gave nothing.

**States**

| Grit | State | Effect |
|---|---|---|
| 25 or below | Spoiled | No inventions, no evolution, a quarter of the belief, silly wishes |
| 26 to 45 | Soft | Reduced belief and inventing, through g(grit) |
| Above 45 | Hardy | Full belief and inventing |

A village stays spoiled until it passes 35, so it does not flicker between states. A spoiled village left alone recovers from 15 to 35 in 20 years, or 10 minutes. A challenge is faster (GRT-5).

Too much hardship has no grit penalty. It already hurts through lower wellbeing and population.

## 7. Evolution

### Species

```rust
pub struct Species {
    pub id: SpeciesId,
    pub parent: Option<SpeciesId>,
    pub name: String,
    pub body_plan: BodyPlan,
    pub traits: BTreeMap<Slot, TraitId>,    // one per slot
    pub pressure: [f32; 8],                 // one per pressure, 0 to 100
    pub palette: Palette,
    pub born: Tick,
    pub shaped_by: Option<CauseId>,         // event that caused it, for the codex
}
```

**So far** there is one species in each world, and it holds only the parts and colors from the creature builder (`species.rs`). It is saved after the rest of the world, so that worlds from before the builder still load. They get the starter creature.

Collections use `BTreeMap` rather than `HashMap`, because a fixed order is needed for repeatable worlds.

**Slots:** cover, limbs, head, tail and back, senses, size.

### Pressure

Each year, compare what the species can handle with where its villages live. The result is a severity from 0 to 10 for each pressure, averaged by population.

```
pressure += severity          if severity is above 0
pressure -= 2                 otherwise
```

### Evolution check, every 4 years

A species is ready when its highest pressure is **60 or more**, its average grit is **above 25**, and it has not evolved in the last 8 years.

1. Find traits that answer that pressure, fit an open slot or upgrade the current trait, and are not blocked by the body plan.
2. Pick two, weighted by fit and personality. If only one fits, show that one.
3. Send `EvolutionReady` with the odds. The player has 30 seconds of game time to nudge one for 10% of the tank, which adds 25 points to its odds, up to 90%.
4. Roll, apply the trait, set that pressure to 0 and halve the rest.

A steady severity of 5 reaches 60 in 12 years, which is 6 minutes at 1x. The starting place is chosen so that one mild pressure exists from the beginning, which supports the 15-minute target for the first evolution.

### Traits

| Pressure | Tier 1 | Tier 2 | Tier 3 | Typical drawback |
|---|---|---|---|---|
| Cold | Thick fur | Blubber | Frost glow | Suffers in heat |
| Heat | Big ears | Sand skin | Sun scales | Suffers in cold |
| Flood | Webbed feet | Gills | Paddle tail | Slow on land |
| Drought | Water hump | Deep-root tail | Dew catcher | Needs more food |
| Hunger | Strong jaws | Tiny size | Leaf skin | Weaker or slower |
| Predators | Hard shell | Spikes | Color shift | Heavier or less friendly |
| Heights | Hooves | Gliding flaps | Wings | Fragile |
| Darkness | Big eyes | Whiskers | Glow spots | Dazzled by daylight |

That is 24 traits. The MVP uses tier 1 plus one tier 2 each for cold, flood, hunger and heights, which is 12.

### Splitting and extinction

- A group of villages with no route or trade to the rest of its species for 40 years becomes its own population with its own pressure. When it gains its next trait, it becomes a **new species** (EVO-5).
- If there are already 24 living species, splitting waits.
- When the last village of a species is gone, it is extinct. The codex page stays.
- The last village on the planet can never fall below 10 creatures (CHS-4, LOS-1).

## 8. Free will

Once a year each village scores its possible actions and picks one. This is a scoring system, not machine learning.

```
score = need * 0.5 + personality * 0.3 + whisper * 0.4 + random(0 to 0.2)
```

| Action | Driven by | Result |
|---|---|---|
| Stay and build | Low shelter | Better health and shelter |
| Farm or gather | Low food | More food |
| Found a village | Population above 80% of capacity, bold | 25% leave for a good tile within 8 tiles |
| Move away | Poor land or fear | The whole village travels |
| Explore | Curious | Finds land, neighbors or ore |
| Trade | Friendly, spare goods | Better relations, shared inventions |
| Make friends or feud | Relations, crowding | Alliance, or a scuffle |
| Hold a festival | High food and joy | Joy and awe rise |
| Admire something else | Low awe, big landmark nearby | Belief from them stops |

M1 has five of these: build, gather, found a village, move and hold a festival. The first village is home: it never moves unless the player whispers it, and it never dies out. In the first playtest it moved away while the player was watching. Spoiled villages only lounge about, and leave 35% of their harvest in the fields.

**Whisper** makes the village decide at once, and adds 0.4 to one action. For stubborn villages above 0.7 there is a 30% chance it adds to the opposite action.

**Reading your work (FRW-3).** After each power, a village reacts by chance based on awe and personality: thank you, ignore it, argue about it, or credit something else. Arguing lowers joy a little for a year and never costs belief directly.

Each decision stores its two strongest reasons. Tapping a village shows them, for example: "They moved because food ran low and they are bold."

## 9. Codex data

A page is created on `SpeciesEvolved` or `SpeciesSplit`. It holds the species data, home biome, parent, `shaped_by`, world name, world year and the player's name for it. Names are made from syllables in `data/names.json`, and the player can change them.

## 10. Requirements covered

WLD-1, WLD-6, WLD-7, BEL-2, BEL-3, BEL-4, BEL-5, GRT-1, GRT-2, GRT-3, GRT-5, EVO-2, EVO-3, EVO-4, EVO-5, EVO-6, EVO-7, FRW-1, FRW-2, FRW-3, FRW-4, LOS-1, CDX-1.

## 11. Tests

- Same seed and commands give an identical state hash after 500 years, twice on the same machine.
- After any command or tick: no negative population, no value outside its range, no missing species.
- `g(grit)` and the belief table match the numbers in section 5.
- A cold start location produces a cold trait in at least 90 of 100 seeds within 40 years.
- Three region gifts in 3 years bring a village at grit 50 below 25.
- 100 seeds: no world loses its last village.
