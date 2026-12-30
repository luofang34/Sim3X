//! The obstacles on the maps.

mod sign;

use std::collections::BTreeMap;

use sim_glass::{Faces, GlassError, Keep, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::navdata::Obstacle;
use sim3x_flight_chart::Wanted as _;

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::super::painter::Painter;
use super::super::super::style::bold;
use super::super::super::symbols;
use super::super::layers::{Bands, Plates, Room};

use sign::Signs;

pub(crate) use sign::plate;

/// Signs, and heights, that one scene has room for.
const IN_SCENE: usize = 40;
/// How high the heights are lettered, pixels.
const LETTERS: f32 = PageCaps::UNIT;
/// The least that the heights of an obstacle are wide, pixels.
const LEAST_WIDE: f32 = 30.0;

/// An obstacle on a map.
#[derive(Debug, Clone, Copy)]
struct Mast<'a> {
    obstacle: &'a Obstacle,
    /// Its foot on the screen.
    foot: Point,
    /// The colour of what is near the aircraft's altitude.
    colour: Option<Rgba8>,
}

impl Mast<'_> {
    /// How much it matters, the least number the most: what is as high as the aircraft before
    /// what is a little lower, and that before the others.
    fn rank(&self) -> u8 {
        match self.colour {
            Some(Theme::RED) => 0,
            Some(_) => 1,
            None => 2,
        }
    }

    /// What its sign covers.
    fn plate(&self) -> Rect {
        plate(self.foot, self.obstacle)
    }
}

/// The obstacles, coloured by how close their tops are to the aircraft's altitude, each
/// with the height of its top above the sea and above the ground where there is `room`.
///
/// Every one of them has a sign, and none gives way. Those that matter most have their
/// heights placed first and are drawn last, over the others.
pub(crate) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    room: &mut Room,
) -> Result<(), GlassError> {
    let shows = Shows::on(view, map);
    if !shows.obstacles() {
        return Ok(());
    }
    let ink = shows.ground().ink();
    let masts = masts(view, map);
    let signs = Signs::new();
    let heights = heights(p.buffers.faces(), &masts, room)?;
    let coloured = masts.partition_point(|mast| mast.colour.is_some());
    let (coloured, others) = masts.split_at(coloured);
    let told = heights.partition_point(|(mast, ..)| mast.colour.is_some());
    let (told, others_told) = heights.split_at(told);
    let both = [
        (Keep::Least, others, others_told),
        (Keep::Always, coloured, told),
    ];
    for (keep, masts, heights) in both {
        let masts: Vec<_> = masts.iter().rev().copied().collect();
        p.keeping(keep, |p| {
            p.in_parts(map.rect, (&masts, IN_SCENE), |c, mast| {
                signs.draw(c, mast.foot, mast.obstacle, mast.colour.unwrap_or(ink));
            })?;
            p.in_parts(map.rect, (heights, IN_SCENE), |c, (_, at, text)| {
                symbols::letters(c, *at, bold(LETTERS, ink), text);
            })
        })?;
    }
    Ok(())
}

/// The obstacles on `map`, those that matter most first: by their colour, and then the
/// nearest to the aircraft.
fn masts<'a>(view: &View<'a>, map: &MapProjection) -> Vec<Mast<'a>> {
    let bands = Bands::of(view.suite);
    let shown = map.rect.inset(6.0);
    let aircraft = view.suite.sensed.gps;
    let aircraft = aircraft.map(|fix| map.project(fix.at.lat_deg, fix.at.lon_deg));
    let far =
        |mast: &Mast<'_>| aircraft.map_or(0.0, |at| (mast.foot.x - at.x).hypot(mast.foot.y - at.y));
    let masts = view.cache.around.obstacles.iter().map(|obstacle| Mast {
        obstacle,
        foot: map.project(obstacle.at.lat_deg, obstacle.at.lon_deg),
        colour: bands.and_then(|bands| bands.colour(obstacle.top_msl_ft)),
    });
    let mut masts: Vec<_> = masts.filter(|mast| shown.contains(mast.foot)).collect();
    masts.sort_by(|a, b| {
        let by_rank = a.rank().cmp(&b.rank());
        by_rank.then(far(a).total_cmp(&far(b)))
    });
    once(masts)
}

/// `masts` without those whose sign would lie on an equal one of a mast that matters as much
/// or more, nearer to it than its lines are wide. That one then stands for the highest of
/// them.
fn once(masts: Vec<Mast<'_>>) -> Vec<Mast<'_>> {
    let mut kept: Vec<Mast<'_>> = Vec::with_capacity(masts.len());
    let mut cells: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
    for mast in masts {
        let [column, row] = [mast.foot.x, mast.foot.y].map(|at| (at / sign::LINE_PX) as i32);
        let around = [-1, 0, 1].into_iter().flat_map(|across| {
            let cells = [-1, 0, 1].map(|down| cells.get(&[column + across, row + down]));
            cells.into_iter().flatten().flatten().copied()
        });
        let same = around.into_iter().find(|other| {
            kept.get(*other).is_some_and(|other| {
                let off = (other.foot.x - mast.foot.x).hypot(other.foot.y - mast.foot.y);
                off < sign::LINE_PX && sign::is_same(other.obstacle, mast.obstacle)
            })
        });
        if let Some(other) = same.and_then(|other| kept.get_mut(other)) {
            if mast.obstacle.top_msl_ft > other.obstacle.top_msl_ft {
                other.obstacle = mast.obstacle;
            }
        } else {
            cells.entry([column, row]).or_default().push(kept.len());
            kept.push(mast);
        }
    }
    kept
}

/// The heights of `masts` and where each stands. Where masts crowd, those of the later ones
/// give way.
fn heights<'a>(
    faces: &Faces,
    masts: &[Mast<'a>],
    room: &mut Room,
) -> Result<Vec<(Mast<'a>, Point, String)>, GlassError> {
    let mut crowd: Plates = masts.iter().map(Mast::plate).collect();
    let mut told = Vec::new();
    for mast in masts {
        // Most masts of a crowd have no room for the shortest heights either.
        let least = Rect::centred(beneath(mast.foot), LEAST_WIDE, LETTERS);
        let around = |at| room.is_free(Rect::centred(at, LEAST_WIDE, LETTERS));
        if !crowd.leave_free(least) && !places(mast, LEAST_WIDE).into_iter().any(around) {
            continue;
        }
        let of = mast.obstacle;
        let text = format!("{:.0}({:.0})", of.top_msl_ft, of.height_ft);
        let style = bold(LETTERS, Theme::WHITE);
        let wide = faces.width(style.face, style.size, &text)?;
        let plate = |at: &Point| Rect::centred(*at, wide, LETTERS);
        let mut places = places(mast, wide).into_iter();
        let free = places.find(|at| room.take(plate(at)));
        // Over other lettering rather than nowhere, but never over another obstacle.
        let over = Some(beneath(mast.foot)).filter(|at| crowd.leave_free(plate(at)));
        if let Some(at) = free.or(over) {
            crowd.push(plate(&at));
            told.push((*mast, at, text));
        }
    }
    Ok(told)
}

/// Where the heights of an obstacle at `foot` stand if they can.
fn beneath(foot: Point) -> Point {
    pt(foot.x, foot.y + 9.0)
}

/// Where they can stand: there, or beside the obstacle or above it.
fn places(mast: &Mast<'_>, wide: f32) -> [Point; 8] {
    let foot = mast.foot;
    let beside = wide / 2.0 + 10.0;
    [
        beneath(foot),
        pt(foot.x + beside, foot.y - 1.0),
        pt(foot.x - beside, foot.y - 1.0),
        pt(foot.x + beside, foot.y + 9.0),
        pt(foot.x - beside, foot.y + 9.0),
        pt(foot.x, mast.plate().y - LETTERS / 2.0 - 1.0),
        pt(foot.x + beside, foot.y - 11.0),
        pt(foot.x - beside, foot.y - 11.0),
    ]
}
