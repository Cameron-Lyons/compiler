#!/usr/bin/env bash
# Fails if any insta pending-snapshot files (*.snap.new) are present in the tree.
# Past mistake: commits c37db10 and e95eb38 committed or renamed *.snap.new files
# instead of accepting snapshots into final *.snap names.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
mapfile -t pending < <(find "$root" -type f -name '*.snap.new' ! -path '*/target/*' | sort)
if ((${#pending[@]} > 0)); then
  echo "error: pending insta snapshots must not be committed:" >&2
  printf '  %s\n' "${pending[@]#"$root"/}" >&2
  echo "fix: review and accept with \`cargo insta accept\` (or rename to *.snap), then delete *.snap.new." >&2
  exit 1
fi
echo "ok: no pending *.snap.new snapshots"
