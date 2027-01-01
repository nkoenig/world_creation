# TDD-06: Build plan and testing

**Status:** 1.0, 2026-12-29.
**Covers:** the order of work, automated testing, balancing and release.
**Depends on:** all other TDDs.

Tasks are ordered so that each milestone can be played. Claude writes all of the code. The design team reviews each result. There are no dates, because the pace depends on how quickly you can test builds on your devices.

## 1. Working method

- One task is one branch and one small pull request. It names the requirement IDs it covers.
- A task is done when its tests and data checks pass. If it changes what the player sees, it also comes with preview images.
- You never need to read code. Each review is a picture, a short list of what changed, or a build to install and one or two questions to answer.
- Claude cannot hold your phone. Speed, touch feel, heat and fun can only be judged by the design team, so each milestone ends with a build on your devices.
- After each milestone, update the PRD with what you learned before starting the next one.
- Good jobs for young designers: draw creatures and buildings, write wishes, tune numbers in `data/`, name species, choose sounds and be the first playtester.

## 2. Milestones and tasks

### M0: Zoom proof

| # | Task | Design |
|---|---|---|
| 0.1 | GitHub repository, Rust workspace, empty Bevy app, automatic Android build, installed on your phone and tablet | TDD-01 |
| 0.2 | Tile sphere with neighbor table, plus tests | TDD-02 s2 |
| 0.3 | Terrain chunks with detail levels | TDD-03 s3 |
| 0.4 | Orbit camera with pinch, spin and the three levels | TDD-03 s2 |
| 0.5 | Ocean, sun and first ground shader | TDD-03 s4 |
| 0.6 | 120 moving creatures and 30 houses with placeholder art | TDD-03 s5, s6 |
| 0.7 | One-page [art guide](ART.md), with placeholder creatures | TDD-03 s8 |
| 0.8 | Pause, resume, screen lock and a phone call, repeated 20 times | TDD-01 s4 |
| 0.9 | On-screen speed readout. You run the test on both devices and send screenshots | TDD-03 s9 |

**Gate:** the M0 test table in TDD-03, and no crash or lost state in task 0.8. This also decides whether we stay with Bevy. Do not start M1 until it passes.

**Results so far (2026-12-30, Pixel 10 Pro):** the app installs and runs, at 55 fps with smooth scrolling. That is well above the 30 fps goal, so we stay with Bevy. This phone is faster than the mid-range target, so the goal is not proven there yet. Switching to another app and back keeps your place. Still to test: a screen lock and a phone call, repeated switching, 20 minutes at village level, and a slower device. M1 starts with the simulation, which does not depend on Bevy, while those tests finish.

### M1: One valley

| # | Task | Design |
|---|---|---|
| 1.1 | Simulation clock, commands, events, random streams, state hash | TDD-01 |
| 1.2 | Saving, backups, pause handling | TDD-01 s6 |
| 1.3 | Food, population, wellbeing | TDD-02 s4 |
| 1.4 | Belief, grit and their meters | TDD-02 s5, s6 |
| 1.5 | Power system with rain, dry spell, lightning, bless a home and whisper | TDD-04 s1 |
| 1.6 | Wishes, 6 types | TDD-04 s2 |
| 1.7 | Village card, wish card, power card | TDD-05 |
| 1.8 | Balance runner with the first automated players | section 4 |

M1 uses one region and up to 4 villages. **Gate:** is it fun? Do testers still choose to play after 20 minutes, on two separate days? If not, change the rules here, while it is cheap.

**State:** all 8 tasks are built. The gate is open: it needs playtests (section 5). Sound was not on this list. It came in M2.

### M2: Living planet

| # | Task | Design |
|---|---|---|
| 2.1 | Full planet generation with climate, rivers and biomes | TDD-02 s2 |
| 2.2 | Free will, personalities and reasons | TDD-02 s8 |
| 2.3 | Pressure, traits, evolution card | TDD-02 s7 |
| 2.4 | Species splitting and extinction | TDD-02 s7 |
| 2.5 | Creature mesh builder and creature builder screen | TDD-03 s5, TDD-05 s2 |
| 2.6 | Codex pages and renaming | TDD-02 s9, TDD-05 |
| 2.7 | Planet powers: volcano, warm or cool. Region power: move a river | TDD-04 s1 |
| 2.8 | Terrain changes that last | TDD-03 s3 |
| 2.9 | First music, voices and sounds, and the Android sound test. Done early, from task 3.7 | TDD-05 s5 |

Task 2.5 comes first, chosen by the design team. It is built except for the home biome, which needs task 2.1.

**Gate:** run 20 worlds. Do they turn out differently, and can you explain why?

### M3: MVP

| # | Task | Design |
|---|---|---|
| 3.1 | Chaos director and 5 events | TDD-04 s3 |
| 3.2 | Inventions and ages 1 to 3 | TDD-04 s4 |
| 3.3 | Remaining MVP powers: rich fields, earthquake, ice age, World Tree | TDD-04 s1 |
| 3.4 | 12 wishes, including spoiled ones | TDD-04 s2 |
| 3.5 | Final art for 3 ages, the creature kit and 12 traits | TDD-03 |
| 3.6 | Weather, seasons, day and night | TDD-03 s4 |
| 3.7 | Music for each age, and sounds for what is new in M3 | TDD-05 s5 |
| 3.8 | Teaching hints and first 15 minutes | TDD-05 s3 |
| 3.9 | Quality levels, text sizes, reduced motion and flashing | TDD-03 s7, TDD-05 s4 |

**Gate:** all P0 requirements pass, including the screenshot test in ART-7.

### M4: Full history

| # | Task | Design |
|---|---|---|
| 4.1 | Ages 4 to 6 with art, sound and inventions | TDD-04 s4 |
| 4.2 | Remaining powers and wonders | TDD-04 s1 |
| 4.3 | 24 traits, 30 wishes, 10 chaos events | TDD-02, TDD-04 |
| 4.4 | Conflicting wishes, scuffles and feuds | TDD-04 s2 |
| 4.5 | Seed ship ending and new world with a carried trait | TDD-04 s4 |
| 4.6 | Several worlds, shared codex, family tree and hints | TDD-01 s6, TDD-05 |

**Gate:** one complete game of 15 hours or more on a real device, with no broken save.

### M5: Version 1.0

| # | Task | Design |
|---|---|---|
| 5.1 | Balance pass using the runner and playtests | section 4 |
| 5.2 | Battery, heat and size | TDD-01 s7, TDD-03 s7 |
| 5.3 | Full accessibility check | TDD-05 s4 |
| 5.4 | Optional store release | section 6 |

## 3. Automated tests

| Kind | What | When |
|---|---|---|
| Unit | Rules, formulas, tile neighbors, save upgrades | Every pull request |
| Data | The `data` crate loads and checks all JSON | Every pull request |
| Pictures | `preview --check` draws 7 fixed scenes and compares them with the approved ones in `crates/game/pictures`. It fails when more than 1% of a picture changed | Every pull request |
| World | 10 worlds for 500 years, checking that nothing breaks | Every pull request |
| Balance | 100 worlds for each automated player | Nightly, or before a milestone |
| Device | Frame time, memory, start time, zoom | Each milestone, on both devices |
| Release | Permissions, target version, 16 KB pages, size | Each release build |

Unit and world tests run with `cargo test`. None of them need graphics, except the picture tests.

**Coverage:** tests must reach at least 90% of the lines of code, in `sim` and `game` together. GitHub fails a pull request below that. Test files and the two small start programs in `src/bin` are not counted. Code that runs only on Android is not part of this number, so it still needs a check on a real phone.

**Save safety test:** force-stop the app at random moments 50 times. Each time, the world must load and be no more than 60 seconds old.

## 4. Balance runner

The `runner` crate runs the simulation with no graphics, many worlds at once, and writes a CSV file.

| Automated player | Behavior | Expected result |
|---|---|---|
| Balanced | Grants urgent wishes, spaces out gifts | Reaches each age within 25% of the target length |
| Grant everything | Grants every wish at once | Grit falls below 25. Takes at least 2 times as long to reach Farming |
| Wonder spammer | Saves only for wonders, from the Farming age on | Takes at least 2 times as long to reach the Metal age |
| Do nothing | Never acts | Takes at least 1.5 times as long to reach Farming |
| Only disasters | Never gives | Low population, takes at least 1.5 times as long to reach Farming |
| Random | Any allowed action | Never crashes, never loses the last village |

These results are the pass mark for tuning. A smaller, slightly looser version of this table runs with every `cargo test`.

**M1 results** (32 worlds of 500 years, Stone age only, with 6 wishes and 5 powers):

| Automated player | Median year of the Farming age | Compared with balanced |
|---|---|---|
| Balanced | 187 | |
| Grant everything | 400 | 2.1 times as long |
| Do nothing | 281 | 1.5 times |
| Only disasters | 315 | 1.7 times |
| Random | 239 | 1.3 times |

The numbers show that restraint wins. They cannot show whether it is fun. Run it with `cargo run --release -p runner -- 100 600 results.csv`.

**CSV columns:** seed, player, year, age, population, villages, species, belief, average grit, average wellbeing, average awe, wishes granted, wishes ignored, chaos events.

## 5. Playtests

For each milestone, two or three people play for 20 minutes while you watch quietly. Then ask:

1. What were you trying to do?
2. What made belief go up or down?
3. Was there a time you chose not to help? Why?
4. What would you tell a friend about?

Write down where they got stuck and what made them laugh.

## 6. Release options

| Option | What it takes |
|---|---|
| **Your own devices** | USB install through ADB. No accounts |
| **Friends and family** | Google's free limited account, up to [50 devices](https://developer.android.com/developer-verification/guides/faq) |
| **Google Play** | A developer account with a $25 fee and identity check, held by an adult. A new personal account also needs a [closed test with 12 people for 14 days in a row](https://support.google.com/googleplay/android-developer/answer/14151465?hl=en). Also a privacy policy, a content rating and the [Families policy](https://support.google.com/googleplay/android-developer/answer/9893335?hl=en) |

Google's rules change often, so check them again at the start of M5.

## 7. First steps

1. You: approve these documents, and say which phone and tablet you have.
2. You: create or choose a GitHub repository for the code.
3. Design team: draw 3 creatures and 1 house for the art guide.
4. Claude: tasks 0.1 and 0.2.
