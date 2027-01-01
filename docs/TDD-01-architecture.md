# TDD-01: Architecture

**Status:** 1.0, 2026-12-29.
**Covers:** engine choice, code structure, data files, time, saving, Android setup.

## 1. Engine decision

**Choice: Bevy 0.20.1, written in Rust.** The design team asked for Bevy, Claude writes all the code, and the design team reviews results.

**Why it fits this project**

- Everything in Bevy is code and text files. There is no visual editor that a person must click through, so Claude can do all of the work.
- Rust is fast. The simulation can run thousands of years quickly for balancing, and should not need a rewrite for speed.
- The Rust compiler catches many mistakes before the game runs. That matters when one party writes the code and another reviews only the result.
- Bevy is free and open source, under the MIT or Apache 2.0 license.

**What we give up, and what we do about it**

| Risk | Evidence (checked 2026-12-30) | Response |
|---|---|---|
| Android is not Bevy's strongest platform | 46 open issues carry its [Android label](https://github.com/bevyengine/bevy/issues?q=is%3Aissue+is%3Aopen+label%3AO-Android), including crashes on particular graphics chips | M0 runs on your real devices before anything else is built |
| Pixel 10 and 11 graphics driver | Bevy's culling shader [crashes it at startup](https://github.com/bevyengine/bevy/issues/23754). Bevy 0.20.1 avoids the shader on some Pixel 10 models | We switch off the feature that enables that shader on every Android device. After a failed start the game opens in Low quality and shows what went wrong |
| Uneven frames on fast screens | The list below reports this with Bevy's multi-threading on 90 and 120 Hz phones | Bevy runs without multi-threading on Android. Terrain is built on our own threads |
| Pausing and resuming | One developer's [collected list](https://github.com/bevyengine/bevy/issues/26282) reports missing suspend messages, unstable frame timing, and apps closed in the background | Section 4 has our own pause handling, tested in M0 |
| Audio on Android | The same list reports trouble with the built-in audio | We mix sound ourselves and hand it straight to Android (TDD-05 section 5). Not yet heard on a phone |
| Frequent breaking changes | A new version about every 3 to 5 months: 0.18 in January, 0.19 in June and 0.20 in October 2026 | Pin the exact version. Upgrade only between milestones, and only for a reason |
| No visual editor | A planned scene file format is not released yet | In-game debug panels for tuning, and fast preview images for reviews |

**The safety net:** the simulation is a separate Rust library that does not use Bevy. If Bevy fails the M0 test on your devices, we keep that library and replace only the drawing layer. The first alternative would be Godot, which can load Rust libraries.

## 2. Structure

The simulation knows nothing about graphics. This lets us run thousands of world years on a computer without drawing anything.

```
        player input
             |
             v
  +--------------------+   commands    +------------------------+
  |  game (Bevy)       | ------------> |  sim (plain Rust)      |
  |  planet, creatures | <------------ |  data and rules        |
  |  powers, codex     |    events     |  no Bevy, no graphics  |
  +--------------------+               +------------------------+
             |          read-only state            |
             +-------------------------------------+
                                                   |
                                              save / load
```

**Rules**

1. The `sim` crate must not depend on Bevy, clocks, files or global random numbers. The build enforces this.
2. The game changes the world only by sending a command.
3. The simulation reports changes only through events. The game may read state but cannot write it, because it only gets a shared reference.
4. All numbers a designer might tune live in `data/`, not in code.

### Folders

```
Cargo.toml            workspace with one pinned Bevy version
crates/
  sim/                simulation core
    state.rs            all saved state
    world.rs            one world: commands in, ticks, events out
    clock.rs            fixed ticks
    events.rs           commands, refusals, events and reasons
    rules.rs            the shape of the JSON files
    random.rs           named random streams
    land.rs             ground, weather and floods
    life.rs             food, population, wellbeing, belief, grit
    powers.rs           what powers do
    will.rs             village decisions
    wishes.rs           wishes
    later               evolution, chaos, ages, codex, planet generation
  data/               loads and checks the JSON files
  save/               writes worlds to disk, with backups
  sound/              makes every sound and mixes them, with no sound hardware
  game/               Bevy app, as plugins:
                        planet, sky, village, creatures, camera, effects, hud,
                        saving, quality and audio. Later: settings.
                        `valley` runs the simulation and keeps houses in step with it
                      Also the `preview` tool, which renders pictures for reviews
  runner/             headless balance runner
data/                 JSON: ages, traits, powers, wishes, chaos, biomes, balance
assets/               models, textures, sounds, fonts, with LICENSES.md
android/              Gradle project that wraps the game
```

Each part of `game` is a Bevy plugin. Bevy entities exist only for things on screen. World state stays in one `World` value owned by the simulation, held in a Bevy resource.

## 3. Commands and events

```rust
pub enum Command {
    CastPower { power: PowerId, tile: TileId, idea: Option<Action> },
    DismissWish { wish: WishId },
    ReadWish { wish: Option<WishId> },                // its timer stops while the card is open
    NudgeEvolution { species: SpeciesId, trait_id: TraitId },
    RenameSpecies { species: SpeciesId, name: String },
    SetFocus { region: RegionId, zoom: ZoomLevel },   // tells chaos where the player looks
}

impl World {
    pub fn check(&self, command: &Command) -> Result<(), Reason>;
    pub fn tick(&mut self, commands: &[Command]) -> Vec<Event>;
}
```

| Event | Used by |
|---|---|
| `PowerCast`, `PowerEffect` | effects, sound |
| `BeliefChanged`, `GritChanged` (with reasons) | meters and explanations |
| `WishOpened`, `WishClosed` | marks on the map |
| `VillageDecision` (with reasons) | thought bubbles |
| `EvolutionReady`, `SpeciesEvolved`, `SpeciesSplit`, `SpeciesExtinct` | evolution card, codex |
| `ChaosWarning`, `ChaosStruck` | warnings, effects |
| `InventionMade`, `AgeStarted` | celebrations, unlocks |
| `TilesChanged` (list of tile ids) | terrain rebuild |

Every `Reason` has a key such as `belief.up.festival` that points to short text. This covers BEL-6 and FRW-4 without a separate explanation system.

## 4. Time

- The simulation runs in fixed ticks: **4 ticks per second at 1x**, 8 at 2x and 0 when paused.
- **120 ticks = 1 world year**, with four 30-tick seasons. One year is 30 seconds at 1x.
- The view interpolates between ticks, so motion is smooth at any frame rate. Frame time is smoothed before use, because of the timing reports above.
- If a frame is slow, run at most 4 ticks to catch up, then drop the rest. The world slows down instead of freezing.
- Commands sent while paused are checked at once and applied on the next tick.
- Day and night are visual only: one day lasts 120 seconds at 1x and does not affect rules.

**Pausing (WLD-2).** When Android moves the app to the background, the clock stops, sound stops and the game saves. We listen for both Bevy's lifecycle messages and Android's own pause callback, so that missing one is harmless. As a second guard, any gap over 1 second between frames counts as zero time. On return the game opens paused with a "Welcome back" card. Time away is never calculated.

### Randomness

All chance comes from named random streams stored in the save: `worldgen`, `climate`, `free_will`, `powers`, `evolution`, `chaos` and `wishes`. M1 has the four it needs. We use a random generator whose output is fixed by its specification, such as ChaCha8. The same version, seed and commands give the same world on the same machine. Matching results across different devices is not promised, because small floating-point differences can occur.

## 5. Data files

JSON was chosen so that anyone can open a file, change a number and see what happens.

```json
{
  "id": "thick_fur",
  "name": "Thick fur",
  "slot": "cover",
  "pressure": "cold",
  "tier": 1,
  "effects": { "cold_tolerance": 3, "heat_tolerance": -2 },
  "drawback_text": "Gets too hot in summer",
  "codex_hint": "Lives where it never stops snowing",
  "mesh_part": "cover_fur_thick"
}
```

`serde` turns each file into typed Rust data, so a missing or misspelled field stops the build with a clear message. The `data` crate also checks unknown ids, number ranges, that every trait has a drawback and that every boon has a flip side.

Development builds on a computer reload `data/` when a file changes. Release builds include the files inside the app.

## 6. Saving

| Topic | Design |
|---|---|
| Contents | The whole `World`, written with `serde` in a compact binary format and compressed with Zstandard. A header holds the version and checksum |
| Files | `worlds/<id>/world.sav`, `world.bak1`, `world.bak2`, and `meta.json` for the title screen, in the app's private storage |
| Codex | `codex.sav`, shared by all worlds |
| When | Every 45 seconds, after each age change, and when Android pauses the app |
| How | Copy the state, then compress and write on a background thread to a temporary file, check it by reading it back, then rename |
| On pause | Write immediately and wait for it to finish |
| Damage | If the checksum fails, try `bak1`, then `bak2`, and tell the player plainly |
| Upgrades | Keep the old data types for each released version, with one conversion step to the next. Keep a sample save from every released version as a test |

**Expected size:** 10,242 tiles at about 24 bytes is about 250 KB, plus villages and species. Budget 1 MB before compression.

Saving every 45 seconds meets the 60-second limit in PRF-3 with room for a slow write. Settings use the same writer, because Bevy's own settings system is [reported not to work on Android](https://github.com/bevyengine/bevy/issues/25606).

## 7. Performance budgets

These are targets to check in M0, not measurements.

| Item | Budget on the target device |
|---|---|
| Frame time | 33 ms, with a 16 ms option on faster devices |
| Simulation, average per tick | 2 ms |
| Simulation, worst tick | 6 ms |
| State copy for a save | 5 ms |
| Memory | 1.2 GB total |
| Cold start to a playable saved world | 10 s |

Heavy work is spread over time. The climate system updates 1/30 of the tiles each tick, about 342, so every tile is refreshed once a season.

## 8. Android setup

| Setting | Value | Why |
|---|---|---|
| Minimum version | API 31 (Android 12) | Bevy's default Android activity [needs it](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/README.md#old-phones). Devices sold in 2022 normally have it. An older-device option exists if yours needs it |
| Target version | API 36 (Android 16) | [Required by Google Play](https://support.google.com/googleplay/android-developer/answer/11926878?hl=en) for new apps and updates since 2026-08-31 |
| CPU | arm64-v8a | All realistic target devices |
| Graphics | Vulkan | OpenGL is a fallback to test only if a device needs it |
| Memory pages | Native library built for 16 KB pages | Google Play [stops accepting updates without it](https://developer.android.com/16kb-page-size) on 2027-02-01 |
| Permissions | None by default. `VIBRATE` only if we add haptics | SAF-2. The release check fails if `INTERNET` appears |
| Orientation | Landscape, both directions | UIX-1 |
| Package format | APK for your own devices, AAB for Google Play | |
| Tools | Rust, `cargo-ndk`, Android SDK and NDK, Gradle | As in [Bevy's Android guide](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/README.md#android) |

Keep the Bevy feature list small. Turn off everything unused, to cut build time, app size and risk.

**Getting builds onto your devices.** Automated builds on GitHub produce an APK for each milestone. You install it from a computer over USB with ADB. ADB installs [do not need developer verification](https://developer.android.com/developer-verification/guides/faq). To share with other people without Google Play, Google offers a free limited account for up to 50 devices.

**Keys:** test builds are signed with a public key in the repository and use their own app ID, so each one can replace the last. The release signing key and its password stay out of the repository, with two offline copies.

## 9. Requirements covered

WLD-2, WLD-3, WLD-4, WLD-5, SAF-1, SAF-2, PRF-2, PRF-3, PRF-5, PRF-6.

**PRF-6:** 300 MB is split as 60 MB engine and code, 140 MB art, 80 MB audio and 20 MB spare.
