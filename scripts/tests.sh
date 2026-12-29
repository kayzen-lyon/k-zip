#!/usr/bin/env bash
# Compile les tests une fois, puis lance les suites indépendantes en même temps.
# Usage : scripts/tests.sh [-p crate]
set -uo pipefail
cd "$(dirname "$0")/.."
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
if ! cargo test --no-run --message-format short "${@:---workspace}" >"$logs/build" 2>&1; then
  grep -E "error|warning: unused" "$logs/build" | head -60
  exit 1
fi
mapfile -t suites < <(sed -nE 's/.*\((.*(deps).*)\)$/\1/p' "$logs/build")
code=0
declare -A pids
for i in "${!suites[@]}"; do
  exe=${suites[$i]//\\//}
  # Quatre suites à la fois : la machine reste utilisable.
  while [ "$(jobs -rp | wc -l)" -ge 4 ]; do wait -n; done
  crate=$(basename "$exe" | sed -E 's/-[0-9a-f]{16}(\.exe)?$//')
  timeout 90 "$exe" -q >"$logs/$i" 2>&1 & pids[$i]=$!
  names[$i]=$crate
done
for i in "${!suites[@]}"; do
  if wait "${pids[$i]}"; then
    echo "ok    ${names[$i]} : $(grep -oE '[0-9]+ passed' "$logs/$i" | head -1)"
  else
    code=1
    echo "ÉCHEC ${names[$i]}"
    grep -vE '^\s*$|^running|stack backtrace|RUST_BACKTRACE' "$logs/$i" | head -80
  fi
done
exit $code
