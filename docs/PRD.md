# Product requirements: World Creation (working title)

**Status:** Version 1.0, approved 2026-12-29. M0 is in progress. Two questions remain in section 13.
**Owners:** the design team (decisions, drawings, testing), Claude (documents and all code).
**Technical design:** see [README](README.md) for the list of TDDs.

Labels used in this document:

- **Decided**: the design team has said so.
- **Proposed**: a suggestion that still needs a yes from the design team.
- **P0** is needed for the first complete version (the MVP), **P1** for version 1.0, **P2** for later.
- All balance numbers are starting guesses to be tuned by playtesting.

## 1. The game in one paragraph

You are the god of a small planet. Made-up creatures live on it, and they have minds of their own. You can send rain, quakes, ice ages and wonders, but every power costs belief, and belief only comes from creatures who are doing well and notice you. Help too little and they struggle. Help too much and they get spoiled, stop inventing and stop evolving. Zoom from the whole planet down to a single house, answer the wishes you choose, survive the chaos, and guide your creatures from the stone age to the stars.

## 2. Goals

1. **Make restraint fun.** The best move is often a small nudge, or nothing at all.
2. **Make every world different.** Two players should end up with different creatures and different histories.
3. **Make it feel alive at every zoom level.** The planet, the regions and the houses are one place.
4. **Look clearly richer than Stardew Valley** on a phone and a tablet.
5. **Be a project that people of all ages can design together.** Claude writes the code. The design team decides, draws, tests and tunes. Creatures, traits, powers and wishes live in simple data files that anyone can edit.

### Not goals

- Multiplayer, chat or any online feature.
- Ads, in-app purchases, loot boxes or daily-login rewards.
- Progress while the game is closed (**decided**).
- Controlling individual creatures, or hero characters (**decided**: heroes are dropped).
- iOS, PC or console versions of 1.0.

## 3. Players

| Player | What they want |
|---|---|
| **The young creator (about 8 to 13)** | To see what happens, make strange creatures, cause a volcano, and collect every species |
| **The parent or grown-up player** | A thoughtful game with real trade-offs, playable in short sessions and safe to hand over |

The game must be understandable without reading long text. It is a single-player game, but it should be fun for two people to share on a sofa with a tablet.

## 4. Design pillars

Use these to settle arguments. If a feature breaks a pillar, change the feature.

1. **Every power has a price.** It costs belief, and it has a side effect you can see.
2. **They decide, you nudge.** Creatures are never puppets.
3. **Struggle makes them stronger.** Disasters are tools as well as threats.
4. **One world, any distance.** There are no loading screens between planet and house.
5. **Kind to the player.** There is no game over, no guilt for being away and no trick to make you spend.

## 5. The core loop

1. **Watch.** Time runs and creatures explore, build, squabble and choose.
2. **Notice.** Wishes, warnings and changes appear on the world itself.
3. **Decide.** Grant, ignore, or answer in a surprising way.
4. **Act.** Spend belief on a power available at this zoom level.
5. **See what happens.** Good effects, side effects and changes in grit play out.
6. **Grow.** New traits, new species and new inventions lead to the next age.

| Loop | Length | What the player gets |
|---|---|---|
| Moment | 10 to 60 seconds | A power, a reaction, a wish answered |
| Session | 15 to 30 minutes | A new trait or species, an invention, a disaster survived |
| World | 15 to 20 hours | Stone age to space age, a filled codex page set, a new world to start |

### The first 15 minutes

| Time | What happens |
|---|---|
| 0:00 | Make your first creature: body, head, legs, tail, pattern, colors and home |
| 0:02 | The first village lights a fire. The player learns to zoom |
| 0:04 | The first wish arrives. Granting it teaches belief |
| 0:07 | A second wish arrives that is better left alone. Ignoring it teaches grit |
| 0:10 | Chaos is switched on. A small event comes with a clear warning |
| 0:15 | The first evolution, no later than this in a normal game |

## 6. Feature requirements

### 6.1 World and time

| ID | Requirement | Priority |
|---|---|---|
| WLD-1 | Each world is a round planet built from a seed, with oceans, mountains, rivers and at least 8 biomes | P0 |
| WLD-2 | Time only moves while the game is open and unpaused. Closing the app, locking the screen or taking a call stops the world (**decided**) | P0 |
| WLD-3 | The player can pause, and run time at 1x or 2x. Powers can be aimed while paused | P0 |
| WLD-4 | Worlds are long-running and save by themselves. The player never has to press Save | P0 |
| WLD-5 | At least 3 separate worlds can be kept at once | P1 |
| WLD-6 | The land changes for good: rivers move, volcanoes make islands, forests spread or shrink | P0 |
| WLD-7 | There are day and night, and four seasons | P0 |

**Time scale (proposed):** one world year lasts 30 seconds at 1x.

### 6.2 Zoom

| ID | Requirement | Priority |
|---|---|---|
| ZOM-1 | Pinching moves smoothly from the whole planet to a single house with no loading screen and no cut (**decided**: zoom from planet to houses) | P0 |
| ZOM-2 | There are three power levels, **planet**, **region** and **village**. The power bar changes as the player crosses between them (**decided**: different powers at each level) | P0 |
| ZOM-3 | Wishes, warnings and big events can be seen from planet view as marks on the world | P0 |
| ZOM-4 | Tapping a mark flies the camera to it. A Back button returns to the previous view | P0 |
| ZOM-5 | At village level the player sees individual creatures walking, working, playing and sleeping | P0 |

### 6.3 Belief

| ID | Requirement | Priority |
|---|---|---|
| BEL-1 | Every power costs belief (**decided**: belief is your energy) | P0 |
| BEL-2 | Belief grows faster when there are more creatures, when they are thriving and when they have noticed your work lately | P0 |
| BEL-3 | Belief has a maximum that rises with each age, so it cannot be hoarded forever | P0 |
| BEL-4 | A full tank takes about 7 to 9 minutes to earn at 1x in a healthy world | P0 |
| BEL-5 | Repeating the same power impresses creatures less each time | P0 |
| BEL-6 | Tapping the belief meter explains, in one short sentence, why it is rising or falling | P0 |

### 6.4 Grit and spoiled creatures

**Decided:** spoiled creatures, and two meters called Belief and Grit.

| ID | Requirement | Priority |
|---|---|---|
| GRT-1 | Each village has grit from 0 to 100. Gifts lower it. Surviving hardship and solving its own problems raise it | P0 |
| GRT-2 | Below 25 a village is **spoiled**: it invents nothing, does not evolve, and gives only a quarter of its normal belief | P0 |
| GRT-3 | Gifts close together hurt grit more than gifts spread out | P0 |
| GRT-4 | A spoiled village looks spoiled: creatures lounge about, houses get shabby, and wishes become silly and demanding | P0 |
| GRT-5 | A spoiled village can always recover if it is left alone or faces a challenge | P0 |

### 6.5 Powers

| ID | Requirement | Priority |
|---|---|---|
| POW-1 | Powers come in three families: **boons**, **disasters** and **wonders** (**decided**) | P0 |
| POW-2 | Every boon has a visible flip side (**decided**) | P0 |
| POW-3 | Every disaster has a possible upside, such as richer soil or a new trait | P0 |
| POW-4 | Before confirming, the player sees the cost, the area and an icon for both the good and the risky effect | P0 |
| POW-5 | A wonder costs 80% of a full tank, lowers grit across its region and stays on the map as a landmark. Only one can stand in each region | P0 for one wonder, P1 for all |
| POW-6 | New powers unlock with new ages | P0 |
| POW-7 | The effect of a power starts within one second of confirming it | P0 |

**Power list.** Cost is a share of the full belief tank, so powers stay meaningful in every age.

| Power | Level | Family | Cost | Good side | Risky side | Unlocks | Priority |
|---|---|---|---|---|---|---|---|
| Whisper | Village | Boon | 4% | Suggests an idea, such as "move" or "make peace" | They may do the opposite | Stone | P0 |
| Bless a home | Village | Boon | 5% | A happy, healthy household | Neighbors get jealous | Stone | P0 |
| Lightning | Village | Disaster | 6% | Awe, and gives fire | Burns buildings | Stone | P0 |
| Rich fields | Village | Boon | 8% | A bumper harvest | Attracts predators and pests | Farming | P0 |
| Dry spell | Region | Disaster | 10% | Drives heat and thirst traits, dries out swamps | Crops fail | Stone | P0 |
| Rain | Region | Boon | 12% | Crops grow, rivers fill | Low ground can flood | Stone | P0 |
| Great storm | Region | Disaster | 12% | Clears old forest, tests sea folk | Wrecks boats and roofs | Farming | P1 |
| Send herds | Region | Boon | 15% | Food and new companions | Grazing strips the land | Farming | P1 |
| Earthquake | Region | Disaster | 16% | Exposes metal, opens passes | Topples buildings | Metal | P0 |
| Move a river | Region | Boon | 18% | Brings water to a new valley | Takes it from another | Farming | P0 |
| Warm or cool the planet | Planet | Boon | 30% | Opens frozen or scorched land | Shifts every biome a little | Farming | P0 |
| Volcano | Planet | Disaster | 30% | New land and rich soil | Ash, lava and fear | Stone | P0 |
| Raise or sink land | Planet | Boon | 35% | Joins or splits continents | Changes coasts and currents | Machine | P1 |
| Ice age | Planet | Disaster | 40% | Strong evolution pressure everywhere | Hunger across the world | Metal | P0 |
| World Tree | Region | Wonder | 80% | Shelter, food and awe | Villages fight over it | Farming | P0 |
| Heartspring | Region | Wonder | 80% | Heals the sick, never runs dry | Creatures stop digging wells | Machine | P1 |
| Sky Island | Region | Wonder | 80% | A new home only flyers can reach | Its shadow cools the land below | Electric | P1 |

### 6.6 Wishes

**Decided:** villages ask for things, and these are called wishes, never prayers.

| ID | Requirement | Priority |
|---|---|---|
| WSH-1 | Every wish comes from something really happening to that village, never from a random list | P0 |
| WSH-2 | At most 3 wishes are open at once. Each stays open for about 3 minutes at 1x | P0 |
| WSH-3 | The player can grant a wish, ignore it, or solve it another way. All three have consequences | P0 |
| WSH-4 | Ignoring a wish is sometimes the best choice. The village may solve it alone and gain grit | P0 |
| WSH-5 | Some wishes conflict: two villages want the same river | P1 |
| WSH-6 | A wish shows who is asking, what for, and what is causing it, in 15 words or fewer | P0 |
| WSH-7 | At least 12 wish types in the MVP and 30 in version 1.0 | P0, P1 |

### 6.7 Evolution and creatures

| ID | Requirement | Priority |
|---|---|---|
| EVO-1 | The player builds the first creature from body parts, patterns, colors and a home biome (**decided**) | P0 |
| EVO-2 | New traits come from pressure: cold, heat, flood, drought, hunger, predators, heights and darkness (**decided**: struggle drives evolution) | P0 |
| EVO-3 | Every trait changes how the creature looks and what it can do, and has a drawback | P0 |
| EVO-4 | When a species is ready to change, the player sees two possible traits and which is more likely. They can pay belief to tip the odds, but not to guarantee the result | P0 |
| EVO-5 | Groups kept apart in different places can become separate species | P0 |
| EVO-6 | Species can go extinct. They stay in the codex (**decided**) | P0 |
| EVO-7 | At least 12 traits in the MVP and 24 in version 1.0 | P0, P1 |

### 6.8 Free will

| ID | Requirement | Priority |
|---|---|---|
| FRW-1 | Villages choose for themselves when to grow, move, trade, feud, make friends or explore (**decided**) | P0 |
| FRW-2 | Each village has a personality that can be seen in its choices: for example bold, careful, curious or stubborn | P0 |
| FRW-3 | Villages can misread your work: they may ignore you, argue about you, or start admiring the volcano instead | P0 |
| FRW-4 | The player can find out why a village did something with one tap | P0 |
| FRW-5 | Quarrels are shown as cartoon scuffles, blockades and stolen goods, with no gore | P1 |

### 6.9 Chaos

| ID | Requirement | Priority |
|---|---|---|
| CHS-1 | Trouble you did not cause strikes the world: meteors, plagues, wildfires, floods, monsters (**decided**) | P0 |
| CHS-2 | Chaos is more likely in places the player has not looked at lately | P0 |
| CHS-3 | Every chaos event gives a warning at least 20 seconds ahead that can be seen from planet view | P0 |
| CHS-4 | Chaos can never wipe out the last village. At least 10 creatures survive | P0 |
| CHS-5 | Chaos eases off when the world is struggling and builds up when things are too easy | P0 |
| CHS-6 | At least 5 event types in the MVP and 10 in version 1.0 | P0, P1 |
| CHS-7 | A trickster character is behind some of the chaos, with a face and a sense of humor | P2, needs a decision |

### 6.10 Ages

**Decided:** the world moves through ages. The total length of 15 to 20 hours is **decided**. The six below and their lengths are **proposed**.

| Age | Target length at 1x | What changes | New problems |
|---|---|---|---|
| Stone | 1.5 hours | Fires, huts, tools | Cold, hunger, predators |
| Farming | 2.5 hours | Fields, boats, bigger villages | Crop failure, floods, jealousy |
| Metal | 3 hours | Walls, roads, trade | Feuds, cut-down forests |
| Machine | 3.5 hours | Factories, trains, towns | Smoke, crowded streets |
| Electric | 3.5 hours | Lights at night, radio, flight | Blackouts, belief is harder to impress |
| Space | 3 hours | Rockets and domes | Leaving home |

| ID | Requirement | Priority |
|---|---|---|
| AGE-1 | A new age begins when the creatures have made 5 of that age's 6 inventions. The player cannot buy an age | P0 |
| AGE-2 | Each age changes buildings, clothes, sounds, wishes and powers | P0 |
| AGE-3 | Ages 1 to 3 are in the MVP, and ages 4 to 6 in version 1.0 | P0, P1 |
| AGE-4 | The space age ends with creatures launching a seed ship. The player can keep playing or start a new world with one trait carried over | P1 |

### 6.11 Creature codex

| ID | Requirement | Priority |
|---|---|---|
| CDX-1 | Every new species gets a codex page automatically (**decided**) with a turning 3D model, traits, home, ancestors and the event that shaped it | P0 |
| CDX-2 | The player can rename any species | P0 |
| CDX-3 | A family tree shows how species are related | P1 |
| CDX-4 | The codex is shared across all worlds, so collecting continues | P1 |
| CDX-5 | Undiscovered traits appear as silhouettes with a hint such as "Lives where it never stops snowing" | P1 |

### 6.12 Losing and recovering

| ID | Requirement | Priority |
|---|---|---|
| LOS-1 | There is no game over. When a world collapses, a few survivors start again with high grit (**decided**) | P0 |
| LOS-2 | Creatures can die. This is shown gently: they fade into light, with no blood or bodies (**decided**) | P0 |

## 7. Look and feel

**Decided:** graphics must be above the level of Stardew Valley, in stylized 3D that looks like a handmade toy diorama. Prototype images are in [TDD-03](TDD-03-planet-and-graphics.md#8-art-direction).

"Above Stardew Valley" is a matter of taste, so these are the tests we will use:

| ID | Requirement | Priority |
|---|---|---|
| ART-1 | Real-time 3D with sunlight, moving shadows at village level, and day-to-night color | P0 |
| ART-2 | Water that moves and reflects the sky color, with shoreline foam | P0 |
| ART-3 | Visible weather: rain, snow, drifting clouds with shadows, lightning and ash | P0 |
| ART-4 | Everything alive moves: trees sway, creatures breathe, smoke rises, windows glow at night | P0 |
| ART-5 | One consistent style, set by a one-page art guide and a palette. No mixing of asset packs in the final game | P0 |
| ART-6 | Creatures are appealing and readable at 1 cm tall on a phone, and every trait can be seen on the model | P0 |
| ART-7 | In a blind side-by-side of 5 screenshots, at least 8 of 10 people say ours looks more detailed than Stardew Valley | P0 gate |

**Sound:** soft music that changes with age and mood, creature voices in a made-up language, and a distinct sound for each power (P0 basic, P1 full).

## 8. Interface

| ID | Requirement | Priority |
|---|---|---|
| UIX-1 | Works on phones (landscape) and tablets, with layouts suited to each | P0 |
| UIX-2 | Everything can be done with one or two fingers. Touch targets are at least 48 dp | P0 |
| UIX-3 | At most 5 powers show at once, with the rest one swipe away. Belief, time and menu are always visible | P0 |
| UIX-4 | Text is short, at about a 9-year-old's reading level, and can be made larger | P0 |
| UIX-5 | No information relies on color alone. Screen shake and flashing can be turned off | P0 |
| UIX-6 | Teaching happens inside the first world, with no separate tutorial screens | P0 |

## 9. Safety and privacy

**Decided:** family first, with no ads, purchases, accounts or data collection. A Play Store release stays possible.

| ID | Requirement | Priority |
|---|---|---|
| SAF-1 | No ads, purchases, accounts, chat or links to the web | P0 |
| SAF-2 | The app collects no data and does not ask for internet permission | P0 |
| SAF-3 | No blood, gore or frightening close-ups | P0 |
| SAF-4 | Creature beliefs are invented. The game does not copy or joke about real religions | P0 |

If the game goes on Google Play with children in its audience, the [Families policy](https://support.google.com/googleplay/android-developer/answer/9893335?hl=en) applies. Collecting nothing makes that much simpler, although a privacy policy is still needed.

## 10. Quality bar

| ID | Requirement | Priority |
|---|---|---|
| PRF-1 | At least 30 frames per second on the target phone and tablet, with a 60 fps option on faster devices | P0 |
| PRF-2 | From tapping the icon to playing a saved world in under 10 seconds on the target device | P0 |
| PRF-3 | No progress older than 60 seconds is ever lost, even if the phone dies | P0 |
| PRF-4 | A 30-minute session uses no more than 12% of the battery on the target phone and does not get uncomfortably hot | P1 |
| PRF-5 | The whole game works with no network connection | P0 |
| PRF-6 | The download is under 300 MB | P1 |

**Target device:** a mid-range Android phone and tablet from about 2022 (**decided**). The first test phone is a Pixel 10 Pro, which is much faster than that, so a pass on it does not prove the target. **Minimum:** Android 12 with Vulkan.

## 11. How we know it works

The game collects no data, so we learn by watching people play.

| Question | Test | Target |
|---|---|---|
| Is it fun early? | After the M1 build, do testers ask to keep playing after 20 minutes? | Yes, on 2 separate days |
| Does restraint matter? | Automated players: "grant everything" compared with "balanced" | Granting everything reaches the Farming age at least twice as slowly |
| Is doing nothing also wrong? | Automated "do nothing" player | At least 1.5 times slower than balanced |
| Is it clear? | New player explains belief and grit after 15 minutes | 4 of 5 players |
| Do worlds differ? | 20 automated worlds compared | No two have the same set of species at the Metal age |

## 12. Scope and milestones

Each milestone ends with a build the design team can play. Details and tasks are in [TDD-06](TDD-06-build-plan.md).

| Milestone | What you can play | Go or no-go question |
|---|---|---|
| **M0 Zoom proof** | Spin a planet, zoom to a village of moving creatures | Does it run at 30 fps on your device and look good enough? |
| **M1 One valley** | Belief, grit, wishes and 5 powers in one region with simple art | Is it fun? |
| **M2 Living planet** | Evolution, first creature builder, codex, free will | Do the worlds surprise you? |
| **M3 MVP** | Chaos, ages 1 to 3, one wonder, first full-quality art and sound | Would a friend play it for an hour? |
| **M4 Full history** | Ages 4 to 6, all powers, the ending | Does it hold up for 15 hours? |
| **M5 Version 1.0** | Polish, balance, accessibility, optional store release | Ready to share? |

### Main risks

| Risk | What we do about it |
|---|---|
| Seamless zoom is too slow on phones | Prove it first, in M0, before building anything else |
| Bevy is less proven on Android than other engines | M0 tests it on your devices. The simulation does not depend on Bevy, so it survives an engine change |
| Claude cannot feel how the game plays on a phone | Every milestone ends with a build and a few questions for the design team |
| 3D art made by code looks plain | A modular creature kit, preview images for every change, and free CC0 models where they fit the style |
| Too many systems to balance | Automated players run thousands of years overnight |
| The scope is too big | MVP stops at 3 ages. Each milestone is worth playing by itself |
| Grit feels like punishment | Show it through funny lazy creatures, and test it in M1 |

## 13. Questions

### Still open

None of these block M0. The first test phone is a Pixel 10 Pro.

| # | Question | Default used in this draft | What changes with a different answer |
|---|---|---|---|
| Q1 | Which mid-range phone or tablet can we also test on? | Mid-range from about 2022, Android 12 or later | Section 10 and TDD-03 budgets |
| Q2 | Should a funny trickster character cause some of the chaos? | Later, if at all | CHS-7 |
| Q3 | What is the game's real name? | "World Creation" | Text and app ID |

The legends book from the first brainstorm is left out, because it was not picked.

### Answered on 2026-12-30

| Question | Answer |
|---|---|
| Art style | Stylized 3D |
| Who designs the first creature | The player, from body parts |
| How harsh | Death and extinction, no gore, no game over |
| Name for village requests | Wishes |
| Two meters, Belief and Grit | Yes |
| Engine and who builds it | Bevy. Claude writes all the code, the design team reviews |
| Audience | Family first, no ads or data collection, store possible later |
| Target device | Mid-range Android |
| Length of a world | 15 to 20 hours, in sessions of 15 to 30 minutes |
