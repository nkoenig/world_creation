# World Creation: design documents

**Version:** 1.0, approved 2026-12-29

Start with the PRD. It says what we are building and why. The TDDs say how.

| Document | Read it when you want to know |
|---|---|
| [PRD](PRD.md) | What the game is, every requirement, what comes first, and the open questions |
| [TDD-01 Architecture](TDD-01-architecture.md) | Engine choice, code structure, saving, Android setup |
| [TDD-02 Simulation](TDD-02-simulation.md) | How the planet, villages, belief, grit and evolution work |
| [TDD-03 Planet and graphics](TDD-03-planet-and-graphics.md) | How the zoom and the look are made |
| [TDD-04 Gameplay systems](TDD-04-gameplay-systems.md) | Powers, wishes, chaos and ages |
| [TDD-05 Interface and audio](TDD-05-interface-and-audio.md) | Screens, controls, teaching, sound |
| [TDD-06 Build plan](TDD-06-build-plan.md) | Milestones, tasks, testing and release |
| [Art guide](ART.md) | Palette, creature parts, houses and what never to do |

## Rules for these documents

- The PRD wins if a TDD disagrees with it.
- Requirement IDs such as `GRT-2` never change meaning. Retire an old one and add a new one.
- Every PRD requirement is covered by at least one TDD.
- Balance numbers live in `data/` once code exists. The documents record the starting values and the reasons.

## Decisions so far

| Date | Decision | By |
|---|---|---|
| 2026-12-29 | Android phones and tablets. The world only moves while you play. Zoom from planet to houses | Design team |
| 2026-12-29 | Belief as energy, spoiled creatures, struggle drives evolution, boons with flip sides | Design team |
| 2026-12-29 | Villages ask for things, not called prayers. Free will, chaos, powers by zoom level, ages, creature codex | Design team |
| 2026-12-29 | No heroes | Design team |
| 2026-12-29 | Graphics above the level of Stardew Valley. PRD and TDDs as markdown | Design team |
| 2026-12-30 | Stylized 3D, creature builder, death without gore and no game over, "wishes", Belief and Grit meters | Design team |
| 2026-12-30 | Bevy engine. Claude writes all the code, the design team reviews results | Design team |
| 2026-12-30 | Family first with no ads or data collection, mid-range Android, 15 to 20 hour worlds | Design team |
| 2027-01-01 | The creature builder comes first in milestone M2 | Design team |
| Proposed | The six ages, power list, wish list, trait list and all balance numbers | Open for changes |
