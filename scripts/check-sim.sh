#!/bin/sh
# The rules of the world must work without graphics, so `sim` must never depend on Bevy.
set -e
tree=$(cargo tree -p sim --edges normal --locked)
if echo "$tree" | grep -i bevy; then
    echo "crates/sim must not depend on Bevy" >&2
    exit 1
fi
