# TDD-04: Powers, wishes, chaos and ages

**Status:** 1.0, 2026-12-29.
**Covers:** everything the player does to the world and everything it throws back.
**Depends on:** [TDD-02](TDD-02-simulation.md) for belief, grit and villages.

## 1. Powers

Powers are data. Code provides a small set of effects that data can combine, so most new powers need no new code.

```json
"rain": {
  "name": "Rain",
  "level": "region",
  "family": "boon",
  "cost_share": 0.12,
  "radius_tiles": 2,
  "effects": [
    { "moisture": { "amount": 30, "years": 2 } },
    { "fertility": { "amount": 1.5, "years": 2 } }
  ],
  "flip_side": [{ "chance": 0.35, "delay_years": 0.5, "effect": { "flood": { "amount": 45 } } }],
  "counts_as_gift": true,
  "good_text": "Crops grow and rivers fill",
  "risky_text": "Low ground might flood"
}
```

The radius is 2 tiles rather than 4, so that in one valley the player has to choose who gets the rain. A whisper is not a gift, because it only gives them an idea.

**Cost** = `cost_share` x the tank size for the current age, rounded up.

### Effect types

| Effect | Used by |
|---|---|
| `tile_change` | Rain, dry spell, volcano, ice age, quake |
| `climate_shift` | Warm or cool the planet, ice age |
| `move_river` | Move a river |
| `change_height` | Volcano, raise or sink land, quake |
| `fertility_boost`, `food_change` | Rich fields, herds, dry spell |
| `village_change` (wellbeing, population, awe, relations) | Bless a home, lightning, Heartspring |
| `suggest_action` | Whisper |
| `flood`, `fire`, `spawn_threat` | Flip sides and chaos |
| `place_landmark` | Wonders |

### Casting

1. The player picks a power. The affected area glows on the ground.
2. A card shows the cost, the good effect and the risky effect as icons (POW-4). Odds are shown as "might" or "likely", not percentages.
3. The player drags to aim and confirms. Any power costing 30% or more needs a one-second hold, to prevent accidents.
4. `CastPower.validate` checks belief, age, level, target and the one-wonder-per-region rule.
5. Belief is spent, effects are scheduled and the visual starts at once (POW-7).

There is no undo. Consequences are the point of the game.

### Every disaster's upside

| Disaster | Upside |
|---|---|
| Lightning | A village without fire learns it. Awe |
| Dry spell | Heat and drought pressure. Clears swamps |
| Great storm | Clears old forest, which regrows richer |
| Earthquake | Adds ore, can open a mountain pass |
| Volcano | New land. After 10 years, fertility +3 where ash fell |
| Ice age | Strong cold pressure for 15 years. Ice bridges join lands |

### Wonders

A wonder is a permanent landmark with a lasting effect within 5 tiles. Only one can stand in each region. Placing one costs grit as listed in TDD-02 and makes nearby villages want to own it, which raises the chance of feuds.

## 2. Wishes

### Where they come from

Twice a year, if fewer than 3 wishes are open, look for villages with a real problem or desire. Score each as `urgency + time since that village last asked + variety bonus`, then open the best one if it passes a threshold.

```json
"river_dried": {
  "when": [{ "field": "water", "below": 38 }],
  "text": "Our river dried up. Can you bring water?",
  "granted_if": { "field": "water", "above": 50 },
  "rest_years": 5,
  "suggests": ["rain"],
  "eased": "The river is flowing again.",
  "alone": { "text": "They dug a well!", "changes": [{ "field": "wells", "amount": 10 }] },
  "otherwise": [
    { "weight": 3, "text": "They packed up and went to look for water.", "moves": true },
    { "weight": 2, "text": "They are thirsty and tired.", "changes": [{ "field": "wellbeing", "amount": -10 }] }
  ],
  "if_granted": [{ "field": "awe", "amount": 10 }, { "field": "wellbeing", "amount": 5 }]
}
```

- `granted_if` looks at the world, not at which power was used. Any clever solution counts (WSH-3).
- The chance of solving alone rises with grit: `0.2 + 0.6 * grit / 100`. Otherwise one of the other outcomes happens, by weight.
- Wells and flood walls that villages build wear out slowly, so trouble can return.
- `rest_years` is how long a village waits before asking for the same thing again.
- `eased` is what the player reads when the trouble passes by itself.
- Endings with `moves` do not happen to the first village.
- A wish stays open for 6 years, which is 3 minutes at 1x. At most 3 are open.
- If the player is reading a wish card, its timer stops.

### MVP wishes (12)

| Wish | Cause |
|---|---|
| Our river dried up | Low water |
| Our fields are empty | Low food |
| The water keeps rising | Flooding |
| Wolves keep taking our flock | Predators |
| It is too cold here | Cold severity |
| It is too hot here | Heat severity |
| We are too crowded | Near capacity |
| Our neighbors are mean | Bad relations |
| We are sick | Plague |
| What is over that mountain? | Curious and well fed |
| We want a sign you are there | Low awe |
| Bring us breakfast in bed | Spoiled |

M1 has six: the river, empty fields, rising water, crowding, wanting a sign, and breakfast in bed.

**Conflicting wishes (P1):** if two villages share a cause, such as one river, their wishes are linked. Granting one makes the other harder.

## 3. Chaos

A director decides when trouble comes, so it feels fair and never random for its own sake.

**Tension** runs from 0 to 100.

```
tension += 4 per year
tension += 4 more per year   when average wellbeing is above 75 and average grit is below 45
tension -= 5 per year        when average wellbeing is below 35
```

At 60 or more, choose an event and a place, then subtract the event's cost of 30 to 60. In a normal world this gives an event about every 8 to 15 years, or 4 to 7.5 minutes.

**Choosing a place**

```
weight = population share * suits this event * neglect
neglect = 1 when viewed in the last year, rising to 3 after 4 years unseen
```

`SetFocus` tells the director where the player is looking (CHS-2).

**Fairness rules**

- No chaos before the first 10 minutes of a new world. The first event is always mild.
- A warning appears at least 20 seconds before the event at 1x. At 2x, the game drops to 1x when a warning starts (CHS-3).
- The same region is safe for 10 years after an event.
- Losses are capped at 40% of a village, and the last village keeps at least 10 creatures (CHS-4).

| Event | Warning | What you can do | Milestone |
|---|---|---|---|
| Meteor | Growing light in the sky | Move the village with a whisper, or use its ore later | MVP |
| Plague | Coughing, green haze | Bless homes, keep villages apart | MVP |
| Wildfire | Smoke on dry land | Rain | MVP |
| Flood | Rising river | Move the river, dry spell | MVP |
| Monster | Big footprints | Lightning, or let a tough village handle it | MVP |
| Locusts | Buzzing cloud | Storm, cold | 1.0 |
| Long winter | Early snow | Warm the planet | 1.0 |
| Sinkhole | Cracks | Whisper to move | 1.0 |
| Smog | Brown haze | Storm, rain | 1.0 |
| Sun flare | Bright auroras | Little. Electric villages go dark | 1.0 |

The trickster character (Q2) would sit on top of this director as a face and a voice. The rules would not change.

## 4. Ages and inventions

```
ideas per year = sqrt( sum over villages of  population * wellbeing/100 * hardy(grit) * wonder(awe) * calm(safety) )

hardy  = 0 when spoiled, rising in a straight line to 1 at grit 45
wonder = 0.4 with no awe, rising to 1 at awe 50
calm   = safety / 60, at most 1
```

Spoiled villages invent nothing (GRT-2). `wonder` makes ignoring the world a poor plan, and `calm` makes terror a poor plan. Both were added in M1, because without them the automated players in TDD-06 did too well.

Ideas fill the current invention. The villages choose what to invent next, based on their needs. Five of the six inventions begin the next age.

| Age | Ideas per invention | Inventions |
|---|---|---|
| Stone | 380 | Fire, stone tools, shelters, clothing, language, art |
| Farming | 1,140 | Crops, taming, pottery, boats, wheel, calendar |
| Metal | 2,370 | Smelting, walls, roads, writing, money, sails |
| Machine | 4,120 | Steam, trains, printing, medicine, factories, clocks |
| Electric | 5,630 | Light, radio, flight, plastics, computers, clean power |
| Space | 6,360 | Rockets, satellites, domes, robots, star maps, seed ship |

These costs follow from the target lengths in the PRD and the expected populations in TDD-02. For example, 150 creatures at wellbeing 60 make 9.5 ideas a year. The stone age lasts 180 years, so five inventions cost about 340 each. M1 balancing moved the Stone age to 380. The later ages have not been balanced yet.

**In the space age** the seed ship must be one of the five. Launching it plays the ending. The player can then keep going, or start a new world whose first creature begins with one trait from any codex species (AGE-4).

**On a new age:** a short celebration, new power cards, a larger tank with its current belief kept, and new building sets that spread village by village over about 5 years.

**2x speed** also halves the real time an age takes. If playtests show players always use 2x, raise the costs.

## 5. Making wonder spam fail

The first brief asked for this, so here is the full set of brakes:

1. **Cost:** 80% of a tank, or about 6 minutes of income with nothing else spent.
2. **Grit:** -20 across the region, and more if gifts came recently.
3. **Awe:** each repeat of the same wonder within 10 years impresses half as much.
4. **Space:** one wonder per region.
5. **Jealousy:** villages feud over it.

An automated "wonder spammer" player in TDD-06 checks that this strategy loses.

## 6. Requirements covered

BEL-1, POW-1, POW-2, POW-3, POW-4, POW-5, POW-6, POW-7, WSH-1, WSH-2, WSH-3, WSH-4, WSH-5, WSH-6, WSH-7, CHS-1, CHS-2, CHS-3, CHS-4, CHS-5, CHS-6, CHS-7, AGE-1, AGE-2, AGE-3, AGE-4.

## 7. Tests

- Every power, wish and event in `data/` loads and runs once in an empty test world.
- Casting without enough belief, in the wrong age or on the wrong level changes nothing and returns a reason.
- A dry-river wish closes as granted when water returns by any means.
- 200 worlds of 300 years: no event without a full warning, none in a protected region, no last village lost.
- Belief spent always equals the cost shown on the card.
