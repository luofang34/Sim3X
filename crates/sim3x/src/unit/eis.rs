//! The engine strip beside the flight instruments.

use sim_glass::{Align, Canvas, LayerId, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::aircraft::{Aircraft, BandKind, Gauge, StripPart};
use sim3x_avionics::suite::settings::Side;

mod bar;
mod columns;
mod dial;
mod places;
mod scale;
mod shown;

pub(crate) use scale::{BAND, LINE, Run, Scale, band_colour, column, upright};

use super::View;
use super::act::{Act, Page};
use super::style::{BAR, bold, flash};
use places::{Across, places};

/// This display carries the strip, as every one built here does.
pub(crate) const ABOARD: bool = true;

/// What lean assist draws in, and the column of an exhaust that has peaked, at its edges and
/// along its middle.
pub(crate) const PEAK: Rgba8 = Theme::CYAN;
pub(crate) const PEAKED: [Rgba8; 2] = [Rgba8::rgb(0, 160, 155), PEAK];

/// Width of the strip in `aircraft`.
pub(crate) fn width(aircraft: &Aircraft) -> f32 {
    Across::of(&aircraft.strip).width
}

/// A difference with its sign, a plus as well as a minus: that of a temperature from its peak,
/// or the current into the battery or out of it.
pub(crate) fn deviation(from_zero: f64) -> String {
    let whole = from_zero.round() as i64;
    if whole == 0 {
        "0".to_owned()
    } else {
        format!("{whole:+}")
    }
}

/// A value's colour, and whether its flashing hides it now.
pub(crate) fn judged(gauge: &Gauge, value: f64, now_s: f64) -> (Rgba8, bool) {
    match gauge.judge(value) {
        BandKind::Warning => (Theme::RED, flash(now_s * 2.0)),
        BandKind::Caution => (Theme::YELLOW, false),
        _ => (Theme::WHITE, false),
    }
}

/// The sign of a difference from the peak, `size` as the letters beside it, which have none
/// of their own. Its left is at `left`; returns where the next letter begins.
pub(crate) fn delta(c: &mut Canvas<'_>, left: Point, size: f32, colour: Rgba8) -> f32 {
    let (wide, half) = (size * 0.8, size * 0.36);
    let corners = [
        pt(left.x + wide / 2.0, left.y - half),
        pt(left.x + wide, left.y + half),
        pt(left.x, left.y + half),
    ];
    c.outline(&corners, size * 0.14, colour);
    left.x + wide + size * 0.16
}

/// The hottest of several readings, and which cylinder it is.
pub(crate) fn hottest(readings: &[Option<f64>]) -> Option<(usize, f64)> {
    readings
        .iter()
        .enumerate()
        .filter_map(|(index, value)| Some((index, (*value)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Draws the strip as the aircraft has it. Pressing it opens the engine page.
pub(crate) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let (suite, now_s) = (view.suite, view.now_s);
    ui.canvas.layer(LayerId::Background);
    ui.canvas.fill(area, BAR);
    ui.canvas.layer(LayerId::Tapes);
    ui.hit(area, Act::Show(Page::Engine));
    let c = &mut *ui.canvas;
    let strip = &suite.aircraft.strip;
    let across = Across::of(strip);
    let tanks = (&suite.aircraft.engine.fuel, &suite.sensed.engine);
    let shown = |value| shown::shown(suite, value);
    for (part, place) in places(strip, area) {
        match part {
            StripPart::Dial(value) => {
                if let Some(shown) = shown(value) {
                    dial::draw(c, place, across.dial, &shown, now_s);
                }
            }
            StripPart::Bar(value) => {
                if let Some(shown) = shown(value) {
                    bar::draw(c, place, across, &shown, now_s);
                }
            }
            StripPart::Text(value) => {
                if let Some(shown) = shown(value) {
                    bar::text(c, place, across, &shown, now_s);
                }
            }
            StripPart::TanksTogether => bar::together(c, place, across, tanks, now_s),
            StripPart::TanksApart => bar::apart(c, place, across, tanks, now_s),
            StripPart::Cylinders => columns::draw(c, place, across, suite, now_s),
        }
    }
    let inner = if suite.settings.display.engine_side == Side::Left {
        area.right() - 1.0
    } else {
        area.x + 1.0
    };
    c.line(
        pt(inner, area.y),
        pt(inner, area.bottom()),
        2.0,
        Theme::RULE,
    );
}

/// A name and a value on one line.
pub(crate) fn line(c: &mut Canvas<'_>, r: Rect, name: &str, value: &str, unit: &str) {
    let y = r.centre().y;
    c.text(pt(r.x, y), bold(PageCaps::LABEL, Theme::LABEL).left(), name);
    c.runs(
        pt(r.right(), y),
        Align::Right,
        &[
            (bold(PageCaps::ROW, Theme::WHITE), value),
            (bold(PageCaps::UNIT, Theme::LABEL), unit),
        ],
    );
}
