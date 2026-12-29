//! The legs of a procedure, with all the database has on their fixes.

use sim3x_avionics::earth::{FEET_PER_METRE, LatLon};
use sim3x_avionics::navdata::{NavPoint, PointKind, ProcedureLeg};

use super::Sim3xNavDb;
use crate::airports;
use crate::procedures::{PublishedLeg, Step};

impl Sim3xNavDb {
    /// The fix of a leg of a procedure of `airport`.
    fn procedure_point(&self, airport: &str, ident: &str, kind: PointKind, at: LatLon) -> NavPoint {
        let mut point = self.describe(ident, kind, at);
        if kind == PointKind::Runway {
            point.elevation_ft = self.threshold_ft(airport, ident);
        }
        point
    }

    /// A leg as it is published, with its fix.
    pub(super) fn published_leg(&self, airport: &str, published: PublishedLeg) -> ProcedureLeg {
        let PublishedLeg { leg, kind, .. } = published;
        let fix = leg.fix();
        let point = fix.map(|fix| self.procedure_point(airport, &fix.ident, kind, fix.at));
        ProcedureLeg { leg, point }
    }

    /// A procedure of `airport` as a row of its fixes, for when its legs are not known.
    pub(super) fn row_of_fixes(
        &self,
        airport: &str,
        key: &str,
        transition: Option<&str>,
    ) -> Vec<ProcedureLeg> {
        let procedures = self.procedures.as_ref();
        let steps = procedures.map(|procedures| procedures.steps(airport, key, transition));
        let steps = steps.into_iter().flatten();
        steps.map(|step| self.straight_leg(airport, step)).collect()
    }

    /// The straight way to a fix.
    fn straight_leg(&self, airport: &str, step: Step) -> ProcedureLeg {
        let point = self.procedure_point(airport, &step.ident, step.kind, step.at);
        let mut to = ProcedureLeg::to(point, step.role);
        to.leg.altitude = step.limit;
        to
    }

    /// The height of the threshold of the runway a fix such as `RW27` stands on.
    fn threshold_ft(&self, airport: &str, fix: &str) -> Option<f64> {
        let runway = fix.strip_prefix("RW")?;
        let ends = &airports::by_code(&self.airports, airport)?.runways;
        ends.iter()
            .flat_map(|runway| &runway.ends)
            .find(|end| end.designator.as_str() == runway)
            .map(|end| f64::from(end.elevation_msl_m) * FEET_PER_METRE)
    }
}
