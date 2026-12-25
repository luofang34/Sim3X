//! The audio panel, and the windows the radios need beside the one they are tuned in.

mod find;
mod own;

pub(super) use find::find;
pub(crate) use find::frequency;

use sim_glass::{ButtonLook, PageCaps, Rect, Ui};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{AudioSwitch, Command, RadioCommand, TunerId};
use sim3x_avionics::navdata::{NavPoint, PointKind};
use sim3x_avionics::suite::radios::Isolation;

use super::super::View;
use super::super::act::{Act, Channel, Entry, Pad, Popup, RadioWindow, Tabs};
use super::super::forms::{self, Tile};
use super::super::level::{self, Level};
use super::super::pad::keys::{Sign, key};
use super::super::pad::radio_name;
use super::super::state::State;

fn send(command: RadioCommand) -> Act {
    Act::Send(Command::Radio(command))
}

fn switch(switch: AudioSwitch) -> Act {
    send(RadioCommand::Audio(switch))
}

/// Size of one of these windows.
pub(super) fn size(window: &RadioWindow) -> [f32; 2] {
    match window {
        RadioWindow::Volume(_) => [420.0, 118.0],
        RadioWindow::Choose(_) => [333.0, 303.0],
        RadioWindow::MoreRadios => [459.0, 256.0],
        RadioWindow::MoreIntercom => [420.0, 468.0],
        RadioWindow::Find(_) | RadioWindow::Airport(..) | RadioWindow::Own(_) => [548.0, 660.0],
    }
}

/// Draws one of these windows.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, which: &RadioWindow) {
    match which {
        RadioWindow::MoreRadios => more_radios(ui, view, window),
        RadioWindow::MoreIntercom => more_intercom(ui, view, window),
        RadioWindow::Volume(level) => volume(ui, view, window, *level),
        RadioWindow::Find(id) => find(ui, view, window, *id),
        RadioWindow::Choose(channel) => choose(ui, view.suite, window, channel),
        RadioWindow::Airport(id, ident) => find::airport(ui, view, window, *id, ident),
        RadioWindow::Own(id) => own::edit(ui, view, window, *id),
    }
}

/// The audio panel, pages 110 to 115.
pub(super) const AUDIO: [f32; 2] = [549.0, 631.0];
/// Size of a button that has a short name, and of one with a longer one.
const SHORT: [f32; 2] = [119.5, 79.0];
const LONG: [f32; 2] = [160.0, 80.0];

/// The audio panel. The aircraft has neither a telephone nor music, so it has no tabs for
/// them.
pub(super) fn audio(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    ui.window(window, "Audio / Intercom", Some(Act::Nothing));
    let names = ["Radios", "Intercom"];
    let area = window.part([5.5, 34.0], [537.5, 592.0]);
    forms::first_tabs(ui, view.state, area, (Tabs::Audio, &names), 4.0);
    if view.state.tab(Tabs::Audio) == 0 {
        radios(ui, view, window);
    } else {
        intercom(ui, view, window);
    }
}

/// The way to what else there is.
fn more(ui: &mut Ui<'_, '_, Act>, place: Rect, more: RadioWindow) {
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let act = Act::Open(Popup::Radio(more));
    ui.button(place, "More\nOptions...", look, act);
}

/// Pages 110 and 111, the speaker on the second window as on page 112.
fn radios(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let audio = &view.suite.radios.audio;
    let [com1, com2] = audio.com_selected();
    let [nav1, nav2] = audio.nav_heard;
    let hear = |id, on: bool| send(RadioCommand::Hear(id, !on));
    let talk = |index| send(RadioCommand::Microphone(index));
    let com = window.part([33.0, 144.5], [299.0, 329.0]);
    forms::framed(ui, com, "COM Radios");
    let nav = window.part([355.0, 144.5], [159.0, 229.0]);
    forms::framed(ui, nav, "NAV Radios");
    let marker = switch(AudioSwitch::Marker);
    let split = switch(AudioSwitch::Split);
    let several = has_two(view.suite);
    let second = view.suite.aircraft.has_radio(TunerId::Nav(1));
    // The two buttons of a single radio stand side by side.
    let mic = if several {
        [53.0, 274.5]
    } else {
        [193.0, 174.5]
    };
    // While the radios are split each pilot has one, and nothing is left to select.
    let com = [
        ("COM 1", hear(TunerId::Com(0), com1), com1, [53.0, 174.5]),
        ("COM 1\nMIC", talk(0), audio.keys(0), mic),
        ("COM 2", hear(TunerId::Com(1), com2), com2, [193.0, 174.5]),
        ("COM 2\nMIC", talk(1), audio.keys(1), [193.0, 274.5]),
        ("Split\nCOM", split, audio.split, [123.0, 374.5]),
    ];
    let nav = [
        ("Marker\nBeacon", marker, audio.marker_heard, [375.0, 394.5]),
        ("NAV 1", hear(TunerId::Nav(0), nav1), nav1, [375.0, 174.5]),
        ("NAV 2", hear(TunerId::Nav(1), nav2), nav2, [375.0, 274.5]),
    ];
    let com = com.into_iter().take(if several { 5 } else { 2 });
    let nav = nav.into_iter().take(if second { 3 } else { 2 });
    for (name, act, on, at) in com.chain(nav) {
        Tile::new(name, act)
            .lamp(on)
            .draw(ui, window.part(at, SHORT));
    }
    let foot = |x: f32| window.part([x, 507.5], SHORT);
    key(ui, foot(53.0), Sign::Back, Act::Close);
    key(ui, foot(193.0), Sign::Play, send(RadioCommand::PlayBack));
    more(ui, foot(375.0), RadioWindow::MoreRadios);
}

/// Page 112, without the radios the aircraft has not.
fn more_radios(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let audio = &view.suite.radios.audio;
    ui.window(window, "Radios", Some(Act::Nothing));
    let sensitivity = if audio.marker_high { "High" } else { "Low" };
    let marker = switch(AudioSwitch::MarkerHigh);
    let marker = Tile::new("Marker Sensitivity", marker).value(sensitivity);
    marker.draw(ui, window.part([19.0, 50.0], [199.5, 79.0]));
    let mute = switch(AudioSwitch::MonitorMute);
    let mute = Tile::new("COM Receive\nMonitor Mute", mute)
        .lamp(audio.monitor_mute)
        .enabled(has_two(view.suite));
    mute.draw(ui, window.part([239.0, 50.0], [199.5, 79.0]));
    Tile::back().draw(ui, window.part([99.0, 150.0], SHORT));
    let speaker = switch(AudioSwitch::Speaker);
    let speaker = Tile::new("Speaker", speaker).lamp(audio.speaker);
    speaker.draw(ui, window.part([239.0, 150.0], SHORT));
}

/// Page 115.
fn intercom(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let audio = &view.suite.radios.audio;
    let volumes = window.part([87.0, 122.0], [379.0, 228.5]);
    forms::framed(ui, volumes, "ICS Volume");
    let places = [[106.0, 151.0], [286.0, 151.0], [196.0, 251.0]];
    for (who, at) in (0_u8..).zip(places) {
        let level = Level::Intercom(who);
        let open = Act::Open(Popup::Radio(RadioWindow::Volume(level)));
        let tile = Tile::new(&level.name(), open).value(level.percent(view.suite));
        tile.draw(ui, window.part(at, LONG));
    }
    let isolation = window.part([87.0, 377.0], [379.0, 128.5]);
    forms::framed(ui, isolation, "ICS Isolation");
    let isolate = [
        ("Pilot\nIsolate", Isolation::Pilot, 106.0),
        ("Crew\nIsolate", Isolation::Crew, 286.0),
    ];
    for (name, who, x) in isolate {
        let on = audio.isolation == who;
        let next = if on { Isolation::None } else { who };
        let tile = Tile::new(name, send(RadioCommand::Isolate(next))).lamp(on);
        tile.draw(ui, window.part([x, 406.0], LONG));
    }
    let back = window.part([126.0, 526.0], SHORT);
    key(ui, back, Sign::Back, Act::Close);
    more(
        ui,
        window.part([286.0, 526.0], LONG),
        RadioWindow::MoreIntercom,
    );
}

/// Page 116, without the row for the music the aircraft has not.
fn more_intercom(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let audio = &view.suite.radios.audio;
    ui.window(window, "Intercom", Some(Act::Nothing));
    forms::framed(ui, window.part([20.0, 54.0], [380.0, 129.0]), "3D Audio");
    forms::framed(ui, window.part([20.0, 214.0], [380.0, 129.0]), "Muting");
    let muting = switch(AudioSwitch::RadioMutesIntercom);
    let switches = [
        (
            "Radio\n3D Audio",
            switch(AudioSwitch::Radio3d),
            audio.radio_3d,
            [40.0, 83.0],
        ),
        (
            "ICS\n3D Audio",
            switch(AudioSwitch::Intercom3d),
            audio.intercom_3d,
            [220.0, 83.0],
        ),
        (
            "Radio\nMutes ICS",
            muting,
            audio.radio_mutes_intercom,
            [130.0, 243.0],
        ),
    ];
    for (name, act, on, at) in switches {
        Tile::new(name, act)
            .lamp(on)
            .draw(ui, window.part(at, LONG));
    }
    Tile::back().draw(ui, window.part([150.0, 363.0], SHORT));
}

fn volume(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, level: Level) {
    let title = format!("{} Volume  {}", level.name(), level.percent(view.suite));
    let inside = ui.window(window, &title, Some(Act::Nothing));
    level::slider(ui, view, inside, level);
}

/// Whether one communication radio can be listened to while the other is talked on.
const fn has_two(suite: &Suite) -> bool {
    suite.aircraft.has_radio(TunerId::Com(1))
}

/// The radios of `suite` that are `wanted`.
pub(crate) fn fitted(
    suite: &Suite,
    wanted: impl Fn(TunerId) -> bool,
) -> impl Iterator<Item = TunerId> {
    let [com, nav]: [fn(u8) -> TunerId; 2] = [TunerId::Com, TunerId::Nav];
    let all = [com(0), com(1), nav(0), nav(1)].into_iter();
    all.filter(move |id| suite.aircraft.has_radio(*id) && wanted(*id))
}

/// The radios that `khz` can be tuned on.
fn tuned_on(suite: &Suite, khz: u32) -> impl Iterator<Item = TunerId> {
    fitted(suite, move |id| {
        matches!(id, TunerId::Nav(_)) == find::is_nav(khz)
    })
}

/// Asks which radio gets a frequency, page 105.
fn choose(ui: &mut Ui<'_, '_, Act>, suite: &Suite, window: Rect, channel: &Channel) {
    let title = if find::is_nav(channel.khz) {
        "Select NAV Radio"
    } else {
        "Select COM Radio"
    };
    ui.window(window, title, Some(Act::Nothing));
    let row = window.part([1.0, 35.0], [window.w - 2.0, 53.0]);
    find::station(ui, row, &channel.name, channel.khz);
    let button = [112.0, 76.0];
    for (id, x) in tuned_on(suite, channel.khz).zip([37.0, 184.0]) {
        let tune = RadioCommand::Standby(id, channel.khz);
        let act = Act::SendClose(Command::Radio(tune));
        let look = ButtonLook::default().sized(PageCaps::ROW);
        ui.button(window.part([x, 106.0], button), &radio_name(id), look, act);
    }
    let cancel = window.part([110.5, 203.5], button);
    key(ui, cancel, Sign::Cancel, Act::Close);
}

/// Gives the frequency `khz` of `name` to a radio: to the only one there is for it, or to the
/// one that is chosen.
pub(crate) fn offer(suite: &Suite, name: &str, khz: u32) -> Act {
    let mut radios = tuned_on(suite, khz);
    match (radios.next(), radios.next()) {
        (Some(only), None) => send(RadioCommand::Standby(only, khz)),
        _ => Act::Open(choose_radio(name, khz)),
    }
}

/// Asks which radio gets the frequency `khz` of `name`.
pub(crate) fn choose_radio(name: &str, khz: u32) -> Popup {
    Popup::Radio(RadioWindow::Choose(Channel {
        name: name.to_owned(),
        khz,
    }))
}

/// Whether two windows are the same one of the bar's, whatever has been typed in them.
fn is_same(one: &Popup, other: &Popup) -> bool {
    match (one, other) {
        (Popup::Audio, Popup::Audio) => true,
        (Popup::Pad(one), Popup::Pad(other)) => one.entry == other.entry,
        _ => false,
    }
}

/// Whether a window belongs to a button of the bar.
const fn is_of_bar(popup: &Popup) -> bool {
    matches!(
        popup,
        Popup::Audio
            | Popup::Pad(Pad {
                entry: Entry::Code | Entry::Frequency(_),
                ..
            })
    )
}

impl State {
    /// Opens a window of the bar, or closes it when it is the one that is open. Only one
    /// of them is open at a time.
    pub(crate) fn turn_over(&mut self, popup: Popup) {
        let open = self.popups.iter().position(is_of_bar);
        let same = open
            .and_then(|at| self.popups.get(at))
            .is_some_and(|there| is_same(there, &popup));
        if let Some(at) = open {
            self.popups.truncate(at);
        }
        if same {
            self.fresh_popup();
        } else {
            self.open(popup);
        }
    }

    /// Shows the frequencies of the airport that was typed, for radio `id`.
    pub(crate) fn open_airport(&mut self, id: TunerId, point: &NavPoint) {
        if point.kind == PointKind::Airport {
            self.popups.pop();
            self.open(Popup::Radio(RadioWindow::Airport(id, point.ident.clone())));
        } else {
            self.refused = Some("Enter an airport");
        }
    }
}
