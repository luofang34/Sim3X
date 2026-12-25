//! The engine strip beside the flight instruments.

use sim_glass::{
    Align, Canvas, GroupId, LayerId, Lost, PageCaps, Point, Rect, Rgba8, Theme, Ui, polar, pt,
};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::{BandKind, ExhaustProbes, Gauge};
use sim3x_avionics::suite::settings::Side;

mod scale;

pub(crate) use scale::{BAND, LINE, Run, Scale, band_colour, column, upright};

use super::View;
use super::act::{Act, Page};
use super::style::{BAR, bold, flash};

/// Width of the strip.
pub(crate) const WIDTH: f32 = 158.0;
/// Radius of a dial, and where the middles of the two are in the strip.
const DIAL: f32 = 69.5;
const DIALS: [Point; 2] = [pt(81.0, 79.5), pt(81.0, 231.0)];
/// Where the scale of a bar begins and ends, from the strip's left edge.
const ENDS: [f32; 2] = [12.0, 153.0];
/// How far down the strip each bar is lettered. One that values point at from both sides
/// takes more room.
const ROWS: [f32; 7] = [328.5, 380.5, 432.5, 484.5, 536.5, 588.5, 645.5];

/// What lean assist draws in.
pub(crate) const PEAK: Rgba8 = Theme::CYAN;

/// How far a temperature is from a peak: above it with a sign, as below it.
pub(crate) fn deviation(above_f: f64) -> String {
    let whole = above_f.round() as i64;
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

/// A round gauge: a ring with its bands inside, a needle, its name and its value.
fn round(
    c: &mut Canvas<'_>,
    centre: Point,
    gauge: &Gauge,
    (name, value, now_s): (&str, Option<f64>, f64),
) {
    const START: f32 = -145.0;
    const SWEEP: f32 = 243.0;
    let angle = |v: f64| (START + SWEEP * gauge.fraction(v) as f32).to_radians();
    scale::dial(c, centre, DIAL, gauge, angle);
    let corner = pt(centre.x + DIAL, centre.y + 21.0);
    let right = |size: f32, colour| bold(size, colour).right();
    let named = right(PageCaps::LABEL, Theme::WHITE);
    let Some(value) = value else {
        let side = DIAL * 2.0 + 2.0;
        c.lost(Rect::centred(centre, side, side), Lost::GAUGE, |c| {
            scale::dial(c, centre, DIAL, gauge, angle);
        });
        c.text(pt(corner.x - 3.0, corner.y), named, name);
        return;
    };
    c.text(corner, named, name);
    let (colour, hidden) = judged(gauge, value, now_s);
    let to = angle(value);
    let end = polar(centre, DIAL - 6.5, to);
    let beside = |from: Point, far: f32| polar(from, far, to + std::f32::consts::FRAC_PI_2);
    let needle = [
        beside(end, 0.6),
        beside(centre, 4.2),
        beside(centre, -4.2),
        beside(end, -0.6),
    ];
    c.polygon(&needle, Theme::WHITE);
    c.disc(centre, 4.2, Theme::WHITE);
    if !hidden {
        let style = right(PageCaps::VALUE, colour).of(GroupId::Engine);
        let below = pt(corner.x + 0.5, centre.y + 42.0);
        c.text(below, style, &format!("{value:.0}"));
    }
}

/// How a bar gauge is lettered.
#[derive(Clone, Copy)]
struct BarLook<'a> {
    name: &'a str,
    /// Figures after the point.
    decimals: usize,
    /// The value at the peak that lean assist found.
    peak: Option<f64>,
    /// How far above that peak the value is, lettered in its place.
    above: Option<f64>,
}

impl<'a> BarLook<'a> {
    const fn new(name: &'a str, decimals: usize) -> Self {
        Self {
            name,
            decimals,
            peak: None,
            above: None,
        }
    }
}

/// A bar gauge: a scale with a pointer for each value. A single value is lettered beside the
/// name; two point from above and below.
fn bar(
    c: &mut Canvas<'_>,
    at: Point,
    gauge: &Gauge,
    look: BarLook<'_>,
    values: &[(Option<f64>, &str)],
    now_s: f64,
) {
    let both = values.len() > 1;
    let [left, right] = ENDS.map(|x| at.x + x);
    let top = at.y;
    let down = if both { 24.0 } else { 18.5 };
    let scale = Scale {
        band: Rect::new(left, top + down, right - left, scale::BAND),
        run: Run::Level,
        both,
    };
    title(c, pt(left, top), look);
    scale.draw(c, gauge);
    // Each of two values has its own half, beneath the pointer of the other.
    for (index, _) in (0_u8..).zip(values).filter(|(_, shown)| shown.0.is_none()) {
        let part = scale.share(index, values.len());
        c.lost(part, Lost::GAUGE, |c| scale.draw(c, gauge));
    }
    for (index, (value, letter)) in values.iter().enumerate() {
        let Some(value) = *value else { continue };
        let (colour, hidden) = judged(gauge, value, now_s);
        let body = if hidden { Theme::RED } else { Theme::WHITE };
        scale.point(c, (gauge, value), index > 0, (body, letter));
        if !both && !hidden {
            let (text, colour) = look.above.map_or_else(
                || (format!("{value:.*}", look.decimals), colour),
                |above| (deviation(above), PEAK),
            );
            let style = bold(PageCaps::LABEL, colour).right().of(GroupId::Engine);
            c.text(pt(right - 1.0, top), style, &text);
        }
    }
    if let Some(peak) = look.peak {
        hollow(c, pt(scale.at(gauge, peak), scale.band.bottom()));
    }
}

/// The name of a bar gauge, with the sign of a difference before it while its value is one.
fn title(c: &mut Canvas<'_>, left: Point, look: BarLook<'_>) {
    let (from, colour) = if look.above.is_some() {
        (delta(c, left, PageCaps::LABEL), PEAK)
    } else {
        (left.x, Theme::WHITE)
    };
    let style = bold(PageCaps::LABEL, colour).left();
    c.text(pt(from, left.y), style, look.name);
}

/// The sign of a difference from the peak, `size` as the letters beside it, which have none
/// of their own. Its left is at `left`; returns where the next letter begins.
pub(crate) fn delta(c: &mut Canvas<'_>, left: Point, size: f32) -> f32 {
    let (wide, half) = (size * 0.8, size * 0.36);
    let corners = [
        pt(left.x + wide / 2.0, left.y - half),
        pt(left.x + wide, left.y + half),
        pt(left.x, left.y + half),
    ];
    c.outline(&corners, size * 0.14, PEAK);
    left.x + wide + size * 0.16
}

/// The hollow pointer at a peak, above a scale and pointing down at `tip`.
fn hollow(c: &mut Canvas<'_>, tip: Point) {
    let corners = [
        tip,
        pt(tip.x - 8.0, tip.y - 14.0),
        pt(tip.x + 8.0, tip.y - 14.0),
    ];
    c.outline(&corners, 4.0, Theme::BLACK);
    c.outline(&corners, 2.0, PEAK);
}

/// The hottest of several readings, and which cylinder it is.
pub(crate) fn hottest(readings: &[Option<f64>]) -> Option<(usize, f64)> {
    readings
        .iter()
        .enumerate()
        .filter_map(|(index, value)| Some((index, (*value)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The cylinder whose exhaust temperature the strip shows, its gauge and how it is
/// lettered: the hottest, or while lean assist is on the one nearest to its own peak.
fn exhaust(suite: &Suite) -> (Option<(usize, f64)>, &Gauge, BarLook<'static>) {
    let sensors = &suite.sensed.engine;
    let gauge = &suite.aircraft.engine.egt;
    let name = match suite.aircraft.engine.probes.exhaust() {
        ExhaustProbes::Cylinders(_) => "EGT °F",
        ExhaustProbes::TurbineInlet => "TIT °F",
    };
    let lean = suite.engine.lean.as_ref();
    let nearest = lean.and_then(|lean| lean.nearest_peak(sensors));
    if let Some((index, above)) = nearest {
        let now = sensors.egt_f.get(index).copied().flatten();
        let look = BarLook {
            peak: now.map(|now| now - above),
            above: Some(above),
            ..BarLook::new(name, 0)
        };
        return (now.map(|now| (index, now)), gauge, look);
    }
    (hottest(&sensors.egt_f), gauge, BarLook::new(name, 0))
}

/// The gauges of the hottest head and of the exhaust in their two places, each with the number
/// of its cylinder. What the engine does not measure has none.
fn temperatures(c: &mut Canvas<'_>, suite: &Suite, places: [Point; 2], now_s: f64) {
    let limits = &suite.aircraft.engine;
    let probes = &limits.probes;
    let heads = hottest(&suite.sensed.engine.cht_f);
    let heads = (heads, &limits.cht, BarLook::new("CHT °F", 0));
    let numbered = probes.exhaust() != ExhaustProbes::TurbineInlet;
    let gauges = [
        (probes.heads(), true, heads),
        (probes.exhausts(), numbered, exhaust(suite)),
    ];
    let measured = places.into_iter().zip(gauges);
    for (place, (_, numbered, (value, gauge, look))) in measured.filter(|(_, of)| of.0 > 0) {
        let cylinder = value.filter(|_| numbered);
        let cylinder = cylinder.map_or(String::new(), |(n, _)| (n + 1).to_string());
        let shown = [(value.map(|(_, v)| v), cylinder.as_str())];
        bar(c, place, gauge, look, &shown, now_s);
    }
}

/// Draws the strip. Pressing it opens the engine page.
pub(crate) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let (suite, now_s) = (view.suite, view.now_s);
    ui.canvas.layer(LayerId::Background);
    ui.canvas.fill(area, BAR);
    ui.canvas.layer(LayerId::Tapes);
    ui.hit(area, Act::Show(Page::Engine));
    let sensors = &suite.sensed.engine;
    let limits = &suite.aircraft.engine;
    let c = &mut *ui.canvas;
    let [upper, lower] = DIALS.map(|at| pt(area.x + at.x, area.y + at.y));
    let manifold = ("MAN IN", sensors.manifold_inhg, now_s);
    round(c, upper, &limits.manifold, manifold);
    let rpm = sensors.rpm.map(|rpm| (rpm / 10.0).round() * 10.0);
    round(c, lower, &limits.rpm, ("RPM", rpm, now_s));
    let [flow, oil, heat, head, gas, fuel, volts] = ROWS.map(|y| pt(area.x, area.y + y));
    let look = BarLook {
        peak: suite.engine.flow_at_peak_gph(),
        ..BarLook::new("FUEL GPH", 1)
    };
    let value = [(suite.engine.flow_gph(sensors), "")];
    bar(c, flow, &limits.fuel_flow, look, &value, now_s);
    let look = BarLook::new("OIL PSI", 0);
    let value = [(sensors.oil_psi, "")];
    bar(c, oil, &limits.oil_pressure, look, &value, now_s);
    let look = BarLook::new("OIL °F", 0);
    let value = [(sensors.oil_f, "")];
    bar(c, heat, &limits.oil_temperature, look, &value, now_s);
    temperatures(c, suite, [head, gas], now_s);
    let tanks = [(sensors.fuel_left_gal, "L"), (sensors.fuel_right_gal, "R")];
    let look = BarLook::new("FUEL QTY", 0);
    bar(c, fuel, &limits.fuel, look, &tanks, now_s);
    let look = BarLook::new("VOLTS", 1);
    bar(c, volts, &limits.volts, look, &[(sensors.volts, "")], now_s);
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
