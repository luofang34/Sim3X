//! The temperatures of an engine whose cylinders do not each have both probes, or are few: the
//! heads on a graph, and the exhaust on a gauge beside it.

use sim_glass::{Canvas, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;

use super::super::super::View;
use super::super::super::act::Act;
use super::super::super::eis::{PEAK, delta, hottest};
use super::super::super::style::bold;
use super::temperature::{FAINT, Graph, head, scale};
use super::{Reading, upright};

/// Width of the gauge of the exhaust beside a graph, with one figure and with two.
const GAUGE_PX: [f32; 2] = [72.0, 92.0];
/// The line down from a head's temperature to the number of its cylinder.
const DOWN: Rgba8 = Rgba8::rgb(66, 70, 75);

/// Draws them.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let probes = &view.suite.aircraft.engine.probes;
    let [on_heads, in_exhaust] = [probes.heads(), probes.exhausts()].map(|count| count > 0);
    let [one, two] = GAUGE_PX;
    let wide = if probes.exhausts() == 2 { two } else { one };
    let (graph, gauge) = area.split_left(area.w - wide);
    if on_heads {
        heads(ui.canvas, view, if in_exhaust { graph } else { area });
    }
    if in_exhaust {
        exhaust(ui.canvas, view, if on_heads { gauge } else { area });
    }
}

/// The temperature of each head as a line on a graph, with its figure above.
fn heads(c: &mut Canvas<'_>, view: &View<'_>, area: Rect) {
    let limits = &view.suite.aircraft.engine;
    let label = bold(PageCaps::LABEL, Theme::WHITE);
    let graph = Graph::of(area, 16.0, limits.probes.heads().into());
    let (plot, top) = (graph.plot, area.y + 19.0);
    c.text(pt(area.x, top), label.left(), "CHT");
    c.text(pt(area.right() - 2.0, top), label.right(), "°F");
    scale(c, &graph, limits);
    let measured = (0..limits.probes.heads()).zip(view.suite.sensed.engine.cht_f);
    for (index, cht_f) in measured {
        let shown = graph.head(index.into(), cht_f);
        let foot = plot.bottom() - 9.0;
        c.line(pt(shown.x, plot.y), pt(shown.x, foot - 8.0), 1.0, DOWN);
        let number = index.saturating_add(1).to_string();
        c.text(pt(shown.x, foot), bold(PageCaps::SMALL, FAINT), &number);
        head(c, (plot, top), limits, &shown, view.now_s);
    }
}

/// What the gauge of the exhaust shows: both of two cylinders, or else the hottest, and while
/// lean assist has found a peak the one that is nearest to its own.
fn readings(suite: &Suite) -> Vec<Reading<'static>> {
    let sensors = &suite.sensed.engine;
    let lean = suite.engine.lean.as_ref();
    let peak = |index: usize| lean?.cylinders.get(index)?.peak_f;
    if suite.aircraft.engine.probes.exhausts() == 2 {
        let both = ["1", "2"].into_iter().zip(sensors.egt_f).enumerate();
        let both = both.map(|(index, (letter, value))| Reading {
            above: value.zip(peak(index)).map(|(now, peak)| now - peak),
            peak: peak(index),
            ..Reading::plain(value, letter)
        });
        return both.collect();
    }
    let nearest = lean.and_then(|lean| lean.nearest_peak(sensors));
    let Some((index, above)) = nearest else {
        let hottest = hottest(&sensors.egt_f).map(|(_, value)| value);
        return vec![Reading::plain(hottest, "")];
    };
    let first = lean.and_then(|lean| peak(lean.first()?.into()));
    vec![Reading {
        above: Some(above),
        peak: first,
        ..Reading::plain(sensors.egt_f.get(index).copied().flatten(), "")
    }]
}

/// The temperature of the exhaust on an upright gauge, or how far it is from its peak.
fn exhaust(c: &mut Canvas<'_>, view: &View<'_>, area: Rect) {
    let limits = &view.suite.aircraft.engine;
    let readings = readings(view.suite);
    let name = format!("{} °F", limits.probes.exhaust_name());
    let (middle, y) = (area.centre().x, area.y + 17.0);
    if readings.iter().any(|reading| reading.above.is_some()) {
        let style = bold(PageCaps::LABEL, PEAK);
        let wide = c.width(style, &name) + PageCaps::LABEL;
        let left = delta(c, pt(middle - wide / 2.0, y), PageCaps::LABEL, PEAK);
        c.text(pt(left, y), style.left(), &name);
    } else {
        c.text(pt(middle, y), bold(PageCaps::LABEL, Theme::WHITE), &name);
    }
    upright(c, area, &limits.egt, 0, &readings, view.now_s);
}
