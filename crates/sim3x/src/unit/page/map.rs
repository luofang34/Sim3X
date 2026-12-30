//! The moving map.

mod options;

use sim_glass::{Faces, GlassError, Keep, MapProjection, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::fms::ActiveLeg;
use sim3x_avionics::suite::settings::MapSetup;

use super::super::View;
use super::super::act::{Act, MapAct, Page};
use super::super::detail::Shows;
use super::super::leg_name::leg_name;
use super::super::painter::Painter;
use super::super::style::bold;
use super::chart_frame::{self, Framing};
use super::weather::{self, Ages};
use super::{features, layers, picking, terrain, traffic};

pub(crate) use options::{SIZE as MAP_OPTIONS, draw as map_options};

/// The page.
pub(super) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<Option<MapProjection>, GlassError> {
    let suite = view.suite;
    let (area, side) = terrain::with_profile(suite, area, suite.settings.map.profile_view);
    let framing = Framing {
        ahead: true,
        ..Framing::of_scale(area, view.state.map.scale_nm())
    };
    let Some(map) = chart_frame::frame(suite, &view.state.map, framing) else {
        p.scene(|ui| layers::no_position(ui.canvas, area))?;
        return Ok(None);
    };
    p.map(chart_frame::ground(view, "page", map));
    if !chart_frame::is_somewhere(&map) {
        p.scene(|ui| chart_frame::nowhere(ui, view, area))?;
        return Ok(None);
    }
    let ages = ages(p, view, &map, foot(view, area.w));
    let mut room = layers::room_before_names(view, &map, plate_of(p, ages.as_ref()));
    under(p, view, &map, &mut room)?;
    p.scene(|ui| ui.clip(area, |ui| layers::view_ahead(ui.canvas, view, &map)))?;
    over(p, view, &map, &mut room)?;
    let setup = suite.settings.map;
    p.scene(|ui| {
        ui.clip(area, |ui| {
            if setup.compass_arc && view.state.map.centre.is_none() {
                chart_frame::compass_arc(ui, view, &map);
            }
            chart_frame::chrome(ui, view, &map);
            traffic::status(ui.canvas, suite, &map);
            features::draw(ui, view, &map);
            picking::strip(ui, view, &map);
            if setup.layers.terrain {
                terrain::scale::on_map(ui, view, area, features::left_h(view, area.w));
            }
            plan_info(ui, view, area);
            if let Some(ages) = &ages {
                ages.draw(ui.canvas);
            }
        });
        if let Some(side) = side {
            terrain::profile(ui, view, side);
        }
    })?;
    Ok(Some(map))
}

/// How much of the map's foot is taken at the left, beneath the ages of the weather.
fn foot(view: &View<'_>, wide: f32) -> f32 {
    let scale = if view.suite.settings.map.layers.terrain {
        terrain::scale::height(view)
    } else {
        0.0
    };
    let plan_info = shown_plan_info(view).map_or(0.0, |_| PLAN_INFO_H);
    (features::left_h(view, wide) + scale).max(plan_info)
}

/// The ages of the weather shown on `map`, over a `foot` that high.
pub(super) fn ages(
    p: &Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    foot: f32,
) -> Option<Ages> {
    let products = weather::shown(view, map);
    Ages::of(view, map, &products, foot, p.buffers.faces())
}

/// What the `ages` cover of a map, with the faces that names beside them are measured in.
pub(super) fn plate_of<'p>(p: &'p Painter<'_>, ages: Option<&Ages>) -> Option<(Rect, &'p Faces)> {
    ages.map(|ages| (ages.plate(), p.buffers.faces()))
}

/// The map without what the pilot sees ahead or has turned to. No lettering stands beneath
/// the `ages`.
pub(super) fn ground_and_symbols(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    ages: Option<&Ages>,
) -> Result<(), GlassError> {
    let covered = plate_of(p, ages);
    let room = &mut layers::room_before_names(view, map, covered);
    under(p, view, map, room)?;
    over(p, view, map, room)
}

/// What lies on the ground and in the air beneath the symbols.
fn under(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    room: &mut layers::Room,
) -> Result<(), GlassError> {
    let suite = view.suite;
    let shown = suite.settings.map.layers;
    let products = weather::shown(view, map);
    if shown.terrain {
        p.shade(map.rect, &layers::relief(suite, map, &view.cache.relief))?;
    }
    weather::ground(p, view, map, &products)?;
    p.scene(|ui| ui.hit(map.rect, Act::Map(MapAct::Look)))?;
    let shows = Shows::on(view, map);
    let spaces = layers::airspaces(view, map);
    p.keeping(Keep::Long, |p| {
        layers::in_scenes(&spaces).into_iter().try_for_each(|part| {
            p.scene(|ui| {
                ui.clip(map.rect, |ui| {
                    layers::draw_airspaces(ui.canvas, map, part, shows.ground())
                });
            })
        })
    })?;
    // The limits of an airspace matter more than the name of an airport in it.
    let labelled = if shows.altitude_labels() {
        spaces.as_slice()
    } else {
        &[]
    };
    let altitudes = layers::altitude_places(labelled, room);
    layers::name_airports(room, view, map);
    p.keeping(Keep::Less, |p| {
        p.scene(|ui| ui.clip(map.rect, |ui| layers::airways(ui.canvas, view, map, room)))
    })?;
    // An airspace that does not say from where to where it reaches would mislead.
    p.keeping(Keep::Long, |p| {
        p.scene(|ui| {
            ui.clip(map.rect, |ui| {
                layers::airspace_altitudes(ui.canvas, &altitudes, shows.ground());
            });
        })
    })?;
    p.scene(|ui| {
        ui.clip(map.rect, |ui| {
            weather::areas(ui.canvas, view, map, &products)
        })
    })
}

/// The symbols, the plan and the aircraft.
fn over(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    room: &mut layers::Room,
) -> Result<(), GlassError> {
    let suite = view.suite;
    let products = weather::shown(view, map);
    p.keeping(Keep::Long, |p| {
        p.scene(|ui| {
            ui.clip(map.rect, |ui| {
                let c = &mut *ui.canvas;
                layers::extensions(c, view, map);
                layers::diagrams(c, view, map);
                layers::surface(c, view, map, room);
            });
        })
    })?;
    // Beneath the names of the places it leads past.
    p.scene(|ui| {
        ui.clip(map.rect, |ui| {
            layers::flown::tracks(ui.canvas, suite, map);
        });
    })?;
    p.keeping(Keep::Long, |p| layers::points(p, view, map, room))?;
    p.scene(|ui| {
        ui.clip(map.rect, |ui| {
            weather::symbols(ui.canvas, view, map, &products)
        })
    })?;
    terrain::obstacles(p, view, map, room)?;
    p.scene(|ui| {
        ui.clip(map.rect, |ui| {
            let c = &mut *ui.canvas;
            layers::flown::proximity(c, view, map);
            // A plan that is being changed is drawn as it will be.
            if view.state.draft.is_none() {
                layers::plan(c, view, map, room);
            }
        });
    })?;
    moving(p, view, map)
}

/// The traffic, and the aircraft itself over it.
fn moving(p: &mut Painter<'_>, view: &View<'_>, map: &MapProjection) -> Result<(), GlassError> {
    p.scene(|ui| ui.clip(map.rect, |ui| layers::rings(ui.canvas, view.suite, map)))?;
    traffic::on_map(p, view, map)?;
    p.scene(|ui| ui.clip(map.rect, |ui| layers::ownship(ui.canvas, view.suite, map)))
}

/// What a small map beside the compass shows.
pub(crate) fn small(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
) -> Result<(), GlassError> {
    p.scene(|ui| {
        ui.clip(map.rect, |ui| {
            if let Some(part) = layers::in_scenes(&layers::airspaces(view, map)).first() {
                layers::draw_airspaces(ui.canvas, map, part, Shows::on(view, map).ground());
            }
        });
    })?;
    let room = layers::room(view, map);
    layers::points(p, view, map, &room)?;
    p.scene(|ui| ui.clip(map.rect, |ui| layers::plan(ui.canvas, view, map, &room)))?;
    moving(p, view, map)
}

/// How much of a map's foot the box of the active leg takes.
const PLAN_INFO_H: f32 = 44.0;

/// The active leg, when the pilot wants its ends at the foot of the map and the pointer's
/// strip leaves the room.
fn shown_plan_info<'a>(view: &View<'a>) -> Option<&'a ActiveLeg> {
    let shown = view.suite.settings.map.plan_info && !view.state.map.points();
    view.suite.fms.leg.as_ref().filter(|_| shown)
}

/// The two ends of the active leg in a box at the foot of a map. Pressing it opens the plan.
pub(super) fn plan_info(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let Some(leg) = shown_plan_info(view) else {
        return;
    };
    let top = area.bottom() - PLAN_INFO_H;
    let plate = Rect::new(area.centre().x - 116.0, top, 232.0, 36.0);
    let c = &mut *ui.canvas;
    c.rounded(plate, 6.0, Some(Theme::BLACK), Some((2.0, Theme::EDGE)));
    let at = plate.centre();
    let room = plate.w / 2.0 - 26.0;
    let from = pt(plate.x + 14.0, at.y);
    c.text_fitted(
        from,
        bold(PageCaps::ROW, Theme::WHITE).left(),
        room,
        &leg.from_ident,
    );
    let to = pt(plate.right() - 14.0, at.y);
    let name = bold(PageCaps::ROW, Theme::MAGENTA).right();
    c.text_fitted(to, name, room, &leg_name(view.suite, leg.to.leg()));
    let tip = pt(at.x + 9.0, at.y);
    c.line(
        pt(at.x - 9.0, at.y),
        pt(at.x + 3.0, at.y),
        4.0,
        Theme::MAGENTA,
    );
    let head = [pt(at.x + 1.0, at.y - 7.0), tip, pt(at.x + 1.0, at.y + 7.0)];
    c.polygon(&head, Theme::MAGENTA);
    ui.hit(plate, Act::Show(Page::Plan));
}

/// The act that replaces the map's setup by a changed copy.
pub(super) fn changed(setup: MapSetup, change: impl Fn(&mut MapSetup)) -> Act {
    let mut setup = setup;
    change(&mut setup);
    Act::Send(Command::Set(Setting::Map(setup)))
}
