#!/usr/bin/env bash
# Every check of the repository, in gate order. Each cargo step is `--locked`: a lock that does
# not match Cargo.toml is a failure, never an update.
set -euo pipefail
cd "$(dirname "$0")/.."

gate() {
    echo "==> $*"
    "$@"
}

for check in scripts/check-*.sh; do
    gate "$check"
done
gate cargo fmt --check
gate cargo clippy --locked --workspace --all-targets -- -D warnings
# X-Plane's plugin is empty without its feature, and is only for Windows.
gate cargo check --locked -p sim3x-xplane-plugin --features plugin --target x86_64-pc-windows-msvc
# The textures that are shared with it are for Windows too, and empty elsewhere.
gate cargo check --locked -p sim-glass-shared --target x86_64-pc-windows-msvc
gate cargo test --locked --workspace --all-targets
# The avionics, their lines to other units, their sound, the units beside the display and what these share must stay fit for a computer without an operating system.
gate cargo check --locked -p sim3x-avionics -p sim3x-lines -p sim3x-navigator -p sim3x-second-radio -p sim3x-sound -p sim3x-stack -p sim3x-standby -p sim3x-transponder -p sim3x-tuning -p sim3x-units --target thumbv7em-none-eabihf
RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" gate cargo doc --locked --workspace --no-deps
gate cargo build --locked --release --workspace
