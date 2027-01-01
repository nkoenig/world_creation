# TDD-03: Planet, zoom and graphics

**Status:** 1.0, 2026-12-29. The style is approved. The exact target device is still open (Q1 in the [PRD](PRD.md)).
**Covers:** the seamless zoom, terrain, water, weather, creatures, buildings and the art process.
**Depends on:** [TDD-01](TDD-01-architecture.md), [TDD-02](TDD-02-simulation.md).

This is the riskiest part of the game, so milestone M0 builds it first.

## 1. The main idea: one small planet

We do not switch between a globe scene, a map scene and a village scene. There is one planet, and houses really stand on it. This works because the planet is toy-sized.

| Measure | Value |
|---|---|
| Planet radius | 1,000 units |
| Distance between tile centers | about 38 units |
| House | about 2 units wide |
| Creature | about 0.8 units tall |
| Tallest mountain | 60 units |

At this size normal single-precision numbers are accurate to well under a thousandth of a unit, so we need no special large-world handling. Houses are far too big compared with the planet, and that is the toy diorama look we want.

## 2. Camera and zoom levels

The camera orbits the planet. Its height above the ground runs on a logarithmic scale so that every pinch feels the same.

| Level | Height above ground | What you see | Powers |
|---|---|---|---|
| Planet | 500 to 2,600 | Whole globe, clouds, city lights, marks | Planet |
| Region | 60 to 500 | Coasts, rivers, villages as clusters | Region and wonders |
| Village | 8 to 60 | Houses, fields, creatures | Village |

- The camera looks straight down from space and tilts to about 50 degrees near the ground.
- The level changes 15% past each border, so the power bar does not flicker.
- One finger pans or spins, two fingers zoom and rotate, a tap selects and a double tap zooms in.
- Tapping a mark flies the camera there in at most 1.5 seconds, in an arc. The previous view is kept for the Back button.
- The near clipping distance follows the camera height. Bevy uses a reversed depth buffer with no far limit, which keeps distant terrain steady.

## 3. Terrain

The icosahedron has 20 triangular faces. Each face is the root of a tree of triangular chunks.

| Detail level | Chunk edge | Point spacing | Used at |
|---|---|---|---|
| 0 | about 1,050 units | about 33 units, one point per tile | Planet |
| 1 to 2 | 525 to 263 | 16 to 8 units | High region |
| 3 to 4 | 131 to 66 | 4 to 2 units | Region |
| 5 | about 33 units | about 1 unit | Village |

- Every chunk is a triangle with 32 segments per edge, which is 1,024 triangles.
- Level 0 points sit exactly on the tile centers. Finer levels blend tile heights and add seeded noise.
- A skirt around each chunk hides cracks. Cross-fading between levels is not in M0, so detail can pop in.
- Chunks are built on worker threads. At most 2 finished chunks are uploaded per frame, and up to 220 are kept in memory.
- A chunk splits when the camera is closer than 1.25 of its edge lengths. A sixth level, with points half a unit apart, is used close to the ground.
- Trees are planted by the chunk builder on fixed grid points, so each tree stays put at every detail level.
- `TilesChanged` rebuilds only the chunks that touch those tiles. Height changes are animated over 1 to 3 seconds in the shader.

**Ground look:** a custom Bevy material blends biome colors, painted detail textures, slope rock, snow, ash and wetness. Tile data goes to the shader as textures, so a color change needs no mesh rebuild.

## 4. Water, sky and weather

| Element | Method |
|---|---|
| Ocean | A second sphere with moving waves, depth color, and foam where it meets land |
| Rivers | Ribbon meshes along the `downhill` path, with flowing texture |
| Air around the planet | A shell with a soft rim glow. Distance fog near the ground |
| Clouds | A cloud shell from space, puffy clouds at region level, and moving cloud shadows in the ground shader |
| Rain, snow, ash | Instanced flat shapes moved by a vertex shader, in a box around the camera, only where it is falling |
| Lightning | A flash mesh and a brief light. Limited to 2 flashes a second, off with reduced flashing |
| Day and night | One sun. Windows and fires glow through glowing materials, not real lights |

**Lights:** one sun with shadows, on at village and low region level only. While shadows can be seen, the sun stands still: turning it with the camera made every shadow flicker. It catches up when the player has moved about 150 units away. At most 4 small extra lights on screen, such as campfires.

**No screen-space ambient occlusion.** Effects that process the whole screen are costly on phones. Soft contact shading is painted into vertex colors and drawn as a dark blob under each creature and house.

## 5. Creatures

Up to 120 creatures are on screen at village level. Giving each one its own skeleton would be expensive, so we use one draw call per species.

1. When a species appears, build one mesh from its parts: body, head, limbs, tail, cover and extras. Mark each point with what it belongs to and how it bends.
2. Each creature is a Bevy entity sharing that mesh and one custom material. Bevy groups entities with the same mesh and material into instanced draws. A vertex shader animates walking, hopping, sleeping, working, cheering and scuffling.
3. A `MeshTag` number on each creature holds its animation and phase. When we need more than fits in it, such as colors, it will point to a row in a small data table.

Instancing only works while the mesh and material are the same, so every per-creature difference must go through the data table. M0 checks that 120 creatures of one species really become a handful of draws on your device, because Bevy uses a different method on graphics chips with fewer features.

**Limits:** 1,500 triangles per creature up close and 300 farther away. The creature builder draws the same shape with rounder balls, and the codex will too. It moves with the same shader, so it needs no skeleton.

**Built so far:** `creature_kit.rs` makes a mesh from a `Species` (`crates/sim/src/species.rs`): 3 bodies, 4 heads, 4 leg sets, 4 tails and 5 patterns, all placeholder shapes. Each point stores its part number and the point it turns around, so one shader moves every body plan. Tests check all 960 combinations. The far version has up to 400 triangles for now. Trait parts are still to come.

**Creature kit for the MVP:** 3 body plans (two legs, four legs, slider), 4 heads, 4 leg sets, 4 tails, 5 patterns, plus one part for each trait.

**What the actors do:** each actor picks a task that matches its village's real state: farming if food is low, lounging if spoiled, repairing after a quake. Actors walk on a small path grid around the village. They have no effect on the simulation.

## 6. Buildings and plants

- A village is laid out from its seed, tile and population, so it looks the same each time you return.
- Buildings come from a kit: base, walls, roof, door and extras, with a set for each age. Each age needs 6 buildings, one landmark and 6 props.
- State shows on the building: burned, flooded, shabby when spoiled, festival flags.
- Trees, rocks and crops are merged into one mesh per chunk. Buildings are instanced. Both have 3 detail levels. The farthest level is a flat picture.
- From planet view, villages become glowing dots and a simple shape for their age.

## 7. Graphics budgets

Targets for the target device, to be measured in M0.

| Item | Budget |
|---|---|
| Resolution | 3D at 80% of screen size, interface at full size |
| Triangles on screen | 400,000 |
| Draw calls | 250 |
| Shadow map | 2048, one split at village level |
| Antialiasing | FXAA on Medium, 4x MSAA on High. M0 measures both |
| Texture memory | 350 MB, ASTC compressed in KTX2 files |
| Particles | 3,000 |

**Quality levels**

| Setting | Low | Medium (target) | High |
|---|---|---|---|
| 3D resolution | 65% | 80% | 100% |
| Creatures on screen | 60 | 120 | 200 |
| Shadows | Blobs only | Sun | Sun, larger map |
| Cloud shadows | Off | On | On |
| Frame rate | 30 | 30 | 60 |

The game picks a level at first start with a 5-second test hidden behind the title screen. If the frame time stays over budget or the device reports heat, it lowers resolution first, then creatures.

## 8. Art direction

**Style:** a handmade diorama, approved on 2026-12-29.

**Prototype images** (rendered in Bevy 0.20.1 on a computer, not on a phone):

| Image | Shows |
|---|---|
| [Planet](images/look-1-planet.png) | The globe, clouds and wish stars |
| [Region](images/look-2-region.png) | Coast, river, mountains and villages |
| [Village](images/look-3-village-day.png) | Houses, creatures, a bridge and a wish |
| [Village at dusk](images/look-4-village-dusk.png) | The same place with evening light |
| [Evolution](images/look-5-evolution.png) | One creature with five different traits |

They use no screen-space ambient occlusion and no textures, so M3 art should look richer. They do use 4x MSAA and larger shadow maps than the phone budget allows, and they were not held to its triangle limit. Frame rate on a phone is unknown until M0.

The style in words: Rounded shapes, soft bevels, painted color with little texture noise, warm light, and creatures with big readable shapes.

**How it goes beyond Stardew Valley:** Stardew Valley uses 2D pixel art with a fixed view. We add real depth, moving light and shadow, smooth animation, weather and free zoom. ART-7 in the PRD is the final test.

**Art guide:** [ART.md](ART.md) has the 32-color palette, the creature parts, the house rules and 5 "never do this" examples. Its creatures are placeholders until the design team's drawings arrive. Houses for later ages are added with each age.

**Process**

1. The design team sketches on paper or a tablet and sends a photo.
2. Claude builds the model in code or with Blender scripts, using the kit's sizes and attachment points.
3. Export as glTF. Names follow `type_name_variant`, for example `head_round_a`.
4. A checking tool in the build tests triangle count, attachment points and palette.
5. The `preview` tool renders it at phone size at all three zoom levels, for the design team to review.

**Placeholder art:** use free CC0 packs until M3. Record the source and license of every asset in `LICENSES.md`.

## 9. M0 test plan

Build a planet with real terrain, water, one sun and one village with 120 creatures and 30 houses.

| Check | Pass |
|---|---|
| Zoom from space to a house and back, 20 times | No loading pause, no frame longer than 100 ms |
| Stay at each zoom level for 2 minutes | At least 30 fps for 95% of frames |
| 20 minutes at village level | Still at least 30 fps after it warms up |
| Memory | Under 1.2 GB |
| Look | The design team likes it more than Stardew Valley |

**If it fails**, try these in order:

1. Lower resolution and creature count.
2. Turn off MSAA and Bevy's multi-threaded rendering, which others report as slow or uneven on Android.
3. Hide a detail switch behind a cloud layer when crossing from planet to region.
4. Keep the `sim` library and move the drawing layer to Godot.

## 10. Requirements covered

ZOM-1, ZOM-2, ZOM-3, ZOM-4, ZOM-5, WLD-7, GRT-4, LOS-2, SAF-3, ART-1, ART-2, ART-3, ART-4, ART-5, ART-6, ART-7, PRF-1, PRF-4.
