//! Puts the parts of the screen together.

mod startup;

use sim_glass::{GlassError, Knob, LayerId, MapContent, MapView, Rect, Theme, Ui, UnitFrame, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::StartupExtent;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::nav::NavSource;
use sim3x_avionics::suite::settings::{KnobAction, Side};

use super::act::{Act, Entry, Page, Popup};
use super::input::KnobJob;
use super::painter::{Painter, SCREEN};
use super::state::instruments_left;
use super::{DisplayUnit, HostTerrain, View};
use super::{data_bar, eis, inset, level, notice, page, pfd, popup};

/// Where the parts stand.
pub(super) struct Panes {
    pub(super) engine: Rect,
    pub(super) instruments: Rect,
    pub(super) page: Option<Rect>,
}

pub(super) fn panes(suite: &Suite, split: bool) -> Panes {
    let (_, rest) = SCREEN.split_top(data_bar::HEIGHT);
    let (middle, _) = rest.split_bottom(data_bar::STATUS_H);
    let strip = eis::width(&suite.aircraft);
    let (engine, rest) = if suite.settings.display.engine_side == Side::Left {
        middle.split_left(strip)
    } else {
        let (rest, engine) = middle.split_left(middle.w - strip);
        (engine, rest)
    };
    if !split {
        return Panes {
            engine,
            instruments: rest,
            page: None,
        };
    }
    let (left, right) = rest.split_left(rest.w / 2.0);
    let (instruments, page) = if instruments_left(suite) {
        (left, right)
    } else {
        (right, left)
    };
    Panes {
        engine,
        instruments,
        page: Some(page),
    }
}

/// Whether the pilot sets the course: a receiver's always, the flight plan's only while its
/// sequence is suspended to fly one.
fn course_is_set(suite: &Suite) -> bool {
    match suite.nav.source {
        NavSource::Vloc(_) => true,
        NavSource::Gps => suite.fms.obs_deg().is_some(),
    }
}

/// What the rings of `knob` do, inner and then outer.
fn hint(unit: &DisplayUnit, knob: Knob, suite: &Suite, now_s: f64) -> [&'static str; 2] {
    let job = unit.job(knob, suite, now_s);
    if let Some(words) = level::hint(job) {
        return words;
    }
    match job {
        KnobJob::Volume(_) | KnobJob::Com(_) | KnobJob::Intercom => ["", ""],
        KnobJob::Main | KnobJob::Other(KnobAction::HeadingAltitude) => ["Heading", "Altitude"],
        KnobJob::Other(KnobAction::CourseBaro) if course_is_set(suite) => ["Course", "Baro"],
        KnobJob::Other(KnobAction::DirectorBaro) if suite.afcs.director().is_some() => {
            ["FD Bug", "Baro"]
        }
        KnobJob::Other(_) => ["", "Baro"],
        KnobJob::Page => match unit.state.popups.last() {
            Some(Popup::Pad(pad)) if matches!(pad.entry, Entry::Frequency(_)) => ["kHz", "MHz"],
            Some(Popup::Pad(_)) => ["Enter", "Cursor"],
            Some(menu) if popup::is_board(menu) => ["Scroll List", "Scroll List"],
            Some(_) => ["Move Selector", "Move Selector"],
            None if unit.configuring => ["Move Selector", "Move Selector"],
            None if unit.state.starting => ["Continue", "Continue"],
            None if unit.changes_weather() => ["Zoom Map / Push Change Wx", "Select Page"],
            None if unit.maps() => ["Zoom Map", "Select Page"],
            None if unit.state.page == Page::Checklists => ["Scroll List", "Select Page"],
            None => [
                unit.on_airport(suite).unwrap_or("Move Selector"),
                "Select Page",
            ],
        },
    }
}

/// Draws a frame and remembers what pressing each part of it does.
pub(super) fn draw(
    unit: &mut DisplayUnit,
    suite: &Suite,
    db: &dyn NavDb,
    now_s: f64,
) -> Result<UnitFrame, GlassError> {
    if suite.status.display.is_dark() {
        return dark(unit);
    }
    let configuring = suite.status.display.configuration().is_some();
    if configuring != unit.configuring {
        // What was open belongs to the other mode.
        unit.go_dark();
        unit.configuring = configuring;
    }
    if !configuring {
        unit.state.follow(suite, now_s);
        unit.state.volumes.follow(suite, now_s);
        unit.cache.refresh(suite, db, &unit.state, now_s);
    }
    let hints = [Knob::Left, Knob::Right].map(|knob| hint(unit, knob, suite, now_s));
    let baro_on_knob = unit.baro_on_knob(suite, now_s);
    let view = View {
        suite,
        db,
        state: &unit.state,
        cache: &unit.cache,
        now_s,
    };
    let mut p = Painter::new(&mut unit.buffers, unit.touch.pressing());
    let sensed = &suite.sensed;
    p.frame.brightness = suite
        .settings
        .display
        .brightness(sensed.light_bus, sensed.cockpit_lux);
    let alone = suite.aircraft.startup == StartupExtent::Whole;
    let (projection, top_from) = if configuring {
        (None, configure(&mut p, &view, hints)?)
    } else if view.state.starting && alone {
        (None, startup::whole(&mut p, &view)?)
    } else {
        compose(&mut p, &view, hints, baro_on_knob)?
    };
    let Painter {
        hits,
        frame,
        refused,
        ..
    } = p;
    unit.blind = false;
    unit.refused = refused;
    unit.hits = hits;
    unit.top_from = top_from;
    unit.projection = projection;
    let frame = focus(unit, frame)?;
    notice::draw(unit, frame, now_s)
}

/// The display without power, or before it has started: nothing is shown, nothing can be
/// touched, and what the pilot had open is gone.
fn dark(unit: &mut DisplayUnit) -> Result<UnitFrame, GlassError> {
    unit.go_dark();
    let mut p = Painter::new(&mut unit.buffers, None);
    p.scene(|ui: &mut Ui<'_, '_, Act>| ui.canvas.fill(SCREEN, Theme::BLACK))?;
    p.frame.brightness = 0.0;
    Ok(p.frame)
}

/// The configuration mode over the whole screen. Returns where the regions of what is on top
/// begin.
fn configure(
    p: &mut Painter<'_>,
    view: &View<'_>,
    hints: [[&str; 2]; 2],
) -> Result<usize, GlassError> {
    let (body, foot) = SCREEN.split_bottom(data_bar::STATUS_H);
    p.scene(|ui| popup::configuration(ui, body))?;
    let mut top_from = 0;
    for open in &view.state.popups {
        if !popup::is_page(open) {
            p.scene(|ui| popup::veil(ui, view))?;
        }
        top_from = p.hits.len();
        p.scene(|ui| popup::draw(ui, view, open))?;
    }
    p.scene(|ui| data_bar::hints_only(ui.canvas, foot, hints))?;
    Ok(top_from)
}

type Composed = (Option<sim_glass::MapProjection>, usize);

/// The whole screen in use, or with the start-up page where a page will be. Returns the map
/// that can be dragged and where the regions of what is on top begin.
fn compose(
    p: &mut Painter<'_>,
    view: &View<'_>,
    hints: [[&str; 2]; 2],
    baro_on_knob: bool,
) -> Result<Composed, GlassError> {
    let suite = view.suite;
    let panes = panes(suite, view.state.split);
    let at = pfd::Layout::new(panes.instruments);
    p.pane(panes.instruments);
    instruments(p, view, &at, baro_on_knob)?;
    // A window with a map of its own stands where the page would be.
    let mapped = popup::with_map(view.state).is_some();
    let beside = panes.page.or_else(|| mapped.then(|| popup::area(suite)));
    if let (None, Some(over)) = (panes.page, beside) {
        // The ground may be late, and the window is open to it.
        p.scene(|ui| ui.canvas.fill(over, Theme::BLACK))?;
    }
    p.next_sheet();
    if at.wide && !pfd::unusual(suite) {
        inset::draw(p, view, &at, beside)?;
    }
    let (bar, _) = SCREEN.split_top(data_bar::HEIGHT);
    let (_, foot) = SCREEN.split_bottom(data_bar::STATUS_H);
    let station = |khz: u32| view.cache.stations.get(&khz).cloned();
    let look = data_bar::BarLook {
        // The start-up page is left before the screen is divided anew.
        split: (!view.state.starting).then_some(view.state.split),
        station: &station,
        volumes: view.state.volumes,
    };
    p.pane(panes.engine);
    p.scene(|ui| eis::draw(ui, view, panes.engine))?;
    p.pane(bar);
    p.scene(|ui| data_bar::draw(ui, suite, bar, look))?;
    let emergency = Act::Open(Popup::Emergency);
    let [left, right] = hints;
    let hints = data_bar::Hints {
        left,
        right,
        emergency_above: p.hits.iter().any(|hit| hit.action == emergency),
        now_s: view.now_s,
    };
    p.pane(foot);
    p.scene(|ui| data_bar::status(ui, suite, foot, hints))?;
    let mut top_from = p.hits.len();
    let mut projection = None;
    let mut windows = view.state.popups.as_slice();
    if let Some(area) = beside {
        p.pane(area.split_bottom(page::BAR_H).0);
        if let Some(over) = popup::draw_mapped(p, view, area)? {
            windows = over;
        } else if view.state.starting {
            startup::half(p, view, area)?;
        } else {
            projection = page::draw(p, view, area)?;
        }
        edge(p, suite, area)?;
    }
    let page = panes.page.map(|area| area.split_bottom(page::BAR_H).0);
    let page = page.unwrap_or(panes.instruments);
    p.pane(page);
    let whole = panes.page.unwrap_or(panes.instruments);
    if let Some(from) = over_page(p, view, [whole, page], windows)? {
        top_from = from;
    }
    p.scene(|ui| notice::advise(ui, view, page))?;
    Ok((projection, top_from))
}

/// The line between the page on `area` and the flight instruments.
fn edge(p: &mut Painter<'_>, suite: &Suite, area: Rect) -> Result<(), GlassError> {
    let x = if instruments_left(suite) {
        area.x
    } else {
        area.right()
    };
    p.scene(|ui| {
        let ends = [pt(x, area.y), pt(x, area.bottom())];
        ui.canvas.path(&ends, 2.0, Theme::EDGE);
    })
}

/// The warnings over the `whole` of a page, and over them the open `windows` over what is
/// above its bar. Returns where the regions of the one on top begin.
fn over_page(
    p: &mut Painter<'_>,
    view: &View<'_>,
    [whole, page]: [Rect; 2],
    windows: &[Popup],
) -> Result<Option<usize>, GlassError> {
    if windows.first().is_some_and(|open| !popup::is_page(open)) {
        p.scene(|ui| popup::veil(ui, view))?;
    }
    page::warn(p, view, whole)?;
    p.pane(page);
    if level::has_shortcut(view) {
        p.scene(|ui| level::shortcut(ui, view))?;
    }
    let mut top_from = None;
    for (index, open) in windows.iter().enumerate() {
        // The window beneath is darkened as the page is.
        if index > 0 && !popup::is_page(open) {
            p.scene(|ui| popup::veil(ui, view))?;
        }
        top_from = Some(p.hits.len());
        p.pane(page);
        p.scene(|ui| popup::draw(ui, view, open))?;
    }
    Ok(top_from)
}

fn instruments(
    p: &mut Painter<'_>,
    view: &View<'_>,
    at: &pfd::Layout,
    baro_on_knob: bool,
) -> Result<(), GlassError> {
    let host = view.state.host.terrain != HostTerrain::Absent;
    let ahead = pfd::terrain_ahead(view.suite, at).filter(|_| host);
    let scene = pfd::Scene {
        suite: view.suite,
        db: view.db,
        cache: view.cache,
        at: *at,
        now_s: view.now_s,
        synthetic: pfd::synthetic(view, at),
        g_away: view.state.g_away,
        traffic_since_s: view.state.traffic_since_s,
        baro_on_knob,
    };
    if let Some(ahead) = ahead {
        // Asked for even while it is covered, or it would never become whole.
        p.map(MapView {
            id: pfd::TERRAIN_AHEAD.to_owned(),
            rect: at.area,
            content: MapContent::Conformal(ahead),
        });
    }
    p.scene(|ui| ui.clip(at.area, |ui| pfd::draw_behind(ui, &scene)))?;
    p.scene(|ui| ui.clip(at.area, |ui| pfd::draw_upper(ui, &scene)))?;
    p.scene(|ui| ui.clip(at.area, |ui| pfd::draw_lower(ui, &scene)))
}

/// Marks what the knob is on, or else the keys whose work it does.
fn focus(unit: &mut DisplayUnit, frame: UnitFrame) -> Result<UnitFrame, GlassError> {
    let count = unit.focusable().count();
    if unit.state.focus.is_some_and(|at| at >= count) {
        unit.state.focus = None;
    }
    let at = unit.on_knob();
    let on = at.and_then(|at| unit.focusable().nth(at).map(page::outlined));
    let zoomed = unit.zoomed_by_ring();
    if on.is_none() && zoomed.is_none() {
        return Ok(frame);
    }
    let mut p = Painter::over(&mut unit.buffers, frame);
    p.scene(|ui: &mut Ui<'_, '_, Act>| {
        ui.canvas.layer(LayerId::Annunciation);
        if let Some(on) = on {
            ui.canvas
                .frame(on.inset(-1.0), Theme::FOCUS_PX, Theme::FOCUS);
        } else if let Some(keys) = zoomed {
            page::frame_keys(ui.canvas, keys);
        }
    })?;
    Ok(p.frame)
}
