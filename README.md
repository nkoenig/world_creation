# World Creation

A god game for Android phones and tablets. You guide made-up creatures on a small planet, from the stone age to the stars. Helping them costs belief, and helping too much makes them lazy.

**Status:** milestone M0, a test of seamless zoom from space to a village. There is no game to play yet.

- [What we are building and why](docs/PRD.md)
- [How it is built](docs/README.md)

## Run it on a computer

Install [Rust](https://rustup.rs), then:

```sh
cargo run --release --bin world_creation
```

Drag to move, scroll to zoom, right-drag to turn. On Linux you also need the Wayland and xkbcommon development packages.

| Command | What it does |
|---|---|
| `scripts/setup.sh` | Turns on the checks that run before each commit. Run it once |
| `cargo test --workspace` | Runs all tests |
| `scripts/coverage.sh` | Runs all tests and fails below 90% coverage. Needs `cargo install cargo-llvm-cov` |
| `cargo run --bin preview` | Renders pictures of the game into `preview/` |

## Get it on a phone

Each pull request builds an installable app. Open the run under **Actions**, download `world-creation-apk`, unzip it, and install `world-creation.apk`. It needs Android 12 or later.

Test builds are signed with a public key that is stored in this repository, so only install ones that you got from here.
