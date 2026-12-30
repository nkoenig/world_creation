# Working on World Creation

- Read `docs/PRD.md` first, then the TDD for the area. The PRD wins if they disagree. Update them when a decision changes.
- `crates/sim` holds the rules of the world. It must never depend on Bevy, clocks, files or global random numbers.
- `crates/game` draws the world and reads touches. Bevy is pinned. Upgrade it only between milestones.
- Never add an Android permission without asking. The game has no internet access and collects nothing.
- This repository is public. Do not write personal details about the design team in it.
- First thing in a new clone: `scripts/setup.sh`. It turns on the commit checks (format, lint, `sim` without Bevy, no signing keys). Never skip them with `--no-verify`.
- Tests must reach at least 90% of the lines of code. `scripts/coverage.sh` runs all tests and checks this, and so does GitHub. If it fails, write tests that check behavior. Never lower the number or leave out more files without asking.
- Test game features by playing them: `crates/game/src/tests.rs` runs the real game without a window and can tap, drag, wait and read the screen.
- Before a pull request: `scripts/coverage.sh`. The commit checks cover the rest.
- When a change is visible, run `cargo run --bin preview` and look at the pictures.
- `cargo run --bin preview -- --check` fails when a picture no longer matches the approved one. If the change is wanted, look at the new pictures, then run it with `--approve` and commit `crates/game/pictures`.
