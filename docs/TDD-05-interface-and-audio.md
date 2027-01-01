# TDD-05: Interface and audio

**Status:** 1.0, 2026-12-29.
**Covers:** screens, touch controls, teaching, accessibility and sound.
**Depends on:** [TDD-01](TDD-01-architecture.md) for events, [TDD-03](TDD-03-planet-and-graphics.md) for camera gestures.

## 1. Main screen

```
+----------------------------------------------------------------+
| (Belief 64/100)  Stone Age, year 82          [pause][1x][2x] = |
|                                                                |
|                                                     (wish 1)   |
|                    the world                        (wish 2)   |
|                                                     (wish 3)   |
|  [Back]                                                        |
|            [power][power][power][power][power] >     [Codex]   |
+----------------------------------------------------------------+
```

- **Belief** is a glowing jar at top left. Tapping it shows one sentence and an arrow, from the latest reason keys.
- **Grit** belongs to villages, so it appears on the village card and as the creatures' behavior. At region level each village has a small icon: a flexed arm, a neutral face or a pillow.
- **Wishes** are up to 3 bubbles on the right, and matching marks on the world. The bubble's edge shows the time left.
- **Power bar** shows the current level's powers. It holds 5, and the rest are one swipe away. Locked powers are not shown.
- **Warnings** are an icon and a sound at the screen edge, pointing toward the trouble.

| Layout | Phone | Tablet (short side 600 dp or more) |
|---|---|---|
| Village and wish cards | Slide up over the lower third | Stay open in a side panel |
| Power names | Icon only, name while held | Icon and name |
| Codex | One page at a time | List and page side by side |

Layouts respect camera cutouts and gesture bars. Bevy has [no built-in support for this yet](https://github.com/bevyengine/bevy/issues/23003), so we read the sizes from Android ourselves. All buttons are at least 48 dp with 8 dp between them.

The interface uses Bevy's own UI. Typing a species name needs Android's keyboard, which is a known weak spot, so test it early in M2. The fallback is a name picker made of syllables.

### What M1 has

The first playable version is simpler, to find out whether the game is fun before it is finished.

| Part | In M1 |
|---|---|
| Belief | A bar with a number. Tap it for the reason, the income and the year |
| Time | Pause, 1x or 2x, and a menu |
| Wishes | A bubble for each, with the time left as a bar, and a gold star over the village |
| Power bar | Only the powers of the current level, with their cost, and a button to go closer or farther |
| Power card | Good and bad side by side in words. A ring of lights shows where it will land, and the world can be moved under it |
| Village card | Grit, mood and food as bars, what they are doing and the two main reasons |
| Region level | The name of each village with "Soft", "Tough", "Very tough" or "Spoiled" |
| News | Short messages at the top, at most 3 at a time. Close to one village, small news of the others is left out |
| Welcome | One card in a new world: they live their own lives, messages tell what they do, a star is a wish |
| Finding | "Go to the valley" shows the oldest village, wherever it lives now. If no village is in view, a "Find a village" button flies to the nearest |
| Moving | The camera goes along when a village moves while the player watches it |
| Menu | Camera shortcuts, graphics quality, speed test, new world |

Buttons use words. Icons, hints, tablet layout, text sizes and sound come later. Each part of the screen is a description that the game compares with the last one, so it is built again only when something in it changes (`crates/game/src/hud`).

## 2. Screens

| Screen | Contents |
|---|---|
| Title | Continue, Worlds, Codex, Settings. The last world turns in the background |
| Creature builder | Turning model, part choices, colors, home biome, a "Surprise me" button |
| World | The main screen above |
| Village card | Name, species, mood, grit, what they are doing and why |
| Power card | Cost, area, good icon, risky icon, hold or tap to confirm |
| Evolution card | Two traits with pictures, a likelihood bar and a nudge button |
| Codex | Species pages, and later the family tree |
| Settings | Sound, text size, reduced motion, reduced flashing, quality, 30 or 60 fps |

### The creature builder now

- It opens by itself when there is no world yet, and from Menu, New world. The world stands still meanwhile. The old world is lost only after a second yes, and Back returns to it.
- The creature stands on the meadow of the real planet, with the first village behind it, at 2.3 times its real size. A finger turns it. The Tail tab shows it from behind. It cheers after every change.
- Five tabs for parts and three for colors. There are 16 colors, all from the palette in [ART.md](ART.md). A tab says so when its choices would change nothing, such as legs on a slider.
- "Surprise me" always gives a new outline, and colors that can be told apart.
- The parts change only how the creature looks. Traits that do something come with evolution.
- Still missing: the home biome, which needs the planet of task 2.1, and a name for the species, which comes with the codex.

The evolution card does not stop time or cover the world. If the player does nothing, evolution goes ahead by itself.

**Leaving the game:** the Android Back gesture closes the top card, then pauses, then asks to exit.

## 3. Teaching

There are no tutorial screens. A small set of one-time hints reacts to what happens.

| Hint | Appears when | Goes away when |
|---|---|---|
| "Pinch to look closer" | World begins | The player zooms |
| "They made a wish. Tap it" | First wish | The card opens |
| "Powers use belief" | First power card | The power is used |
| "Maybe they can fix this one" | Second wish, chosen to be easy to solve alone | The wish closes |
| "Too many gifts make them lazy" | Any village first drops below 45 grit | Tapped |
| "Trouble is coming" | First chaos warning | The player looks at the place |

Hints are at most 8 words. Only one shows at a time. They can be turned off or reset in Settings.

The first two wishes in a new world are guided. The start location is chosen so that their causes are real, which keeps WSH-1 true.

## 4. Accessibility

- Text sizes: 100%, 130% and 160%. Every card must work at 160% on a phone.
- Each state has a shape as well as a color. Check with a color-blindness filter in each milestone.
- Reduced motion replaces camera flights with a short fade and turns off screen shake.
- Reduced flashing replaces lightning flashes with a glow.
- Every sound that carries information also has a visual sign.
- Buttons have labels for Android's screen reader. Bevy labels its interface through AccessKit, but we have not confirmed that this reaches Android's screen reader. Test it in M2.
- All text is in one translation file, even though 1.0 is English only.

## 5. Audio

| Layer | Design |
|---|---|
| Music | One theme per age in 3 layers: calm, busy, danger. Layers fade with the state of the region in view |
| Place | Wind from space, then sea, birds and rivers, then village chatter as you zoom in |
| Voices | Short made-up syllables. Pitch follows creature size |
| Powers | A signature sound for each power |
| Meters | A soft chime for belief gained, a yawn for a spoiled village |

- Formats: Ogg Vorbis for music and places, WAV for short effects. The budget is 80 MB.
- At most 24 sounds at once, with warnings always heard.
- Audio stops at once when the app is paused, and respects Android audio focus. Developers report trouble with Bevy's built-in audio on Android, so test it at the start of M2. M1 is silent. If it fails, swap in another Rust audio library behind the same interface.

## 6. Requirements covered

BEL-6, GRT-4, FRW-4, FRW-5, EVO-1, EVO-4, CDX-1, CDX-2, CDX-3, CDX-4, CDX-5, WSH-6, UIX-1, UIX-2, UIX-3, UIX-4, UIX-5, UIX-6, SAF-4, ZOM-4.

**SAF-4:** creatures speak of "the Maker", "the sky" and "the big hand". Avoid words, clothing, symbols and buildings taken from real religions. Review all text against this before each milestone.

## 7. Tests

- Screenshots of each screen at 3 sizes (small phone, large phone, tablet) and 3 text sizes, checked for cut-off text.
- An automated tap-through of the first 15 minutes.
- Each milestone: one person who has never seen the game plays for 15 minutes while you watch and say nothing.
