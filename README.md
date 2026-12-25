# Sim3X

A simulated integrated flight deck in Rust, for the Cessna 172S N642SP of
[Simulate](https://github.com/SokolySystems/Simulate), for FlightGear, and for an iPad or an iPhone
beside them.

**In development, and for simulation only.** It is not approved for flight, navigation or training credit,
and must not be used for them. Functions are missing or may be wrong, and anything can still change.

| Path | What it is |
|---|---|
| `crates/sim3x-avionics` | The avionics of Sim3X: flight plan, navigation, autopilot, engine monitor, hazards and alerts, without a display, a clock or an operating system |
| `crates/sim3x` | The pages and touch controls of its 10.6-inch display, drawn from a copy of the avionics |
| `crates/sim3x-sound` | The voices and tones, worked out without a recording |
| `crates/sim-glass` | Touch display units: lettering, widgets, gestures and map windows, drawn as Indicate scenes |
| `adapters/sim-glass-view`, `sim-glass-maps`, `sim-glass-link` | A display unit's frame on the GPU, its maps by the map engine, and its panel on other devices |
| `adapters/sim3x-navdata` | The navigation database: FAA waypoints, procedures, airspaces, obstacles, terrain and magnetic variation |
| `adapters/sim3x-aircraft`, `sim3x-flightgear` | The avionics in an aircraft of Simulate, and in one that FlightGear flies |
| `adapters/sim3x-simulate` | The deck as avionics that Simulate installs: chosen by the livery, with its panel, its memory and its link to other devices |
| `adapters/sim3x-panel`, `sim3x-speaker` | Display, bezel and mode controller for a window, and their sound |
| `apps/simulate-sim3x` | Simulate, for desktop and the browser, with the decks of this repository in its aircraft |
| `apps/sim3x-display` | The panel on a tablet or a screen of its own; `ios/install-device.sh` puts it on an iPad or an iPhone |
| `apps/sim3x-flightgear` | Runs the avionics beside FlightGear |

`cargo run -p simulate-sim3x` flies N642SP with the deck; the tail N172SP keeps its dials.
`cargo run -p sim3x-display` flies a demonstration. Every crate of Simulate is taken at one revision, named
in `Cargo.toml`; to build against a checkout beside this one, patch it in an ignored `.cargo/config.toml`.
`scripts/ci.sh` runs every check.

On Linux `simulate-sim3x` and `sim3x-display` are heard only when built with `--features linux-sound`,
which needs the headers of the ALSA library (`libasound2-dev`).

## Options of `simulate-sim3x`

It takes every option of Simulate, and these:

| Option or variable | Value | Meaning |
|---|---|---|
| `SIMULATE_GLASS_LINK` | `IP:port` / `off` (default `0.0.0.0:46420`) | Where `sim3x-display` on other devices reaches the panel while N642SP is flown; every device that does can see and work it. `off` or `--no-panel-bridge` keeps it to its window |
| `SIMULATE_GLASS_SOUND` | percentage / `off` (default `100`) | How loud its voices and tones are |
| `SIMULATE_PANEL_DIR` | folder / `off` (default `~/Library/Application Support/Simulate/glass-panel`) | Its memory, and under `card/` the flight plans to import, the checklists (`*.ace`), data logs and pictures of the screen; `off` keeps nothing |
| `SIMULATE_NAVDATA_DIR` | folders separated by `:` | Searched first for navigation data (`*.bin`) and charts (`*.pmtiles`), before `~/Library/Application Support/Simulate/navdata` and the cycle in force under `~/Flightbag`; of the navigation data of one cycle of one authority the last correction that is not damaged is taken, and the charts are taken from the first folder that has them |
| `--fault` | `NAME[@SECONDS]` | Something aboard that fails, at once or so many seconds after the deck comes on in a flight; may be given again for more. `--fault` alone lists the names |

## Sound of `sim3x-display`

`SIM3X_DISPLAY_SOUND` says when it is heard: `on` or a percentage for always, `off` for never. Without it
the display is heard only while it flies its demonstration, as the simulator speaks for the panel it shows.

## Beside FlightGear

The program runs the avionics and draws nothing; `sim3x-display` shows and works them.

1. `cargo run -p sim3x-flightgear-host -- --write-protocol <FOLDER>` writes the protocol files that
   FlightGear reads and logs the command that starts it with them.
2. `cargo run -p sim3x-flightgear-host` waits for FlightGear and for displays.
3. Start FlightGear with that command, and `sim3x-display` on this computer or on a tablet in the same network.

`--help` lists the ports, the folder for the memory and the card, the directories with navigation data and
what can fail. A joystick button works the yoke through the properties `/sim3x/yoke/disconnect` (`1` while
held) and `/sim3x/yoke/trim` (`1` nose up, `-1` nose down, `0` let go).

## Licence

Copyright (C) 2026 Fang Luo. AGPL-3.0-or-later, see [LICENSE](LICENSE). It comes without any warranty.

The lettering is made from the B612 typeface, under the SIL Open Font License 1.1:
[B612-OFL.txt](crates/sim-glass/assets/faces/B612-OFL.txt).
