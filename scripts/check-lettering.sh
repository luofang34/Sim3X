#!/usr/bin/env bash
# The display and its maps letter only with the heights of one table (`lettering.rs` of `sim-glass`):
# a number in place of a height is a second table. `waiting` names the files that still have
# such numbers. A file that has none any more must come off the list, so it only gets shorter.
# Usage: scripts/check-lettering.sh [folder of sources]
set -euo pipefail
export LC_ALL=C

scripts="$(cd "$(dirname "$0")" && pwd)"
waiting="${LETTERING_WAITING-$(sed -n '/^# waiting:$/,$s/^#   //p' "$scripts/check-lettering.sh")}"
cd "${1:-$scripts/../crates}"
if [ "$#" -gt 0 ]; then folders=(.); else folders=(sim3x/src/unit sim3x-chart/src); fi

# Finding nothing is no failure, not being able to look is one.
none() { [ "$1" -eq 1 ]; }
numbered="$({ grep -rlE '\b(flight|outside|unboxed|bold|plain|narrow|sized)\([0-9]' --include='*.rs' "${folders[@]}" || none $?; } |
    sed 's|^\./||' | { grep -vE '(^|/)tests(\.rs|/)' || none $?; } | sort)"

failures=0
while IFS= read -r file; do
    echo "check-lettering: $file letters with a height that is not in the table" >&2
    failures=$((failures + 1))
done < <(comm -23 <(printf '%s\n' "$numbered") <(sort <<<"$waiting") | sed '/^$/d')
while IFS= read -r file; do
    echo "check-lettering: $file keeps to the table: take it off the list" >&2
    failures=$((failures + 1))
done < <(comm -13 <(printf '%s\n' "$numbered") <(sort <<<"$waiting") | sed '/^$/d')

[ "$failures" -eq 0 ] || exit 1
echo "check-lettering: ok"
exit 0
# waiting:
