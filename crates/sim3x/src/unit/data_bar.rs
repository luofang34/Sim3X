//! The bar along the top: radios, audio panel, transponder and data fields.

mod audio;
mod glide;
mod mode;
mod radio;
mod room;
mod status;
mod transponder;

#[cfg(test)]
pub(crate) use status::messages_field;
pub(crate) use status::{Hints, STATUS_H, hints_only, status};

use sim_glass::{ButtonLook, LayerId, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::TunerId;
use sim3x_avionics::suite::settings::{DataField, FlightField, Side};

use super::act::{Act, FieldPlace, Popup};
use super::level::VolumeWatch;
use super::state::instruments_left;
use super::style::{BAR, bold, flash};
use super::{fields, forms};
use room::Asked;

/// Height of the bar.
pub(crate) const HEIGHT: f32 = 60.0;
/// Width of a radio: its two frequencies at their full height, close together.
const RADIO_W: f32 = 244.0;
/// Width of the transponder.
const TRANSPONDER_W: f32 = 217.0;
/// Width of the button that splits the screen.
const MODE_W: f32 = 84.0;
/// Width of the timer's button.
const TIMER_W: f32 = 72.0;
/// How far a box stands inside its part of the bar.
const INSET: f32 = 2.0;
/// The lines of a box with a name, a frequency and what is known of it, from the bar's top.
const THREE_LINES: [f32; 3] = [11.0, 30.0, 49.0];
/// The lines of one with a name and a value.
const TWO_LINES: [f32; 2] = [15.0, 40.0];

/// What the bar needs besides the avionics.
#[derive(Clone, Copy)]
pub(crate) struct BarLook<'a> {
    /// The screen is split. Its button is away while there is no saying.
    pub(crate) split: Option<bool>,
    /// Name of the station on a frequency, when the database has one.
    pub(crate) station: &'a dyn Fn(u32) -> Option<String>,
    /// The volumes that changed lately.
    pub(crate) volumes: VolumeWatch,
}

/// Cuts pieces off both ends of the bar.
struct Room(Rect);

impl Room {
    fn take(&mut self, side: Side, width: f32) -> Rect {
        let (piece, rest) = match side {
            Side::Left => self.0.split_left(width),
            Side::Right => {
                let (rest, piece) = self.0.split_left(self.0.w - width);
                (piece, rest)
            }
        };
        self.0 = rest;
        piece
    }
}

pub(crate) fn draw(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect, look: BarLook<'_>) {
    ui.canvas.layer(LayerId::Background);
    ui.canvas.fill(area, BAR);
    ui.canvas.line(
        pt(area.x, area.bottom() - 1.0),
        pt(area.right(), area.bottom() - 1.0),
        2.0,
        Theme::RULE,
    );
    ui.canvas.layer(LayerId::Annunciation);
    let setup = &suite.settings.data_bar;
    let mut room = Room(area);
    // The button stands on the side of the page it brings and takes away.
    let page_side = if instruments_left(suite) {
        Side::Right
    } else {
        Side::Left
    };
    // The wide radio boxes leave room for one navigation receiver and two fields.
    // Two failed receivers must both remain visible alongside the emergency button.
    let compact = setup.most_fields != 2 || setup.timer.is_some() || room::has_to_tell(suite, 1);
    let [radio_w, xpdr_w, mode_w] = if compact {
        [218.0, 178.0, 62.0]
    } else {
        [RADIO_W, TRANSPONDER_W, MODE_W]
    };
    let corner = room.take(setup.mode_side.unwrap_or(page_side), mode_w);
    if let Some(split) = look.split {
        mode::button(ui, corner, page_side, split);
    }
    let single = suite.aircraft.com_radios == 1;
    let first = if single { setup.com_side } else { Side::Left };
    let radios = (0..suite.aircraft.com_radios).zip([first, Side::Right]);
    for (index, side) in radios {
        if suite.sensed.units.is_unheard(TunerId::Com(index)) {
            continue;
        }
        let place = room.take(side, radio_w);
        radio::com(ui, suite, index, place.inset(INSET), look);
    }

    let timer = setup.timer.map_or(0.0, |_| TIMER_W);
    let shares = room::shared(ui, suite, room.0.w - xpdr_w - timer, radio_w);
    if let Some(format) = shares.format {
        let panel = room.take(setup.audio_side, format.width());
        audio::draw(ui, suite, panel.inset(INSET), format);
    }
    let place = room.take(setup.transponder_side, xpdr_w);
    transponder::draw(ui, suite, place.inset(INSET));
    if let Some(side) = setup.timer {
        let place = room.take(side, TIMER_W);
        let elapsed = super::style::duration(suite.timers.user.elapsed_s);
        let button = place.inset(3.0);
        let act = Act::Open(Popup::Timer);
        ui.button(button, "", ButtonLook::default(), act);
        let [name_y, value_y] = TWO_LINES.map(|y| pt(button.centre().x, area.y + y));
        let name = bold(PageCaps::LABEL, Theme::WHITE);
        ui.canvas.text(name_y, name, "Timer");
        let value = bold(PageCaps::ROW, Theme::CYAN);
        ui.canvas.text(value_y, value, &elapsed);
    }
    let sides = [(0, Side::Left), (1, Side::Right)];
    for ((index, side), there) in sides.into_iter().zip(shares.receivers) {
        if there {
            let place = room.take(side, radio_w);
            radio::nav(ui, suite, index, place.inset(INSET), look);
        }
    }
    data_fields(ui, suite, room.0, &shares.fields);
}

/// Draws those of the `asked` fields that `area` has room for.
fn data_fields(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect, asked: &[Asked]) {
    let mut spare = area.w;
    let there = asked.iter().take_while(|asked| {
        let fits = asked.wide <= spare;
        if fits {
            spare -= asked.wide;
        }
        fits
    });
    let shown: Vec<Asked> = there.copied().collect();
    let more = spare / shown.len().max(1) as f32;
    let mut rest = area;
    for Asked { place, field, wide } in shown {
        let (cell, after) = rest.split_left(wide + more);
        rest = after;
        if field == DataField::Emergency && suite.emergency_glide.active.is_some() {
            glide::button(ui, cell.inset(3.0));
            continue;
        }
        if field == DataField::Emergency {
            let look = ButtonLook::default().sized(PageCaps::LABEL);
            let act = Act::Open(Popup::Emergency);
            ui.button(cell.inset(3.0), field.label(), look, act);
            continue;
        }
        ui.hit(cell, Act::Open(Popup::Field(FieldPlace::Bar(place))));
        let [name_at, value_at] = TWO_LINES.map(|y| pt(cell.centre().x, cell.y + y));
        let mut style = bold(PageCaps::LABEL, Theme::WHITE);
        if is_alarmed(suite, field) && flash(suite.sensed.uptime_s) {
            let wide = ui.canvas.width(style, field.label()) + 6.0;
            let plate = Rect::centred(name_at, wide, 18.0);
            ui.canvas.fill(plate, Theme::YELLOW);
            style = bold(PageCaps::LABEL, Theme::BLACK);
        }
        ui.canvas
            .text_fitted(name_at, style, cell.w - 4.0, field.label());
        let shown = fields::value(suite, field);
        let shown = (shown.text.as_str(), shown.unit);
        let value = bold(PageCaps::VALUE, Theme::MAGENTA);
        forms::measured_within(ui, value_at, value, cell.w - 2.0, shown);
    }
}

/// Whether what `field` shows is dangerous, which its name tells by flashing.
fn is_alarmed(suite: &Suite, field: DataField) -> bool {
    field == DataField::Flight(FlightField::CarbonMonoxide) && suite.co_is_high()
}

/// The lines of a box in the bar that has three.
fn three_lines(area: Rect) -> [f32; 3] {
    THREE_LINES.map(|y| area.y - INSET + y)
}

/// The lines of one that has two.
fn two_lines(area: Rect) -> [f32; 2] {
    TWO_LINES.map(|y| area.y - INSET + y)
}
/// A box of the bar, split `at` pixels from its left in two that do things of their own.
fn halves(ui: &mut Ui<'_, '_, Act>, area: Rect, at: f32) -> [Rect; 2] {
    ui.canvas
        .rounded(area, 4.0, Some(Theme::PANEL), Some((1.5, Theme::EDGE)));
    let (left, right) = area.split_left(at);
    divide(ui, right);
    [left, right]
}

/// The line between what is left of `area` and `area`.
fn divide(ui: &mut Ui<'_, '_, Act>, area: Rect) {
    let [top, bottom] = [area.y + 3.0, area.bottom() - 3.0].map(|y| pt(area.x, y));
    ui.canvas.line(top, bottom, 1.5, Theme::RULE);
}
