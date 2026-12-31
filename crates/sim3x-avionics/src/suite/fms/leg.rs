//! A leg of a flight plan: how it is flown, what is at its fix, and where it came from.

use alloc::string::String;

use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_360};
use crate::legs::{End, Fix, Leg, Path, Side};
use crate::navdata::{AltitudeLimit, FixRole, NavPoint, PointKind, ProcedureKind, ProcedureLeg};

/// Where a leg of the plan came from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PointOrigin {
    /// The pilot entered it.
    #[default]
    Pilot,
    /// An airway put it there.
    Airway(String),
    /// A terminal procedure put it there.
    Procedure(ProcedureKind),
}

/// A leg of the plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanLeg {
    leg: Leg,
    /// What is known of the point at its fix. Name and place are those of the fix.
    point: Option<NavPoint>,
    /// Where it came from.
    pub origin: PointOrigin,
    /// When the crew expects to be cleared on from the hold it has made here, seconds since 1970
    /// in universal time.
    cleared_s: Option<f64>,
}

/// Course and length of a leg as it lies in a plan, whoever flies it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegFigures {
    /// Its true course or heading, degrees; none where that follows from where it begins.
    pub course_deg: Option<f64>,
    /// Nautical miles from the last place before it to its end; none where it ends at none.
    pub nm: Option<f64>,
}

impl PlanLeg {
    /// Straight to a point the pilot entered.
    #[must_use]
    pub fn to(point: NavPoint) -> Self {
        Self {
            leg: Leg::track(fix_of(&point)),
            point: Some(point),
            origin: PointOrigin::Pilot,
            cleared_s: None,
        }
    }

    /// Round the hold `leg` that the crew has made at `point`.
    pub(super) const fn held(leg: Leg, point: NavPoint, cleared_s: Option<f64>) -> Self {
        Self {
            leg,
            point: Some(point),
            origin: PointOrigin::Pilot,
            cleared_s,
        }
    }

    /// When the crew expects to be cleared on from it.
    #[must_use]
    pub const fn cleared_s(&self) -> Option<f64> {
        self.cleared_s
    }

    /// The same, put there by `origin`.
    pub(super) fn put_by(self, origin: PointOrigin) -> Self {
        Self { origin, ..self }
    }

    /// A leg of a procedure of `kind`.
    pub(in crate::suite) fn published(
        ProcedureLeg { leg, point }: ProcedureLeg,
        kind: ProcedureKind,
    ) -> Self {
        let point = leg.fix().map(|fix| {
            let known = |point: NavPoint| NavPoint {
                ident: fix.ident,
                at: fix.at,
                ..point
            };
            let unknown = || NavPoint::new(fix.ident, PointKind::Fix, fix.at);
            point.map_or_else(unknown, known)
        });
        Self {
            leg,
            point,
            origin: PointOrigin::Procedure(kind),
            cleared_s: None,
        }
    }

    /// The same flown straight to its fix. None where it has none.
    pub(super) fn straight(&self) -> Option<Self> {
        self.point.as_ref()?;
        Some(Self {
            leg: self.leg.clone().straight(),
            ..self.clone()
        })
    }

    /// How it is flown, and what ends it.
    #[must_use]
    pub const fn leg(&self) -> &Leg {
        &self.leg
    }

    /// The point at its fix. The leg ends there, begins there or goes round it.
    #[must_use]
    pub const fn point(&self) -> Option<&NavPoint> {
        self.point.as_ref()
    }

    /// The point it ends at, where it ends at one.
    #[must_use]
    pub fn ends_at(&self) -> Option<&NavPoint> {
        self.leg.ends_at().and(self.point.as_ref())
    }

    /// The place it ends at, where it ends at a point.
    #[must_use]
    pub fn place(&self) -> Option<LatLon> {
        self.ends_at().map(|point| point.at)
    }

    /// The place it ends at as far as that is known before it is flown: that of its fix, or
    /// one at a known course and distance from it.
    pub(super) fn known_end(&self) -> Option<LatLon> {
        match (self.leg.path(), self.leg.end(), self.leg.fix()) {
            (Path::Course { deg, .. }, End::Length(nm), Some(fix)) => Some(fix.at.moved(*deg, *nm)),
            _ => self.place(),
        }
    }

    /// Its length is known before it is flown. A hold ends at its fix, after as many rounds
    /// as it takes.
    pub(in crate::suite) fn has_length(&self) -> bool {
        !self.is_hold() && self.known_end().is_some()
    }

    /// A course can be held through its fix: it leads there in a straight line.
    pub(super) fn takes_a_course(&self) -> bool {
        let is_line = matches!(
            self.leg.path(),
            Path::Start | Path::Track | Path::Direct | Path::Course { .. }
        );
        is_line && *self.leg.end() == End::Fix && self.point.is_some()
    }

    /// It ends at an airport. A heading can name the one that it leads towards.
    pub(super) fn is_airport(&self) -> bool {
        self.ends_at()
            .is_some_and(|point| point.kind == PointKind::Airport)
    }

    /// The identifier of its fix, empty without one.
    #[must_use]
    pub fn ident(&self) -> &str {
        self.point.as_ref().map_or("", |point| &point.ident)
    }

    /// The altitude at its end.
    #[must_use]
    pub const fn limit(&self) -> Option<AltitudeLimit> {
        self.leg.altitude
    }

    /// What its fix is for.
    #[must_use]
    pub const fn role(&self) -> FixRole {
        self.leg.role
    }

    pub(super) const fn serve_as(&mut self, role: FixRole) {
        self.leg.role = role;
    }

    /// Its end is flown over, or the turn onto the next leg may begin before it.
    pub(super) const fn fly_over(&mut self, over: bool) {
        self.leg.overfly = over;
    }

    /// It is flown round its fix.
    #[must_use]
    pub const fn is_hold(&self) -> bool {
        matches!(self.leg.path(), Path::Hold { .. })
    }

    pub(super) const fn set_limit(&mut self, limit: Option<AltitudeLimit>) {
        self.leg.altitude = limit;
    }

    /// Forgets what the crew has set for one flight: its altitude, and when it expects to be
    /// cleared on.
    pub(super) const fn forget_flight(&mut self) {
        self.leg.altitude = None;
        self.cleared_s = None;
    }

    /// Its fix is at `point` from now on.
    pub(super) fn lead_to(&mut self, point: NavPoint) {
        self.leg = self.leg.clone().at_fix(fix_of(&point));
        self.point = Some(point);
    }

    /// The same way over the ground is flown, whatever is kept on it.
    pub(super) fn leads_as(&self, other: &Self) -> bool {
        let place = |of: &Self| of.leg.fix().map(|fix| fix.at);
        self.leg.path() == other.leg.path()
            && self.leg.end() == other.leg.end()
            && place(self) == place(other)
    }

    /// `other` is this leg in another plan, or in this one behind a change: it leads to the same
    /// point, and both belong to a procedure of the same kind or to none.
    pub(super) fn is_same(&self, other: &Self) -> bool {
        let procedure = |leg: &Self| match leg.origin {
            PointOrigin::Procedure(kind) => Some(kind),
            _ => None,
        };
        procedure(self) == procedure(other)
            && self.ident() == other.ident()
            && self.role() == other.role()
            && self.is_hold() == other.is_hold()
            && self.ends_at().is_some() == other.ends_at().is_some()
            && (self.point.is_some() || self.leads_as(other))
    }

    /// It can be navigated by.
    pub(super) fn is_sound(&self) -> bool {
        let of_fix = self.point.as_ref().map(fix_of);
        let is_known = self.cleared_s.is_none_or(f64::is_finite);
        self.leg.is_sound() && is_known && of_fix.as_ref() == self.leg.fix()
    }

    /// Course and length behind the place `from`, where the leg before `ended` or, if it
    /// ended at none, one before that.
    pub(in crate::suite) fn figures(&self, from: Option<LatLon>, ended: bool) -> LegFigures {
        let ends = from.zip(self.place());
        let straight_nm = ends.map(|(from, to)| from.distance_nm(to));
        let (course_deg, nm) = match *self.leg.path() {
            Path::Start | Path::Track | Path::Direct => {
                let course = ends.filter(|_| ended);
                (course.map(|(from, to)| from.course_deg(to)), straight_nm)
            }
            Path::Course { deg, .. } => match *self.leg.end() {
                End::Length(nm) => (Some(deg), Some(nm)),
                _ => (Some(deg), straight_nm),
            },
            Path::Heading { deg } => (Some(deg), None),
            Path::Arc { centre, turn, .. } => {
                let along = ends.map(|(from, to)| along(centre, turn, [from, to]));
                (along.map(|(course, _)| course), along.map(|(_, nm)| nm))
            }
            Path::Hold { inbound_deg, .. } => (Some(inbound_deg), None),
            Path::Reversal { .. } => (None, None),
        };
        LegFigures { course_deg, nm }
    }
}

/// The true course an arc begins on, and its length.
fn along(centre: LatLon, turn: Side, [from, to]: [LatLon; 2]) -> (f64, f64) {
    let round_deg = wrap_360(turn.sign() * (centre.course_deg(to) - centre.course_deg(from)));
    let tangent_deg = wrap_360(from.course_deg(centre) - turn.sign() * 90.0);
    (tangent_deg, centre.distance_nm(to) * round_deg.to_radians())
}

pub(super) fn fix_of(point: &NavPoint) -> Fix {
    Fix {
        ident: point.ident,
        at: point.at,
    }
}
