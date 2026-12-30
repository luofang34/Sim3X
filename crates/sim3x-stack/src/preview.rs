//! What the navigator shows of a way before it is flown: its points and a map with its line
//! (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

mod drawn;

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::array;
use core::iter::once;

use sim3x_avionics::Suite;
use sim3x_avionics::legs::{About, Path};
use sim3x_avionics::navdata::{NavDb, ProcedureKind};
use sim3x_avionics::suite::fms::{Catalog, FlightPlan, Navigation, PlanLeg, PlanLines};
use sim3x_navigator::{Hold, PointName, Preview, PreviewOf, PreviewRow, RowKind, Text};

use crate::Stack;
use crate::plan::{begins, course, fix_in_row, hold_at, ident_at, row_kind};
use crate::procedures::{self, key_of};
use crate::stations::{Here, Stations};

use drawn::Drawn;
pub(crate) use drawn::KeptMap;

impl Stations {
    /// The [picture](sim3x_navigator::Navigator::preview) that the navigator in `stack` shows,
    /// whose plan is that of `suite`.
    pub(crate) fn preview(
        &mut self,
        stack: &Stack,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> Option<Preview> {
        let own = stack.navigator.as_ref()?;
        let unit = &own.main.unit;
        let asked = unit.preview()?;
        let flown = &suite.fms.navigator.flown;
        let (way, asides) = if asked.of == PreviewOf::Plan {
            (flown, &[][..])
        } else {
            let plans = own.stored.plans();
            let kept = self.way.take();
            let kept = kept.filter(|kept| kept.is_still(asked.of, plans));
            let looked = kept.or_else(|| Looked::at(asked.of, plans, suite, db))?;
            let looked = self.way.insert(looked);
            for way in once(&mut looked.way).chain(&mut looked.asides) {
                suite.keep_lines_along(way);
            }
            (&looked.way, looked.asides.as_slice())
        };
        let rows: Vec<PreviewRow> = rows(way, suite).collect();
        let is_plan = matches!(
            asked.of,
            PreviewOf::Plan | PreviewOf::Stored(_) | PreviewOf::Waypoint(_)
        );
        let plan = is_plan.then_some(&way.plan);
        let listed = plan.map(|plan| listed(plan, &rows));
        let listed = listed.as_ref().unwrap_or(&rows);
        let mut wanted = listed.iter().skip(asked.from).copied();
        let shown = array::from_fn(|_| wanted.next());
        let count = listed.len();
        let procedures = plan.map(|plan| procedures::of(plan).loaded);
        let lines = once(way).chain(asides).map(|way| suite.lines_along(way));
        let lines: Vec<PlanLines> = lines.collect();
        let kept = self.map.0.as_ref();
        if !kept.is_some_and(|kept| kept.fits(asked, &rows, &lines)) {
            let points = asides
                .iter()
                .map(|aside| self::rows(aside, suite).collect());
            let points = once(rows).chain(points).collect();
            let drawn = Drawn::new(way, asides, asked, (points, lines));
            self.map = KeptMap(drawn.map(Arc::new));
        }
        Some(Preview {
            of: asked.of,
            count,
            from: asked.from,
            rows: shown,
            procedures: procedures.unwrap_or_default(),
            map: self.map.0.as_ref()?.with(Here::of(unit)),
        })
    }
}

/// A way that is no plan of the suite, kept so that the databases are not asked again in every
/// step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Looked {
    of: PreviewOf,
    way: Navigation,
    /// The ways to it over the transitions that the crew has not chosen (fig. 6-20).
    asides: Vec<Navigation>,
}

impl Looked {
    /// What `of` is, with the plans in `catalog`. A procedure leads as the navigator would load it
    /// that flies the plan of `suite`, and a hold as it would fly it. None for a plan or a waypoint
    /// that is not there.
    fn at(of: PreviewOf, catalog: &Catalog, suite: &Suite, db: &dyn NavDb) -> Option<Self> {
        let flown = &suite.fms.navigator.flown;
        let mut asides = Vec::new();
        let way = match of {
            PreviewOf::Plan => return None,
            PreviewOf::Stored(number) => {
                // Its lines are those of the unit that would fly it, round holds and arcs.
                let mut way = flown.emptied();
                way.plan = catalog.plan(number).ok()?.clone();
                way
            }
            PreviewOf::Airway {
                airway,
                entry,
                exit,
            } => {
                let ends = [entry.ident.as_str(), exit.as_str()];
                along(airway.as_str(), ends, db)
            }
            PreviewOf::Procedure(chosen) => {
                let (airport, key) = (chosen.airport.as_str(), key_of(&chosen));
                let transition = chosen.transition.as_ref().map(Text::as_str);
                let way = flown.along_procedure((airport, &key), transition, db);
                let way = way.unwrap_or_default();
                asides = asides_of(&way, (airport, &key), transition, (flown, db));
                way
            }
            PreviewOf::Hold(at, hold) => {
                // The picture has no reminder, so it needs no clock.
                let hold = Hold {
                    cleared_min: None,
                    ..hold
                };
                let (point, how) = hold_at((at, hold), &flown.plan, (suite, None), db).ok()?;
                flown.round_hold(point, how, db).ok()?
            }
            PreviewOf::Waypoint(waypoint) => {
                let mut way = flown.emptied();
                let point = crate::stations::find(waypoint, &flown.plan, &suite.fms, db)?;
                way.plan.legs.push(PlanLeg::to(point));
                way
            }
        };
        Some(Self { of, way, asides })
    }

    /// Whether it is what `of` is now. The crew can change a plan in `catalog`.
    fn is_still(&self, of: PreviewOf, catalog: &Catalog) -> bool {
        let is_plan = |number| {
            catalog
                .plan(number)
                .is_ok_and(|plan| *plan == self.way.plan)
        };
        self.of == of && !matches!(of, PreviewOf::Stored(number) if !is_plan(number))
    }
}

/// The ways to `way` over the other transitions of an approach than the one that is `chosen`, each
/// as far as the first point that it shares with it.
fn asides_of(
    way: &Navigation,
    (airport, key): (&str, &str),
    chosen: Option<&str>,
    (flown, db): (&Navigation, &dyn NavDb),
) -> Vec<Navigation> {
    let head = db.procedure_head(airport, key);
    let head = head.filter(|head| head.kind == ProcedureKind::Approach);
    let others = head.map(|head| head.transitions).unwrap_or_default();
    let others = others.iter().map(String::as_str);
    let others = others.filter(|other| chosen != Some(*other));
    let along = |other| {
        let mut aside = flown
            .along_procedure((airport, key), Some(other), db)
            .ok()?;
        let place = |leg: &PlanLeg| leg.ends_at().map(|point| (point.ident, point.at));
        let is_shared = |leg: &PlanLeg| {
            let mut points = way.plan.legs.iter().filter_map(place);
            place(leg).is_some_and(|own| points.any(|point| point == own))
        };
        let joins = aside.plan.legs.iter().position(is_shared)?;
        aside.plan.legs.truncate(joins.saturating_add(1));
        (joins > 0).then_some(aside)
    };
    others.filter_map(along).collect()
}

/// The way along `airway` between its points `ends`.
fn along(airway: &str, [entry, exit]: [&str; 2], db: &dyn NavDb) -> Navigation {
    let mut way = Navigation::default();
    let points = db.airway(airway, entry, exit).into_iter();
    way.plan.legs = points.map(PlanLeg::to).collect();
    way
}

fn rows<'a>(way: &'a Navigation, suite: &'a Suite) -> impl Iterator<Item = PreviewRow> + 'a {
    let active = way.active_index();
    let legs = way.plan.legs.iter().enumerate();
    legs.map(move |(place, leg)| PreviewRow {
        ident: ident_at(&way.plan, place, suite).unwrap_or(PointName::EMPTY),
        kind: row_kind(leg),
        fix: fix_in_row(&way.plan, place),
        course: course(leg),
        is_arc: is_arc(leg),
        is_active: active == Some(place),
    })
}

/// The `points` of `plan` with a row before those of each of its procedures.
fn listed(plan: &FlightPlan, points: &[PreviewRow]) -> Vec<PreviewRow> {
    let begins = begins(plan);
    let points = points.iter().enumerate();
    let rows = points.flat_map(|(place, point)| {
        let here = begins
            .into_iter()
            .filter(move |(_, begin)| *begin == Some(place));
        here.map(|(kind, _)| head(kind)).chain(once(*point))
    });
    rows.collect()
}

/// The row of a procedure. What that is called is told by itself.
const fn head(kind: sim3x_navigator::ProcedureKind) -> PreviewRow {
    PreviewRow {
        ident: PointName::EMPTY,
        kind: RowKind::Procedure(kind),
        fix: None,
        course: None,
        is_arc: false,
        is_active: false,
    }
}

/// Whether `leg` leads round a station.
fn is_arc(leg: &PlanLeg) -> bool {
    matches!(
        leg.leg().path(),
        Path::Arc {
            about: About::Station,
            ..
        }
    )
}
