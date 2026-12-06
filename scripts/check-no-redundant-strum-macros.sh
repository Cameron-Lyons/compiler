#!/usr/bin/env bash
# Fails if any crate depends directly on strum_macros while also using strum.
# Past mistake: compiler/Cargo.toml listed both
#   strum = { version = "0.28.0", features = ["derive"] }
#   strum_macros = "0.28.0"
# but all code imports macros via `use strum::...`. The derive feature already
# depends on strum_macros transitively.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
status=0
for manifest in "$root"/Cargo.toml "$root"/*/Cargo.toml; do
  if grep -E '^strum_macros[[:space:]]*=' "$manifest" >/dev/null; then
    echo "error: ${manifest#"$root"/} depends on strum_macros directly." >&2
    echo "fix: depend on \`strum\` with \`features = [\"derive\"]\` and \`use strum::...\`; remove the strum_macros line." >&2
    status=1
  fi
done
if [[ "$status" -ne 0 ]]; then
  exit 1
fi
echo "ok: no direct strum_macros dependency"
