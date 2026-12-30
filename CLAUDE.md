# Working on World Creation

- Read `docs/PRD.md` first, then the TDD for the area. The PRD wins if they disagree. Update them when a decision changes.
- `crates/sim` holds the rules of the world. It must never depend on Bevy, clocks, files or global random numbers.
- `crates/game` draws the world and reads touches. Bevy is pinned. Upgrade it only between milestones.
- Never add an Android permission without asking. The game has no internet access and collects nothing.
- This repository is public. Do not write personal details about the design team in it.
- Before a pull request: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- When a change is visible, run `cargo run --bin preview` and look at the pictures.
- `cargo run --bin preview -- --check` fails when a picture no longer matches the approved one. If the change is wanted, look at the new pictures, then run it with `--approve` and commit `crates/game/pictures`.
