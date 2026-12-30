#!/bin/sh
# Run once after cloning: turns on the checks in .githooks.
set -e
cd "$(git rev-parse --show-toplevel)"
git config core.hooksPath .githooks
echo "Commit checks are on."
