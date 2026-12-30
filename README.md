# Sim3X

A simulated integrated flight deck in Rust, for the Cessna 172S N642SP of
[Simulate](https://github.com/SokolySystems/Simulate), for FlightGear, and for an iPad or an iPhone
beside them.

**In development, and for simulation only.** It is not approved for flight, navigation or training credit,
and must not be used for them. Functions are missing or may be wrong, and anything can still change.

| Path | What it is |
|---|---|
| `crates/sim3x-avionics` | The avionics of Sim3X: flight plan, navigation, engine monitor, hazards and alerts, and what the autopilot of the shared core is given to fly by, without a display, a clock or an operating system |
| `crates/sim3x` | The pages and touch controls of its 10.6-inch display, drawn from a copy of the avionics |
| `crates/sim3x-chart` | What a map shows over its ground, drawn from what the caller lends it: airports, navaids, airspaces, airways, the flight plan, tracks and rings |
| `crates/sim3x-flight-chart` | The flight plan of the avionics, and what their database knows of a point, as such a map draws them |
| `crates/sim3x-lines` | What the display and the units beside it say to each other: names, states and requests as plain values, and as they stand in a file |
| `crates/sim3x-navigator` | The navigator as a unit of its own beside the display: how it starts, its pages, its messages, what the crew sets and how the radios are tuned |
| `crates/sim3x-second-radio` | The second radio beside the display as a unit of its own: keys, knobs, speech, navigation, the search for a frequency, the timer, and what its screen shows as data |
| `crates/sim3x-sound` | The voices and tones, worked out without a recording |
| `crates/sim3x-stack` | The units beside the display in one aircraft: which are built in, their power, the lines between them and the display, and what they keep without power |
| `crates/sim3x-standby` | The standby display with its own sensors and its own battery: attitude, speed, height, and how it starts and goes on without the aircraft's power |
| `crates/sim3x-transponder` | The transponder as a unit of its own beside the display: keys, code, modes and what it sends |
| `crates/sim3x-tuning` | What the radios of several units have in common: steps through the channels, held keys, talk keys and the names of stations by their Morse code |
| `crates/sim3x-unit-faces` | What the screens of those units look like, and where a finger meets them |
| `crates/sim3x-units` | What every unit beside the display is built on: supply, start and failure, lines and keys |
| `adapters/sim-air-link` | The way of the simulated air from a plugin inside a simulator to a program beside it; it knows no deck |
| `adapters/sim-glass-heights` | Terrain heights around the aircraft from public elevation tiles, for a simulator that does not tell its own: fetched on a thread, kept on disk; it knows no deck |
| `adapters/sim-glass-shared` | Textures that another program on the same computer can open, on Windows; with unsafe code, and only `sim3x-display` may depend on it. No other crate but the plugin for X-Plane has any |
| `adapters/sim3x-navdata` | The navigation database: FAA waypoints, procedures, airspaces, obstacles, terrain and magnetic variation |
| `adapters/sim3x-aircraft`, `sim3x-flightgear`, `sim3x-xplane` | The avionics in an aircraft of Simulate, and in one that FlightGear or X-Plane flies |
| `adapters/sim3x-msfs` | SimConnect's messages without its library, and the avionics in an aircraft that Microsoft Flight Simulator flies |
| `adapters/sim3x-cockpit` | The way between the panel and a screen inside a simulator's own cockpit: pictures to it, touches and knobs back |
| `adapters/sim3x-beside` | The deck beside a simulator that flies the aircraft itself: its clocks, its panel for other devices, its memory and its navigation data |
| `adapters/sim3x-servos` | Thin adapter over the shared `avionics-servos` crate for the controls of FlightGear, MSFS, and X-Plane |
| `adapters/sim3x-stations` | The simulated ground stations of the data link: where they stand, how far they are heard, and the code of the airports' weather reports. The weather in these is the simulator's |
| `adapters/sim3x-simulate` | The deck as avionics that Simulate installs: chosen by the livery, with its panel, its memory and its link to other devices |
| `adapters/sim3x-panel`, `sim3x-speaker` | Display, bezel and mode controller for a window, and their sound |
| `apps/simulate-sim3x` | Simulate, for desktop and the browser, with the decks of this repository in its aircraft |
| `apps/sim3x-display` | The panel on a tablet or a screen of its own; `ios/install-device.sh` puts it on an iPad or an iPhone |
| `apps/sim3x-flightgear`, `sim3x-xplane` | Run the avionics beside FlightGear and beside X-Plane |
| `apps/sim3x-msfs` | Runs the avionics beside Microsoft Flight Simulator 2024 |
| `apps/sim3x-xplane-plugin` | The plugin that shows the panel in X-Plane's 3D cockpit; with unsafe code, and nothing depends on it |
| `apps/sim3x-msfs-cockpit` | Writes the package that shows the panel inside the cockpits of Microsoft Flight Simulator 2024 |

`cargo run -p simulate-sim3x` flies N642SP with the deck; the tail N172SP keeps its dials.
`cargo run -p sim3x-display` flies a demonstration. Every crate of Simulate is taken at one revision, named
in `Cargo.toml`; to build against a checkout beside this one, patch it in an ignored `.cargo/config.toml`.
`scripts/ci.sh` runs every check.

On Linux `simulate-sim3x` and `sim3x-display` are heard only when built with `--features linux-sound`,
which needs the headers of the ALSA library (`libasound2-dev`).

On Windows `scripts/ci.sh` runs in Git Bash. What the tables below have in
`~/Library/Application Support/Simulate` is in `%LOCALAPPDATA%\Simulate`, and folders in a list are
separated by `;`.

## Options of `simulate-sim3x`

It takes every option of Simulate, and these:

| Option or variable | Value | Meaning |
|---|---|---|
| `SIMULATE_GLASS_LINK` | `IP:port` / `off` (default `127.0.0.1:46420`) | Where `sim3x-display` reaches the panel while N642SP is flown: from this computer alone, unless [opened to the network](#on-an-ipad-or-another-computer). `off` or `--no-panel-bridge` keeps it to its window |
| `SIMULATE_GLASS_SOUND` | percentage / `off` (default `100`) | How loud its voices and tones are |
| `SIMULATE_PANEL_DIR` | folder / `off` (default `~/Library/Application Support/Simulate/glass-panel`) | Its memory, that of the units beside it, and under `card/` the flight plans to import, the checklists (`*.ace`), data logs and pictures of the screen; `off` keeps nothing |
| `SIMULATE_NAVDATA_DIR` | folders separated by `:` | Searched first for navigation data (`*.bin`) and charts (`*.pmtiles`), before `~/Library/Application Support/Simulate/navdata` and the cycle in force under `~/Flightbag`; of the files of one cycle of one authority the last correction that is not damaged is taken |
| `--fault` | `NAME[@SECONDS]` | Something aboard that fails, at once or so many seconds after the deck comes on in a flight; may be given again for more. `--fault` alone lists the names |

The display stands on its own screen in N642SP's cockpit, and fingers, keys and knobs work it there.
The navigator, the second radio, the transponder and the standby display beside it are worked likewise. `F6` lays the
whole panel over the lower part of the window, then over all of it, then takes it away again. From outside it lies over
the window by itself. `Shift` + `6` throws the master switch of the aircraft and `Shift` + `8` that of the avionics,
without which the panel is dark: a flight that begins cold on a ramp begins so.

`Delete`, or the key that Simulate has for push to talk under Controls, sends on the radio that was chosen for as long
as it is held, and `TX` stands beside that radio. A key held for more than 35 seconds counts as stuck, and the radio
stops sending. Nobody in the simulator hears it.

The lamps of the mode controller and the audio panel are lit in the cockpit too. The keys `PILOT`, `COPLT` and `PASS`
of the audio panel take somebody on the intercom and off it, which their lamps show and the panel remembers. Nothing
more follows from it: nobody in the simulator speaks on the intercom. The keys for a telephone and for music are lit
and nothing is heard, since nothing is plugged in. The key of the marker beacons silences the one that is received, and
the next is heard. The keys for an auxiliary receiver and for the squelch only move.

## A walk through the menus

`cargo run --release -p sim3x-display --bin sim3x-walk -- --out walk` goes through every page, window, tab and
list of the display in its demonstration, presses each button and turns each knob a step both ways. It writes
`walk/presses.tsv`, what each did, and `walk/places.tsv`, how each page is reached and which values have no
data there; `--pictures` adds a picture of each, its maps left black.

With `--host 127.0.0.1 --disturb` it does the same in a simulator that shows the panel, as one more display on
its link. The aircraft must be parked. Settings, the heading and altitude bugs and the altimeter are put back
after each press; the autopilot, radios, flight plans, logs, databases and everything else are only written
down as held back. If it breaks off, `--put-back walk/settings.before --host 127.0.0.1 --disturb` restores the
settings. It fetches the simulator's navigation data and charts into the folder of `--out`.

`--compare OLD NEW` tells how two walks differ, or a walk and a list of what is asked for, which needs only the
columns `place`, `gesture` and `name`.

## Sound of `sim3x-display`

`SIM3X_DISPLAY_SOUND` says when it is heard: `on` or a percentage for always, `off` for never. Without it
a window or a tablet is heard only while it flies its demonstration, as Simulate speaks for the panel it shows.
With `--cockpit` the display speaks for the aircraft of X-Plane or Microsoft Flight Simulator, for as long as a
cockpit shows it. A window on the same computer is then silent, also with `on`: only one of them speaks.

## On an iPad or another computer

The simulator's computer shows its panel to nobody else until you say so, as nothing guards the link:
**anyone on the network can then see the panel and work the autopilot.** Do it only on a network whose every
user you trust. The log warns of it.

- Beside FlightGear, X-Plane or Microsoft Flight Simulator, start the program with `--panel 0.0.0.0:46420`.
- With Simulate, set `SIMULATE_GLASS_LINK=0.0.0.0:46420` before `simulate-sim3x` starts.

`apps/sim3x-display/ios/install-device.sh` puts the display on an iPad or an iPhone. In the same network it finds
the panel by itself. In place of `0.0.0.0` the address that the computer has in one network opens the panel to
that network only; a display on the same computer then has to be given that address.

`sim3x-display --simulator IP[:PORT]` shows the panel at that address and no other, for one beside another on the
same computer. It waits until that one answers, and the next start does not remember it.

## The ground beside another simulator

FlightGear, X-Plane and Microsoft Flight Simulator do not tell the avionics how high the ground is. The program
beside them fetches it from the public [terrain tiles on AWS](https://registry.opendata.aws/terrain-tiles/), the
same that the maps are drawn from, for up to 200 nautical miles around the aircraft: with it come the terrain
alerts, the terrain page, the profile, the ground of the synthetic view and the height above ground.

| Option | Meaning |
|---|---|
| `--offline` | Nothing is fetched. Only what is in the folder is known |
| `--terrain FOLDER` | The folder that keeps the tiles, up to 256 MiB; without it, `terrain` in the folder of the panel |

- The server learns the area the simulated aircraft is in, and the name and version of the program's part that
  fetches, and nothing else about you.
- Until the fine tiles around the aircraft are there, and wherever there are none, the panel says `TAWS N/A` and no
  terrain alert is given.
- The heights are those of the real Earth, in cells of up to 80 metres near the aircraft. The simulator's own
  ground can differ from them, at airports too.
- Water is at sea level. Land below it is known where it lies deep: around the Dead Sea, in Death Valley, in the
  Netherlands and in other places listed in `adapters/sim-glass-heights/src/lowland.rs`. Elsewhere it is taken to
  be at sea level, so that an alert comes early and not late.

## Beside FlightGear

The program runs the avionics and draws nothing; `sim3x-display` shows and works them.

1. `cargo run -p sim3x-flightgear-host -- --write-protocol <FOLDER>` writes the protocol files that
   FlightGear reads and logs the command that starts it with them.
2. `cargo run -p sim3x-flightgear-host` waits for FlightGear and for displays.
3. Start FlightGear with that command, and `sim3x-display` on this computer, or [on a tablet](#on-an-ipad-or-another-computer).

`--help` lists the ports, the folder for the memory and the card, the directories with navigation data and
what can fail. A joystick button works the yoke through the properties `/sim3x/yoke/disconnect` (`1` while
held) and `/sim3x/yoke/trim` (`1` nose up, `-1` nose down, `0` let go).

The avionics live on the bus of the aircraft, `/systems/electrical/volts`. Below 9 volts the servos let go at
once, and after half a second the panel is dark. When the power is back the avionics start anew, with the
autopilot off. An aircraft that does not have the property is taken to have power.

The attitude reference then takes half a minute with the wings level to find its level, and the autopilot waits for it.
No simulator plays that, so it is played here, beside each of them alike. A flight that begins on the ground begins
with it; one that begins in the air does not.

A picture of the screen that the crew saves at a display goes to the card of the avionics it shows, on the simulator's
computer: `card/screenshots` in the folder of the memory. The display says so once it is there.

FlightGear does not tell of the satellites, and neither do X-Plane and Microsoft Flight Simulator. The page shows
those of a nominal constellation over the place of the aircraft, at its time; they are not the ones of that day, and
the strength of their signals is assumed. The accuracy of the position is an estimate by where they stand, and not the
error that the simulator's position has. In X-Plane's window for failures `GPS` takes the position away, and the
receiver for corrections makes it worse, by which an approach loses its glidepath. In Simulate the satellites are those
that the receiver of the aircraft hears.

## Beside X-Plane

X-Plane 12 needs no setting for it, and a plugin only for the buttons on the yoke and the [weather](#the-weather).

1. `cargo run -p sim3x-xplane-host` waits for X-Plane on this computer and for displays. Start X-Plane before
   or after it.
2. Start `sim3x-display` on this computer, or [on a tablet](#on-an-ipad-or-another-computer).

`--help` lists the address of X-Plane, the folder for the memory and the card, the directories with navigation
data and what can fail. The radios, the transponder and the altimeter setting of the panel are set in X-Plane
every second, and not taken from it. So is the choice of the audio panel for the communication radios: which one the
pilot talks on, which are heard and how loud. In a split the pilot has the first. X-Plane has no squelch and no
second frequency to listen to, and nobody on an intercom. The stations' identifications and the marker beacons the
panel sounds itself, and leaves X-Plane's choice of them alone.

The autopilot works beside the yoke, and leaves X-Plane's own autopilot off: do not engage both. Its servos are
off the controls when it disconnects, in a pause, and when the program is stopped with Ctrl+C. A program that
is killed or crashes cannot let go: X-Plane then goes on adding what the servos held last to the yoke. The yoke
still works against it. Start the program again, which takes the servos off, or end X-Plane.

X-Plane's time stands still while it draws no frame, and so do the avionics: the panel keeps its last picture
and the autopilot stays engaged. After 0.7 seconds without a frame the servos let go of the controls until the
next one. X-Plane may take 20 seconds, as when it loads other weather or scenery: nothing moves meanwhile. From the
sixth second on the display says that the simulator does not answer, and shows no instruments as if they lived; the one
in the cockpit is dark. It goes on with the next frame, or up to three seconds after it. About a second after that the avionics take their sensors for failed, and the autopilot disconnects. The readings of the GPS
and of the engine last a second longer. When X-Plane is closed it takes about two seconds instead, on Windows; other
systems do not tell. **The price:** when only the way between the two is broken, the aircraft flies on without the autopilot
for those 20 seconds, and no alert tells of it but that display.

Envelope protection adds its push to the yoke through the same servos, at most 45 percent of the travel, and lets go
in the same cases. It pushes only in the air and while a display shows the panel, here and beside every simulator.

The disconnect on the yoke in the aircraft does what the red button at a panel does, here and beside every simulator:
the first press takes the autopilot off, and the next silences the alert. However long it is held, it is one press.

With [the plugin](#inside-x-planes-cockpit) in X-Plane, the buttons on the yoke work too, whether or not a display
runs: any command that takes the servos of X-Plane's autopilot off is the disconnect, and the commands of the pitch
trim, but not of its wheel, are the trim switch. X-Plane moves the trim by them itself. While the panel
is not on the screen of the cockpit, the key of X-Plane's autopilot beside that screen, `sim/GPS/g1000n3_ap`,
disconnects ours with one press, and engages X-Plane's with the next.
`sim/autopilot/take_off_go_around` is the button for a takeoff or a go-around. Without the plugin
X-Plane does not tell of them, and only those of the display work.

X-Plane's second attitude reference and its second altimeter and airspeed indicator are the standby instrument. They
stand in when `AHRS` or `air data computer` is failed in X-Plane's window for failures, and a difference from the
first is told. Its altimeter keeps one setting with the panel's, whichever of the two is turned.

`RX`, `TX` and the light for the transponder's replies go by X-Plane's own radios and transponder. What is said on a
radio does not come to this program, so it has nothing to play back.

With `Light Bus` as the backlight control, the display is as bright as X-Plane's first knob for the brightness of the
instruments is turned up, `sim/cockpit2/switches/instrument_brightness_ratio[0]`. It is never darker than 5 percent.
With the knob turned off, as by day, the light in the cockpit decides instead. Which knob in the cockpit that is, and
whether there is one, is up to the aircraft. FlightGear and Flight Simulator tell of no such knob yet, and there the
choice is not offered. Nor is it in Simulate: the aircraft there has two dimmers, but whether the displays of N642SP are
wired to one of them is not known.

Each time power comes the display begins with `Manual` and its full light again, whatever was chosen before.

The avionics live on the first two buses of the aircraft, either of which is enough, and the panel's volts are
those of the higher one. Without both they lose their power, as beside FlightGear.

### The weather

The airports' weather reports come by data link. **The ground stations are simulated, and the weather is the
simulator's**: what X-Plane says its air is like at each airport, put in the code of a report, whatever the weather
outside is. This program fetches none from the internet. A report says how it is now; there are no forecasts.

The winds and temperatures aloft and the tops of the clouds come the same way. They too are what X-Plane says its air
is like now, also where the panel calls them a forecast. Winds and temperatures are those at nine places up to about
fifty nautical miles away, at the surface and every 3,000 feet up to 42,000. The tops cover the square of two degrees
around the aircraft. Where X-Plane knows nothing, and at the surface where the height of the ground is not known,
nothing is shown. The other products do not come.

X-Plane tells only a plugin of the weather away from the aircraft, so this needs the [plugin for X-Plane's
cockpit](#inside-x-planes-cockpit), on Windows and on the same computer. The panel need not be in the cockpit. Without
the plugin, and where X-Plane knows nothing, the stations are heard and the panel says that it has no weather. What
falls from the clouds is not in the reports yet.

The program asks for one place after the other: the airports every five minutes, the air aloft every ten, the clouds
every fifteen. X-Plane is asked at most ten times a second.
Its log says how long that took. They talk on port 46431 of this computer; `--air IP:PORT` and the variable
`SIM3X_AIR_PORT` of X-Plane choose another.

## Beside Microsoft Flight Simulator

It is made for Microsoft Flight Simulator 2024. Nothing is installed in the simulator and no setting of it
is changed; it may be started, closed and started again while the program runs.

1. `cargo run -p sim3x-msfs-host` connects to the simulator's SimConnect port, `127.0.0.1:500` as its
   `SimConnect.xml` has it, or the one that `--simconnect ADDRESS` names.
2. Start a flight in a light aircraft, and `sim3x-display` on this computer, or [on a tablet](#on-an-ipad-or-another-computer).

The simulator's own autopilot is turned off while the one of the deck has the controls. When that lets go, or
the program ends in any way, the ailerons and the elevator go to neutral. The trim stays where the autopilot
last had it, as in an aircraft: be ready to fly and to trim. While the panel is not on the screen of the
cockpit, the key of the simulator's autopilot disconnects that of the deck with one press, and engages the
simulator's with the next. What is bound to `AUTOPILOT_OFF`, `AUTOPILOT_DISENGAGE_SET` or
`AUTOPILOT_DISENGAGE_TOGGLE` is the disconnect on the yoke, and `ELEV_TRIM_UP` and
`ELEV_TRIM_DN` are its trim switch, by which the simulator moves the trim itself. The simulator repeats
the event of a button that is held, so the press that silences an alert has to come more than a second
after the last. `AUTO_THROTTLE_TO_GA` is the button for a takeoff or a go-around. The radios, the transponder
and the altimeter follow the panel. The pilot also talks on the radio that is chosen there and listens to the same
ones, as loud as the panel says, to one percent. The simulator does not tell when somebody is received, so a radio
does not fall silent for another that receives.

**The light for the transponder's replies is played.** The simulator does not tell of them, nor of any radar. While the
transponder is on and has power, the light comes on every 4.8 seconds, which is the turn of an airport's radar,
wherever the aircraft is. It stays dark in standby, without power, and on the ground unless the mode is `ON`.

The standby instrument has the simulator's gyro horizon and directional gyro, and reckons airspeed and altitude from
the air outside. A difference from the primary sensors is told, as with ice in the pitot tube or with a directional
gyro that has drifted: `D` sets that one in the simulator. Its altimeter setting is not shared with the panel's.

Envelope protection pushes through the trims of the ailerons and the elevator, with no more than 10 percent of either,
and leaves the yoke alone. The trims go back to where they were when it ends, in a pause, when the program is stopped
and when a lost connection is there again. **A program that is killed or crashes leaves the push on the trims**: hold
against it, and trim. An aircraft without aileron trim feels no push in roll.

A stutter of the simulator is a pause for the avionics: after 0.7 seconds without a frame the servos let go of
the controls until the next one. It may take 20 seconds, as when it loads: nothing moves meanwhile. From the
sixth second on the display says that the simulator does not answer, as beside X-Plane. About a second
after that the avionics take their sensors for failed, and the autopilot disconnects. The readings of the GPS and of
the engine last a second longer. When the simulator's clock is seen to go on without frames it takes six seconds, and
when the simulator is closed one.

The avionics live on the first bus of the aircraft and lose their power with it, as beside FlightGear.

The data link hears the same simulated ground stations as [beside X-Plane](#the-weather). They send no weather here,
since the simulator tells none, and the panel says so.

With an aircraft in level flight, 4,000 feet or more above the ground and at full throttle,
`cargo test -p sim3x-msfs-host live -- --ignored --nocapture` has the autopilot hold, turn, climb and
descend, and says how well it did.

## Inside X-Plane's cockpit

The panel takes the pilot's screen of any aircraft whose cockpit has X-Plane's device `G1000_PFD1`, such as the
stock Cessna 172 SP with the glass cockpit. No file of the aircraft is changed. This is for Windows.

1. `cargo build --release -p sim3x-xplane-plugin --features plugin` makes `sim3x_xplane_plugin.dll`. Copy it to
   `Resources/plugins/sim3x/win_x64/sim3x.xpl` in X-Plane's folder, and start X-Plane.
2. Run the avionics beside X-Plane.
3. `cargo run --release -p sim3x-display -- --cockpit` draws the panel for the plugin, in no window. Its voices
   and tones are heard on this computer.

The knobs and keys around the screen work those of the panel that are like them. The mouse works the screen, the
knobs and the keys of the panel, in the 3D cockpit and in X-Plane's enlarged view of the instrument. Its wheel over the
screen turns the knob for the map. In the 3D cockpit X-Plane tells of the mouse only where the aircraft was made for it;
for others the plugin finds the screen from the files of the aircraft. This was tried with the stock Cessna. It does not
work with several monitors as one picture. X-Plane's log has a line about each.

The picture stays in the memory of the graphics processor where X-Plane and the panel's program use the same one and its
driver lets two programs share textures. Otherwise, and while X-Plane does not draw the screen, it goes through main
memory. X-Plane's log says which way it goes, or why it cannot be shared.

When the panel's program ends, X-Plane's own instrument comes back. The plugin and the program talk on port 46430 of
this computer; `--cockpit IP:PORT` and the variable `SIM3X_COCKPIT_PORT` of X-Plane choose another.

If the avionics are killed with the autopilot engaged, the plugin takes its servos off the controls after two
seconds, provided the panel was on the screen until then.

## Inside Microsoft Flight Simulator's cockpit

The panel can stand in the place of the primary display in aircraft whose displays are the simulator's
`AS1000v2`. No file of the simulator is changed. It was tried in version 1.9.37 with its Cessna 172,
on Windows.

1. `cargo run -p sim3x-msfs-cockpit -- FOLDER` writes the package `sim3x-cockpit` into the simulator's
   `Community` folder. Do it before the simulator starts. To remove it, delete that folder.
   It stops, and writes nothing, if another package there covers the same display, by its file `covers-displays.txt`.
   Of a package without that file that names the display it warns, and goes on. It changes none of them.
2. `cargo run --release -p sim3x-msfs-host` runs the avionics.
3. `cargo run --release -p sim3x-display -- --cockpit` draws the panel for the script, in no window. Its voices
   and tones are heard on this computer. Without `--release` its pictures come later.
   Should spots of older pictures stay on the panel, add `--opaque`: the pictures are then sent in larger pieces.

The script in the package only shows pictures and sends back what the crew does. Without a present picture the
simulator's own display is seen and works. The program lets in no page of a browser, only the simulator's.

Drag the ring of a knob to turn it, and use + and − on the map for its range. The mouse wheel may do the same, but in
the simulator's close-up view of an instrument it may zoom the view instead of reaching the panel.

While the panel is shown, the knobs and keys around the screen that it has too work it: COM, FMS, ENT, direct-to, menu,
CLR, heading, altitude and the autopilot's. The autopilot's key then engages the autopilot of the panel and not that of the
simulator, also when it is a button of a joystick. Of the keys only CLR can be held; hold the others on the picture.

The screen changes only as often as the simulator refreshes its glass cockpits. Set their refresh rate to High in
its graphics settings: at 30 frames a second that gave 15 refreshes a second, and Low gave 6.

## Licence

Copyright (C) 2026 Fang Luo. AGPL-3.0-or-later, see [LICENSE](LICENSE). It comes without any warranty.

The terrain heights are from the Terrain Tiles that Mapzen made and Amazon Web Services hosts, from many
[sources](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).

The lettering is made from the B612 typeface, under the SIL Open Font License 1.1:
[B612-OFL.txt](https://github.com/luofang34/avionics-core/blob/484c02bc0c0181267680a20d54d94697c9bb516c/crates/sim-glass/assets/faces/B612-OFL.txt).
