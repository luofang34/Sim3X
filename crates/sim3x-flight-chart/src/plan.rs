//! The lines and the points of a plan.

use sim3x_avionics::legs::Segment;
use sim3x_avionics::navdata::NavPoint;
use sim3x_avionics::suite::fms::{self, LegLine, Navigation, PlanLines};
use sim3x_chart::route::{Leg, Mark, Phase, Stroke};

/// The legs whose `lines` the suite has worked out.
#[must_use]
pub fn legs(lines: &PlanLines) -> Vec<Leg<'_>> {
    lines.iter().map(leg).collect()
}

/// The points of the plan of `way`, and the one flown direct to that is not in it. Whether each is
/// that of the leg being flown.
pub fn points(way: &Navigation) -> impl Iterator<Item = (bool, &NavPoint)> {
    let flown = way.leg.as_ref().and_then(|leg| leg.to.point());
    let direct = flown.filter(|_| way.active_index().is_none());
    let points = way.plan.points().chain(direct);
    points.map(move |point| {
        let is_flown = |flown: &NavPoint| flown.ident == point.ident && flown.at == point.at;
        (flown.is_some_and(is_flown), point)
    })
}

/// The airport that the flight of `way` leads to, or without one the `nearest`. Its runways have
/// their centre lines extended.
pub fn led_to<'a>(way: &'a Navigation, nearest: Option<&'a NavPoint>) -> Option<&'a NavPoint> {
    let direct = way.leg.iter().filter_map(|leg| leg.to.point());
    let points = way.plan.points().chain(direct);
    points.filter(|point| point.is_airport()).last().or(nearest)
}

const fn mark(mark: fms::Mark) -> Mark {
    match mark {
        fms::Mark::Line => Mark::Line,
        fms::Mark::Dots => Mark::Dots,
        fms::Mark::Arrows => Mark::Arrows,
        fms::Mark::Inbound => Mark::Inbound,
        fms::Mark::Heading => Mark::Heading,
    }
}

const fn phase(phase: fms::Phase) -> Phase {
    match phase {
        fms::Phase::Flown => Phase::Flown,
        fms::Phase::Active => Phase::Active,
        fms::Phase::Ahead => Phase::Ahead,
        fms::Phase::Missed => Phase::Missed,
    }
}

fn leg(line: &LegLine) -> Leg<'_> {
    let strokes = line.strokes.iter().map(|stroke| Stroke {
        mark: mark(stroke.mark),
        phase: phase(stroke.phase),
        pieces: &stroke.pieces,
    });
    let end = line.pieces.last().map(Segment::end);
    Leg {
        strokes: strokes.collect(),
        open_end: end.zip(line.plate),
        is_active: line.is_active,
    }
}
