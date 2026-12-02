#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 1 ]; then
  echo "Usage: $0 <game-slug>" >&2
  exit 1
fi

GAME="$1"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SRC="$ROOT/shared/godot/core"
DST="$ROOT/games/$GAME/addons/lab_kit"

if [ ! -f "$ROOT/games/$GAME/project.godot" ]; then
  echo "Game '$GAME' not found under games/$GAME." >&2
  exit 1
fi

mkdir -p "$DST"
cp "$SRC"/*.gd "$DST/"
echo "Synced shared/godot/core/*.gd -> games/$GAME/addons/lab_kit/"
