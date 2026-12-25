//! The room on a map that its symbols leave.

mod plates;

use std::collections::BTreeMap;

use sim_glass::{Faces, MapProjection, Point, Rect, pt};

use sim3x_avionics::navdata::NavPoint;

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::terrain;
use super::names::Name;
use super::{airports, names, points};

pub(crate) use plates::Plates;

/// The room that the symbols of a map, their names and the numbers of runways leave for
/// other lettering, and the names of airports.
#[derive(Debug, Clone, Default)]
pub(crate) struct Room {
    inside: Rect,
    taken: Plates,
    /// The names of the plan. They are drawn over all others, so none may stand beneath one.
    plan: Plates,
    /// The names of airports that stand there, by the airports' identifiers.
    names: BTreeMap<String, Name>,
    /// What lies over the map.
    covered: Option<Rect>,
    /// The identifiers beneath it that have no other place yet.
    hidden: Vec<Ident>,
    /// The symbols whose identifiers cannot stand above them, and where they stand instead.
    aside: Vec<(Point, Option<Point>)>,
}

/// The identifier of a point on the map.
#[derive(Debug, Clone, Copy)]
struct Ident {
    /// The middle of the point's symbol.
    at: Point,
    /// What it covers above the symbol, where it stands unless something lies over it.
    usual: Rect,
    /// Its width and height elsewhere.
    size: [f32; 2],
}

/// From the middle of a symbol to what is lettered beside it, pixels.
const BESIDE: f32 = 15.0;

/// The points of the plan and the one flown to, as they are lettered in `faces`.
fn planned(view: &View<'_>, map: &MapProjection, faces: Option<&Faces>) -> Vec<Ident> {
    let fms = &view.suite.fms;
    let direct = fms.leg.iter().filter_map(|leg| leg.to.point());
    let points = fms.plan.points().chain(direct);
    let idents = points.map(|point| {
        let at = map.project(point.at.lat_deg, point.at.lon_deg);
        let usual = points::plan_plate(at, &point.ident, faces);
        Ident {
            at,
            usual,
            size: [usual.w, usual.h],
        }
    });
    idents.collect()
}

/// The points round the map that have symbols of their own.
fn others(view: &View<'_>, map: &MapProjection) -> Vec<Ident> {
    let around = &view.cache.around;
    let shows = Shows::on(view, map);
    let airports = around.marks.iter();
    let airports = airports.map(|mark| (&mark.point, names::airport_cap(mark)));
    let navaids = around.navaids.iter();
    let navaids = navaids.map(|mark| (&mark.point, names::NAVAID_CAP));
    let places = around.fixes.iter().chain(&view.suite.fms.user_points);
    let places = places.map(|point| (point, names::PLACE_CAP));
    let ident = |(point, cap): (&NavPoint, f32)| {
        let at = map.project(point.at.lat_deg, point.at.lon_deg);
        let cap = names::chosen(&shows, point.kind, cap);
        let wide = names::wide(&point.ident, cap);
        Ident {
            at,
            // From the highest letters over a symbol to those nearest to one.
            usual: Rect::new(at.x - wide / 2.0, at.y - 34.0, wide, 26.0),
            size: [wide, cap + 4.0],
        }
    };
    airports.chain(navaids).chain(places).map(ident).collect()
}

/// Whether two places share anything.
pub(super) fn overlap(a: &Rect, b: &Rect) -> bool {
    a.right() > b.x && b.right() > a.x && a.bottom() > b.y && b.bottom() > a.y
}

impl Room {
    /// What the points on `map` and the names of its airports leave.
    pub(crate) fn on(view: &View<'_>, map: &MapProjection) -> Self {
        Self::beside(view, map, None)
    }

    /// The same where the map lies beneath a box that covers a part of it: symbols may stand
    /// there, but no lettering. The names of the plan are measured in letters of the faces.
    pub(crate) fn beside(
        view: &View<'_>,
        map: &MapProjection,
        covered: Option<(Rect, &Faces)>,
    ) -> Self {
        let mut room = Self::before_names(view, map, covered);
        room.name_airports(view, map);
        room
    }

    /// Gives the other identifiers that are covered and the names of the airports their
    /// places.
    pub(crate) fn name_airports(&mut self, view: &View<'_>, map: &MapProjection) {
        self.place_hidden();
        self.names = names::placed(view, map, self);
    }

    /// What the points on `map` leave, their identifiers with them, outside of what is
    /// `covered`. The names of the plan have found their places.
    pub(crate) fn before_names(
        view: &View<'_>,
        map: &MapProjection,
        covered: Option<(Rect, &Faces)>,
    ) -> Self {
        let planned = planned(view, map, covered.map(|(_, faces)| faces));
        let others = others(view, map);
        // A symbol, with its identifier above it.
        let named = planned.iter().chain(&others);
        let named = named.map(|Ident { at, size, .. }| {
            let [wide, _] = *size;
            Rect::centred(pt(at.x, at.y - 9.0), wide, 40.0)
        });
        let obstacles = Shows::on(view, map).obstacles();
        let obstacles = view.cache.around.obstacles.iter().filter(|_| obstacles);
        let tops = obstacles.map(|obstacle| {
            let at = map.project(obstacle.at.lat_deg, obstacle.at.lon_deg);
            terrain::obstacle_plate(at, obstacle)
        });
        let numbers = airports::number_places(view, map);
        let shown = |rect: &Rect| map.rect.contains(rect.centre());
        let taken = named.chain(tops).chain(numbers).filter(shown);
        let mut room = Self {
            inside: map.rect.inset(4.0),
            taken: taken.collect(),
            ..Self::default()
        };
        if let Some((covered, _)) = covered {
            room.covered = Some(covered);
            room.taken.push(covered);
            room.keep_plan(covered, &planned);
            room.hide(&planned, &others);
        }
        room
    }

    /// Finds another place for those names of the plan that `covered` lies over: beside the
    /// symbol where that is free, or else beside what covers them, so that none is ever
    /// lost. They never stand lower than that, where strips and buttons can come up.
    fn keep_plan(&mut self, covered: Rect, planned: &[Ident]) {
        let is_covered = |ident: &Ident| overlap(&covered, &ident.usual);
        let stay = planned.iter().filter(|ident| !is_covered(ident));
        self.plan = stay.map(|ident| ident.usual).collect();
        for (index, ident) in planned.iter().enumerate() {
            let at = ident.at;
            let known = || planned.iter().take(index).any(|before| before.at == at);
            if !is_covered(ident) || !self.inside.contains(at) || known() {
                continue;
            }
            let [wide, tall] = ident.size;
            let beside = [BESIDE, -BESIDE - wide];
            let beside = beside.map(|x| Rect::new(at.x + x, at.y - tall / 2.0, wide, tall));
            let round = self.round(covered, at, ident.size);
            let is_free =
                |plate: &&Rect| plate.bottom() <= covered.bottom() && self.is_free_for(at, **plate);
            let free = beside.iter().chain(&round).find(is_free);
            let place = free.or(round.first()).copied();
            self.taken.extend(place);
            self.plan.extend(place);
            self.aside.push((at, place.map(|plate| plate.centre())));
        }
    }

    /// Finds those of the `others` whose identifiers are covered. What is in the plan too
    /// stands where it does as a point of the plan.
    fn hide(&mut self, planned: &[Ident], others: &[Ident]) {
        for ident in others {
            let mut known = planned.iter().chain(&self.hidden);
            let known = known.any(|known| known.at == ident.at);
            if !known && self.inside.contains(ident.at) && self.covers(&ident.usual) {
                self.hidden.push(*ident);
            }
        }
    }

    /// Whether what lies over the map covers something of `plate`.
    fn covers(&self, plate: &Rect) -> bool {
        self.covered.is_some_and(|covered| overlap(&covered, plate))
    }

    /// Whether the name of the symbol at `at` can stand on `plate`.
    fn is_free_for(&self, at: Point, plate: Rect) -> bool {
        self.holds(plate)
            && !self.covers(&plate)
            && self.plan.leave_free(plate)
            && self.taken.leave_free_beside(at, plate)
    }

    /// Finds another place for the identifiers that are covered: beside their symbols or
    /// beneath them, where that is free, or none.
    fn place_hidden(&mut self) {
        for Ident { at, size, .. } in std::mem::take(&mut self.hidden) {
            let [wide, tall] = size;
            let beside = BESIDE + wide / 2.0;
            let places = [
                pt(at.x + beside, at.y),
                pt(at.x + beside, at.y + tall),
                pt(at.x - beside, at.y),
                pt(at.x, at.y + BESIDE + tall / 2.0),
            ];
            let places = places.map(|place| Rect::centred(place, wide, tall));
            let free = places
                .into_iter()
                .find(|plate| self.is_free_for(at, *plate));
            self.taken.extend(free);
            self.aside.push((at, free.map(|plate| plate.centre())));
        }
    }

    /// Where a plate of the size `[wide, tall]` can stand beside what is `covered` or above
    /// it, in a few rows, the place nearest to `at` first.
    fn round(&self, covered: Rect, at: Point, [wide, tall]: [f32; 2]) -> Vec<Rect> {
        const GAP: f32 = 3.0;
        const ROWS: [f32; 3] = [0.0, 1.0, 2.0];
        let steps = (-8_i8..=8).map(f32::from);
        let places = steps.flat_map(|step| {
            let highest = covered.y - 3.0 * (tall + 2.0);
            let y = at.y - tall / 2.0 + step * (tall + 2.0);
            let y = y.clamp(highest, (covered.bottom() - tall).max(highest));
            let x = at.x - wide / 2.0 + step * (wide + 2.0);
            let x = x.clamp(covered.x, (covered.right() - wide).max(covered.x));
            ROWS.into_iter().flat_map(move |row| {
                let [out, up] = [wide, tall].map(|size| GAP + row * (size + 2.0));
                [
                    [covered.right() + out, y],
                    [covered.x - out - wide, y],
                    [x, covered.y - up - tall],
                ]
            })
        });
        let places = places.map(|[x, y]| Rect::new(x, y, wide, tall));
        let mut places: Vec<_> = places.filter(|plate| self.holds(*plate)).collect();
        let off = |plate: &Rect| (plate.centre().x - at.x).hypot(plate.centre().y - at.y);
        places.sort_by(|a, b| off(a).total_cmp(&off(b)));
        places
    }

    /// Whether the whole of `plate` is on the map.
    fn holds(&self, plate: Rect) -> bool {
        let corners = [pt(plate.x, plate.y), pt(plate.right(), plate.bottom())];
        corners.iter().all(|at| self.inside.contains(*at))
    }

    /// Where the identifier of the symbol at `at` stands: in its `usual` place above it,
    /// unless something covers that.
    pub(super) fn identifier(&self, at: Point, usual: Point) -> Option<Point> {
        let mut aside = self.aside.iter();
        aside
            .find(|(symbol, _)| *symbol == at)
            .map_or(Some(usual), |(_, instead)| *instead)
    }

    /// Takes `plate` for the name of the symbol at `at`, unless something else stands there.
    pub(super) fn take_name(&mut self, at: Point, plate: Rect) -> bool {
        let free = self.taken.leave_free_beside(at, plate) && self.identifier(at, at) == Some(at);
        if free {
            self.taken.push(plate);
        }
        free
    }

    /// The name that stands under the identifier of the airport `ident`.
    pub(super) fn name(&self, ident: &str) -> Option<&Name> {
        self.names.get(ident)
    }

    /// Whether the whole of `plate` is on the map and nothing stands there.
    pub(crate) fn is_free(&self, plate: Rect) -> bool {
        self.holds(plate) && self.taken.leave_free(plate)
    }

    /// Takes `plate`, unless something stands there.
    pub(crate) fn take(&mut self, plate: Rect) -> bool {
        let free = self.is_free(plate);
        if free {
            self.taken.push(plate);
        }
        free
    }
}
