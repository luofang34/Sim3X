//! The lettering of the display.

use sim_glass::{FaceId, FlightCaps, Rgba8, Text};

/// Digits and labels of the flight instruments.
pub(crate) const fn flight(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Flight, size, colour)
}

/// From one letter of a unit to the next, pixels.
pub(crate) const UNIT_CELL: f32 = 9.0;

/// The unit beside a value of the flight instruments, whose letters stand equally far apart.
pub(crate) const fn unit(colour: Rgba8) -> Text {
    outside(FlightCaps::UNIT, colour).in_cells(UNIT_CELL)
}

/// What stands on the sky and the ground without a plate, to be lettered with an edge.
pub(crate) const fn outside(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::FlightBold, size, colour)
}

/// Labels and values of pages and buttons.
pub(crate) const fn bold(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Bold, size, colour)
}

/// Running text.
pub(crate) const fn plain(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Regular, size, colour)
}

/// Names that must fit narrow places.
pub(crate) const fn narrow(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Condensed, size, colour)
}

/// Pounds in a kilogram.
pub(crate) const LB_PER_KG: f64 = 2.204_622_6;

/// The see-through plate behind the tapes.
pub(crate) const TAPE: Rgba8 = Rgba8::rgba(0, 0, 0, 92);
/// The darker one behind the scales of the climb and of the vertical deviation.
pub(crate) const BESIDE: Rgba8 = Rgba8::rgba(0, 0, 0, 115);
/// The one behind the ball and the lateral deviation.
pub(crate) const GROUND: Rgba8 = Rgba8::rgba(0, 0, 0, 196);
/// The face of a round instrument.
pub(crate) const FACE: Rgba8 = Rgba8::rgba(0, 0, 0, 191);
/// The darker plate behind a readout.
pub(crate) const PLATE: Rgba8 = Rgba8::rgba(0, 0, 0, 246);
/// The edge of a readout.
pub(crate) const PLATE_EDGE: Rgba8 = Rgba8::rgba(167, 167, 167, 140);
/// The dark ground of the bars.
pub(crate) const BAR: Rgba8 = Rgba8::rgb(0, 0, 0);

/// Whether something that flashes shows now: half a second on, half off.
pub(crate) fn flash(now_s: f64) -> bool {
    now_s.rem_euclid(1.0) < 0.5
}

/// `degrees` as three digits, north being 360.
pub(crate) fn compass(degrees: f64) -> String {
    let whole = degrees.round().rem_euclid(360.0);
    let whole = if whole < 0.5 { 360.0 } else { whole };
    format!("{whole:03.0}")
}

/// `seconds` as minutes and seconds, or hours and minutes from an hour on.
pub(crate) fn duration(seconds: f64) -> String {
    let whole = seconds.max(0.0).round() as u64;
    let (hours, minutes, secs) = (whole / 3_600, whole / 60 % 60, whole % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

/// A distance with the figures that matter: tenths below a hundred miles.
pub(crate) fn distance(nm: f64) -> String {
    if nm < 99.95 {
        format!("{nm:.1}")
    } else {
        format!("{nm:.0}")
    }
}

/// The figure `text` with the sign it has a use for: none when all of it is zero, whatever was
/// rounded away.
pub(crate) fn signed(text: String) -> String {
    if text.contains(|c: char| ('1'..='9').contains(&c)) {
        return text;
    }
    text.trim_start_matches(['-', '+']).to_owned()
}
