#!/usr/bin/env bash
# Fails if a workspace member re-pins a [workspace.dependencies] crate by version
# instead of `{ workspace = true }`.
# Past mistake: Dependabot only bumped Cargo.lock while lexer/parser/object kept
# declaring serde 1.0.228, serde_json 1.0.149, and insta 1.46.3.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

mapfile -t shared < <(python3 - <<'PY'
import tomllib, pathlib
data = tomllib.loads(pathlib.Path("Cargo.toml").read_text())
for name in sorted(data.get("workspace", {}).get("dependencies", {})):
    print(name)
PY
)

if ((${#shared[@]} == 0)); then
  echo "error: no [workspace.dependencies] found in Cargo.toml" >&2
  exit 1
fi

status=0
for manifest in */Cargo.toml; do
  for dep in "${shared[@]}"; do
    # Match version-pinned forms: dep = "...", dep = { version = "..." }
    if grep -E "^${dep}[[:space:]]*=[[:space:]]*\"" "$manifest" >/dev/null \
      || grep -E "^${dep}[[:space:]]*=[[:space:]]*\{[^}]*version[[:space:]]*=" "$manifest" >/dev/null; then
      echo "error: ${manifest} pins ${dep} by version; use \`${dep} = { workspace = true }\` instead." >&2
      echo "fix: declare shared versions once under [workspace.dependencies] in the root Cargo.toml." >&2
      status=1
    fi
  done
done

if [[ "$status" -ne 0 ]]; then
  exit 1
fi
echo "ok: member crates use workspace = true for shared deps (${shared[*]})"
