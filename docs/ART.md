# Art guide

One page that keeps the whole game in one style. The style is a handmade toy diorama: rounded shapes, painted color, warm light.

**The creatures are placeholders.** They will be replaced by the design team's own drawings. The kit behind them stays, so new parts drop in without changing the rest of the game.

## Palette

Creatures use only these 32 colors, and a test checks it. Land, water and buildings may blend neighboring colors, and move fully onto the palette with the final art in M3.

| Group | Colors |
|---|---|
| Light and dark | `#ffffff` `#f2fffb` `#f6ecc8` `#f0e6d8` `#2a2238` `#5a3a48` `#7a5238` `#8a5a3c` |
| Warm | `#f28c5a` `#ff8a2a` `#ffc23a` `#ffc860` `#ffd84f` `#d9704a` `#8a3a48` `#b8586a` |
| Pink and purple | `#ff9aa0` `#ff7fa0` `#ffc4d4` `#d8688c` `#b58cff` |
| Green | `#8ecb4e` `#5da23f` `#2f7d3c` `#1f5f4a` `#8fa57a` |
| Blue | `#54b8b0` `#4fd0c8` `#1c86bd` `#14559c` |
| Stone and sand | `#9a8576` `#e3c48c` |

## Creatures

![Placeholder creatures](images/creature-kit.png)

A creature is one choice from each list. All 960 combinations are tested for size, balance and triangle count.

| Part | Choices |
|---|---|
| Body | Two legs, four legs, slider |
| Head | Long ears, snout, horns, beak |
| Legs | Paws, hooves, webbed, stilts |
| Tail | Beads, plume, stub, spikes |
| Pattern | Belly, plain, stripes, spots, socks |

- The head is about a third of the height. Eyes are large, dark and low on the face.
- A creature is about 1 unit tall. Its feet touch zero and it faces +Z.
- Three colors each: skin, belly and accent. The accent goes on the hands, feet and tail tip.
- Squint at it from arm's length. If you can't tell two species apart by outline alone, change the outline, not the color.

**To replace a part:** change its function in `crates/game/src/creature_kit.rs`, run `cargo test -p world_creation`, then `cargo run --bin preview -- creatures play-paint` to see it.

**To add a part:** add it at the end of its list in `crates/sim/src/species.rs`, because saved worlds store the position. Then draw it in `creature_kit.rs` and name its button in `hud/build.rs`.

## Houses

Round walls, a big soft roof and a small door. The roof is at least half the height, so a village reads as dots of color from far away. Windows glow. Only the first age has a house so far. Each new age keeps the big roof and changes the material: straw, then tile, brick, metal, glass and light.

## Never do this

1. Black outlines or pure black shadows. Shade with a darker, bluer version of the same color.
2. Photo textures or fine noise. Detail comes from shape.
3. Sharp teeth, blood or bones. Danger shows in posture and weather.
4. Thin parts that vanish at 1 cm tall.
5. Parts from a different art pack. Everything goes through this guide first.
