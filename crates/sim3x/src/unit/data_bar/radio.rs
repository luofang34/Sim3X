//! A radio on the bar.

use sim_glass::{PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::suite::radios::Tuner;

use super::super::act::{Act, Entry};
use super::super::level::{Level, wedge};
use super::super::pad::radio_name;
use super::super::pfd::crossed;
use super::super::style::bold;
use super::{BarLook, halves, three_lines};

/// What a radio wears beside its two frequencies.
struct Dress<'a> {
    /// Marks left and right of its name.
    marks: [&'a str; 2],
    /// A mark at the right edge of the standby frequency's box.
    monitored: &'a str,
    /// Colour of the active frequency.
    active: Rgba8,
    /// What is wrong with it.
    fault: Option<&'a str>,
}

/// A communication radio.
pub(super) fn com(
    ui: &mut Ui<'_, '_, Act>,
    suite: &Suite,
    index: u8,
    area: Rect,
    look: BarLook<'_>,
) {
    let Some(tuner) = suite.radios.com.get(usize::from(index)) else {
        return;
    };
    if suite.sensed.units.is_silent(TunerId::Com(index)) {
        crossed(ui, area, &radio_name(TunerId::Com(index)));
        return;
    }
    let on = |flags: &[bool; 2]| flags.get(usize::from(index)).copied().unwrap_or(false);
    let sending = on(&suite.sensed.com_transmitting);
    let hearing = on(&suite.sensed.com_receiving);
    let faults = suite.sensed.units.com.get(usize::from(index));
    // Without a panel nothing selects one of the radios.
    let selected = suite.aircraft.fitted.audio_panel.is_fitted() && suite.radios.audio.keys(index);
    let dress = Dress {
        marks: [
            if sending { "TX" } else { "" },
            match (tuner.squelch_open, hearing) {
                (true, true) => "SQ RX",
                (true, false) => "SQ",
                (false, true) => "RX",
                (false, false) => "",
            },
        ],
        monitored: if tuner.monitoring { "M" } else { "" },
        active: if selected { Theme::GREEN } else { Theme::WHITE },
        fault: faults.copied().flatten().map(|fault| fault.message()),
    };
    let active = radio(ui, tuner, TunerId::Com(index), area, look, &dress);
    if suite.settings.data_bar.com_volume && look.volumes.shows(index) {
        let level = Level::Com(index);
        let plate = active.inset(1.5);
        ui.canvas.fill(plate, Theme::PANEL);
        let white = bold(PageCaps::SMALL, Theme::WHITE);
        let [top, ..] = three_lines(area);
        let name = bold(PageCaps::LABEL, Theme::WHITE);
        ui.canvas
            .text(pt(plate.centre().x, top), name, &level.name());
        let track = Rect::new(plate.x + 4.0, plate.y + 19.0, plate.w - 8.0, 32.0);
        wedge(ui, track, level.now(suite));
        let shown = level.percent(suite);
        ui.canvas
            .text(pt(track.x + 2.0, track.y + 6.0), white.left(), &shown);
        let at = pt(track.right() - 2.0, track.bottom() - 7.0);
        ui.canvas.text(at, white.right(), "VOL");
    }
}

/// A navigation receiver.
pub(super) fn nav(
    ui: &mut Ui<'_, '_, Act>,
    suite: &Suite,
    index: u8,
    area: Rect,
    look: BarLook<'_>,
) {
    let place = usize::from(index);
    let Some(tuner) = suite.radios.nav.get(place) else {
        return;
    };
    if suite.sensed.units.is_silent(TunerId::Nav(index)) {
        crossed(ui, area, &radio_name(TunerId::Nav(index)));
        return;
    }
    let identified = suite.radios.audio.nav_heard.get(place).copied();
    let faults = suite.sensed.units.nav.get(place);
    let dress = Dress {
        marks: [
            "",
            if identified.unwrap_or(false) {
                "ID"
            } else {
                ""
            },
        ],
        monitored: "",
        active: Theme::WHITE,
        fault: faults.copied().flatten().map(|fault| fault.message()),
    };
    radio(ui, tuner, TunerId::Nav(index), area, look, &dress);
}

/// A frequency as the bar has it: three figures after the point in both bands, though a
/// navaid is tuned with two.
fn frequency(khz: u32) -> String {
    format!("{}.{:03}", khz / 1_000, khz % 1_000)
}

/// The active frequency, which is pressed to exchange the two, and the standby, which is
/// pressed to tune it. Returns where the active one stands.
fn radio(
    ui: &mut Ui<'_, '_, Act>,
    tuner: &Tuner,
    id: TunerId,
    area: Rect,
    look: BarLook<'_>,
    dress: &Dress<'_>,
) -> Rect {
    let [active, standby] = halves(ui, area, area.w / 2.0);
    let white = bold(PageCaps::LABEL, Theme::WHITE);
    let green = bold(PageCaps::SMALL, Theme::GREEN);
    let [y, middle_line, low] = three_lines(area);
    let [left, right] = dress.marks;
    // The name makes room for what stands at its right.
    let marked = ui.canvas.width(green, right);
    let named = ui.canvas.width(white, &radio_name(id));
    let free = (active.w - named) / 2.0 - marked - 6.0;
    let shift = (-free).max(0.0);
    let middle = pt(active.centre().x - shift, y);
    ui.canvas.text(middle, white, &radio_name(id));
    ui.canvas.text(pt(active.x + 5.0, y), green.left(), left);
    ui.canvas
        .text(pt(active.right() - 4.0, y), green.right(), right);
    ui.canvas.text(pt(standby.centre().x, y), white, "STBY");
    let edge = pt(standby.right() - 4.0, y);
    ui.canvas.text(edge, green.right(), dress.monitored);
    let sides = [
        (active, tuner.active_khz, dress.active),
        (standby, tuner.standby_khz, Theme::CYAN),
    ];
    for (side, khz, colour) in sides {
        let style = bold(PageCaps::VALUE, colour);
        let at = pt(side.centre().x, middle_line);
        ui.canvas.text(at, style, &frequency(khz));
        if let (Some(name), None) = ((look.station)(khz), dress.fault) {
            let at = pt(side.centre().x, low);
            let style = bold(PageCaps::SMALL, Theme::WHITE);
            ui.canvas.text_fitted(at, style, side.w - 8.0, &name);
        }
    }
    if let Some(fault) = dress.fault {
        let plate = Rect::new(area.x + 2.0, area.bottom() - 16.0, area.w - 4.0, 14.0);
        ui.canvas.fill(plate, Theme::BLACK);
        let style = bold(PageCaps::SMALL, Theme::YELLOW);
        ui.canvas
            .text_fitted(plate.centre(), style, plate.w - 6.0, fault);
    }
    ui.hit(active, Act::Send(Command::Radio(RadioCommand::Swap(id))));
    ui.hit(standby, Act::Enter(Entry::Frequency(id)));
    active
}
