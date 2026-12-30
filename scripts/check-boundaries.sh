#!/usr/bin/env bash
# The avionics stay independent of everything around them: the crates below may build on each
# other and on published libraries, never on the simulator, a window, a GPU, or the second deck,
# whose core comes under another licence. A tree that cannot be read counts as a failure, and so
# does a crate in crates/ without a `check` below: the check says "ok" only of what it has seen.
# Usage: scripts/check-boundaries.sh [repo-root]
set -euo pipefail
cd "${1:-$(dirname "$0")/..}"

outside='^(sim|avionics|glass|flightdeck|navigate|aviate|pilotage|maplibre|wgpu|winit|tokio|fg1000|jsbsim|world|flightbag|indicate)'
failures=0
named=' '
check() {
    local crate="$1" allowed="$2" tree found
    named+="$crate "
    if ! tree="$(cargo tree --locked -p "$crate" -e normal --prefix none --format '{p}')" ||
        ! grep -q "^$crate v" <<<"$tree"; then
        echo "check-boundaries: what $crate depends on cannot be read" >&2
        failures=$((failures + 1))
        return
    fi
    found="$(cut -d' ' -f1 <<<"$tree" | sort -u | { grep -E "$outside" || true; } |
        { grep -vxE "$crate|$allowed" || true; })"
    if [ -n "$found" ]; then
        echo "check-boundaries: $crate depends on" $found >&2
        failures=$((failures + 1))
    fi
}

scenes='indicate-.*'
shared='avionics-(afcs|base|plan|systems|terrain|traffic|weather)'
check sim3x-avionics "sim3x-lines|$shared"
check sim3x-chart "avionics-base|sim-glass|$scenes"
check sim3x-flight-chart "sim3x-avionics|sim3x-chart|sim3x-lines|$shared|sim-glass|$scenes"
check sim3x-lines none
check sim3x-navigator "sim3x-lines|sim3x-tuning"
check sim3x-second-radio "sim3x-lines|sim3x-tuning"
check sim3x-sound "sim3x-avionics|sim3x-lines|$shared"
check sim3x-stack "sim3x-avionics|sim3x-lines|sim3x-navigator|sim3x-second-radio|sim3x-standby|sim3x-transponder|sim3x-tuning|sim3x-units|$shared"
check sim3x-standby "sim3x-lines|sim3x-units|avionics-(base|systems)"
check sim3x-transponder "sim3x-lines|sim3x-units"
check sim3x-tuning sim3x-lines
check sim3x-unit-faces "sim3x-chart|sim3x-lines|sim3x-navigator|sim3x-second-radio|sim3x-standby|sim3x-transponder|sim3x-tuning|sim3x-units|avionics-(base|scales|systems)|glass-instruments|sim-glass|$scenes"
check sim3x-units sim3x-lines
check sim3x "sim3x-avionics|sim3x-chart|sim3x-flight-chart|sim3x-lines|$shared|sim-glass|$scenes"
check sim-air-link none

# Unsafe code is for two crates alone: the plugin that X-Plane loads, and the textures that the
# display shares with it. Every other takes the lints of the workspace, which forbid it. None
# depends on the plugin, and the display alone on the textures.
plugin=sim3x-xplane-plugin
textures=sim-glass-shared
if ! grep -qx 'unsafe_code = "forbid"' Cargo.toml; then
    echo "check-boundaries: the workspace does not forbid unsafe code" >&2
    failures=$((failures + 1))
fi
manifests=0
for manifest in crates/*/Cargo.toml adapters/*/Cargo.toml apps/*/Cargo.toml; do
    [ -f "$manifest" ] || continue
    manifests=$((manifests + 1))
    folder="$(basename "$(dirname "$manifest")")"
    if [[ "$manifest" = crates/* && "$named" != *" $folder "* ]]; then
        echo "check-boundaries: no layer names $manifest: say above what it may depend on" >&2
        failures=$((failures + 1))
    fi
    if [ "$manifest" != "apps/$plugin/Cargo.toml" ] &&
        [ "$manifest" != "adapters/$textures/Cargo.toml" ] &&
        ! awk '/^\[/ { lints = ($0 == "[lints]") } lints && /^workspace = true$/ { found = 1 } END { exit !found }' "$manifest"; then
        echo "check-boundaries: $manifest does not take the lints of the workspace" >&2
        failures=$((failures + 1))
    fi
    if [ "$manifest" != "apps/$plugin/Cargo.toml" ] && grep -q "$plugin" "$manifest"; then
        echo "check-boundaries: $manifest depends on $plugin" >&2
        failures=$((failures + 1))
    fi
    if [ "$manifest" != "adapters/$textures/Cargo.toml" ] &&
        [ "$manifest" != "apps/sim3x-display/Cargo.toml" ] && grep -q "$textures" "$manifest"; then
        echo "check-boundaries: $manifest depends on $textures" >&2
        failures=$((failures + 1))
    fi
done
if [ "$manifests" -eq 0 ]; then
    echo "check-boundaries: there are no crates to read" >&2
    failures=$((failures + 1))
fi
for crate in "$plugin" "$textures"; do
    if grep -q "^$crate\b" Cargo.toml; then
        echo "check-boundaries: $crate is offered to the other crates" >&2
        failures=$((failures + 1))
    fi
done

[ "$failures" -eq 0 ] || exit 1
echo "check-boundaries: ok"
