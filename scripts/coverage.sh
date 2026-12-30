#!/bin/sh
# Runs every test and fails if they reach less than 90% of the lines of code.
# Used by GitHub too, so the number is the same everywhere. Needs: cargo install cargo-llvm-cov
#
# Left out: test files, and src/bin, which only starts the game and the preview tool.
# To see which lines are missed: scripts/coverage.sh --html, then open target/llvm-cov/html/index.html
set -e
cd "$(git rev-parse --show-toplevel)"
exec cargo llvm-cov --workspace --locked --ignore-filename-regex '/src/bin/|tests\.rs$' --fail-under-lines 90 "$@"
