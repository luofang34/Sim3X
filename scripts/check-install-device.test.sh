#!/usr/bin/env bash
# The display is installed on the first iPad that can be reached, or on the device given:
# never on one that is away, on a simulated one or on another device that is called an iPad.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

fail() {
    echo "check-install-device.test: $1" >&2
    exit 1
}

# Stand-ins for the tools: the list is a file, nothing is built, and what is installed on is
# noted.
mkdir "$root/tools"
cat >"$root/tools/xcrun" <<'TOOL'
#!/usr/bin/env bash
case "$*" in
"devicectl list devices") cat "$LIST" ;;
"devicectl device install app --device "*) echo "$6" >>"$TAKEN" ;;
esac
TOOL
printf '#!/usr/bin/env bash\n' | tee "$root/tools/xcodegen" >"$root/tools/xcodebuild"
chmod +x "$root/tools/"*
export LIST="$root/list" TAKEN="$root/taken"

# Runs the script on the list given on the standard input, and tells the device it took.
taken_of() {
    cat >"$LIST"
    : >"$TAKEN"
    PATH="$root/tools:$PATH" bash "$here/../apps/sim3x-display/ios/install-device.sh" "$@" \
        2>"$root/said" || return
    cat "$TAKEN"
}

away='Old iPad    0000000000000000000000000000000000000001 (UDID)   unavailable          iPad (7th generation) (iPad7,12)   physical'
named='iPad        00000000-0000000000000002 (UDID)                  available (paired)   iPhone 17 Pro (iPhone18,1)         physical'
simulated='iPad Air    00000000-0000-0000-0000-000000000003 (UDID)       available            iPad Air 11-inch (M4) (iPad16,9)   simulated'
near='My iPad     00000000-0000000000000004 (UDID)                  available (paired)   iPad Pro 11-inch (M4) (iPad16,4)   physical'
cable='Desk        00000000-0000000000000005 (UDID)                  connected            iPad Pro 11-inch (M4) (iPad16,4)   physical'
plain='My iPad     host.local   00000000-0000-0000-0000-000000000006   available (paired)   iPad Pro 11-inch (M4) (iPad16,4)'

expect() {
    [ "$2" = "$3" ] || fail "$1: '$2' and not '$3'"
}

expect "the iPad in reach" "$(printf '%s\n' "$away" "$near" "$simulated" | taken_of)" 00000000-0000000000000004
expect "behind all others" "$(printf '%s\n' "$away" "$named" "$simulated" "$near" | taken_of)" 00000000-0000000000000004
expect "the first of two" "$(printf '%s\n' "$cable" "$near" | taken_of)" 00000000-0000000000000005
expect "a list that tells less" "$(printf '%s\n' "$plain" | taken_of)" 00000000-0000-0000-0000-000000000006
expect "the device given" "$(printf '%s\n' "$near" | taken_of given)" given
for none in "" "$away" "$(printf '%s\n' "$away" "$named" "$simulated")"; do
    if printf '%s\n' "$none" | taken_of; then fail "a device is taken from: $none"; fi
    grep -q "No iPad found" "$root/said" || fail "nothing is said of: $none"
done
echo "check-install-device.test: ok"
