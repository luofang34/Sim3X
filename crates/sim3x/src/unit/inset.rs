//! The two windows beside the compass when the flight instruments fill the screen.

mod lists;
mod plan;

use sim_glass::{GlassError, LayerId, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::suite::settings::Inset;

use super::View;
use super::act::{Act, ListId, Page};
use super::page::{self, Framing};
use super::painter::Painter;
use super::pfd;
use super::state::{INSET_BARS, RANGES_NM, nearest_range};
use super::style::bold;

/// Height of a window's title with the line beneath it.
const TITLE_H: f32 = 28.0;
/// Width of the frame, and how much of the screen it takes on each side.
const FRAME: f32 = 2.5;
/// What the instruments are seen through beneath a list.
const GROUND: Rgba8 = Rgba8::rgba(0, 0, 0, 115);
/// Names of the maps the host draws in the windows.
const MAPS: [&str; 2] = ["inset-0", "inset-1"];

/// Draws both windows, but not one that is `covered`.
pub(crate) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    at: &pfd::Layout,
    covered: Option<Rect>,
) -> Result<(), GlassError> {
    let kinds = view.suite.settings.pfd.insets;
    for (index, (kind, rect)) in kinds.into_iter().zip(at.insets(view.suite)).enumerate() {
        if covered.is_some_and(|over| over.contains(rect.centre())) {
            continue;
        }
        p.pane(rect);
        match kind {
            Inset::Off => {}
            Inset::Map => map(p, view, index, rect)?,
            Inset::Traffic => traffic(p, view, index, rect)?,
            _ => p.scene(|ui| plain(ui, view, (index, kind), rect))?,
        }
    }
    Ok(())
}

/// The frame round a window, over what stands in it.
fn frame(ui: &mut Ui<'_, '_, Act>, rect: Rect) {
    let around = rect.inset(FRAME / 2.0);
    ui.canvas
        .rounded(around, 3.5, None, Some((FRAME, Theme::FRAME)));
}

/// The title, with a line beneath it, and over the figures of a list what they are.
fn title(ui: &mut Ui<'_, '_, Act>, head: Rect, title: &str, heading: Option<&str>) {
    let y = head.y + 14.0;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let across = [head.x, head.right()].map(|x| pt(x, head.bottom() - 0.5));
    ui.canvas.path(&across, 1.0, Theme::RULE);
    let Some(heading) = heading else {
        ui.canvas.text(pt(head.centre().x, y), style, title);
        return;
    };
    let right = head.right() - 7.0;
    ui.canvas.text(pt(right, y), style.right(), heading);
    let taken = ui.canvas.width(style, heading) + 12.0;
    let free = Rect::new(head.x, head.y, right - taken - head.x, head.h);
    ui.canvas.text(pt(free.centre().x, y), style, title);
}

fn range(view: &View<'_>, index: usize) -> f64 {
    let at = view.state.inset_range.get(index).copied().unwrap_or(11);
    RANGES_NM.get(at).copied().unwrap_or(8.0)
}

/// The name of the map in the window at `index`.
fn name_of(index: usize) -> &'static str {
    MAPS.get(index).copied().unwrap_or("inset-0")
}

fn zoom(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, index: usize, inside: Rect) {
    if !view.suite.settings.display.zoom_buttons {
        return;
    }
    let acts = [Act::ZoomInset(index, 1), Act::ZoomInset(index, -1)];
    page::inset_keys(ui, inside, acts);
}

fn map(p: &mut Painter<'_>, view: &View<'_>, index: usize, rect: Rect) -> Result<(), GlassError> {
    let inside = rect.inset(FRAME - 0.5);
    let scale_nm = nearest_range(range(view, index) / INSET_BARS);
    let framing = Framing {
        ahead: true,
        ..Framing::of_scale(inside, scale_nm)
    };
    let look = super::state::MapLook::default();
    let projection = page::frame(view.suite, &look, framing);
    // The instruments beneath are not to show through where the host has no map.
    p.scene(|ui| ui.canvas.fill(inside, Theme::BLACK))?;
    if let Some(projection) = &projection {
        p.map(page::ground(view, name_of(index), *projection));
    }
    if let Some(map) = &projection {
        page::small_map(p, view, map)?;
    }
    p.scene(|ui| {
        ui.canvas.layer(LayerId::Guidance);
        ui.hit(rect, Act::Show(Page::Map));
        if let Some(projection) = &projection {
            ui.clip(inside, |ui| {
                page::inset_chrome(ui, view, projection);
            });
            if view.state.host.lacks(name_of(index)) {
                page::crossed_map(ui.canvas, inside);
            }
            zoom(ui, view, index, inside);
        } else {
            ui.lines(inside, "No Position", bold(PageCaps::LABEL, Theme::YELLOW));
        }
        frame(ui, rect);
    })
}

fn traffic(
    p: &mut Painter<'_>,
    view: &View<'_>,
    index: usize,
    rect: Rect,
) -> Result<(), GlassError> {
    let inside = rect.inset(FRAME).split_top(TITLE_H - FRAME).1;
    p.scene(|ui| {
        ui.hit(rect, Act::Show(Page::Traffic));
        title(ui, rect.split_top(TITLE_H).0, "Traffic", None);
        frame(ui, rect);
        ui.canvas.fill(inside, Theme::BLACK);
    })?;
    let range_nm = range(view, index).clamp(2.0, 40.0);
    let (_, free) = inside.split_left(page::INSET_KEYS_W);
    let scope = page::Scope {
        ringed: true,
        centre: free.centre(),
        radius: radius(free),
        rings_nm: &[range_nm / 2.0, range_nm],
        idents: false,
        relative: view.suite.settings.hazards.traffic.relative_vectors,
        chosen: None,
    };
    scope.draw(p, view.suite, inside)?;
    p.scene(|ui| zoom(ui, view, index, inside))
}

/// Of what is round in a window.
fn radius(inside: Rect) -> f32 {
    inside.h.min(inside.w) / 2.0 - 10.0
}

fn plain(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, (index, kind): (usize, Inset), rect: Rect) {
    let suite = view.suite;
    let (named, opens, heading) = match kind {
        Inset::FlightPlan => (
            "Active Flight Plan",
            Act::Show(Page::Plan),
            Some(plan::HEADING),
        ),
        Inset::GMeter => ("G Meter", Act::Send(Command::Select(Select::ResetG)), None),
        _ => (
            "Nearest Airports",
            Act::Show(Page::Nearest(super::act::Nearest::Airport)),
            None,
        ),
    };
    ui.canvas.layer(LayerId::Guidance);
    let is_list = matches!(kind, Inset::FlightPlan | Inset::NearestAirports);
    let ground = if is_list { GROUND } else { Theme::BLACK };
    ui.canvas.rounded(rect.inset(1.0), 3.5, Some(ground), None);
    ui.hit(rect, opens);
    let (head, inside) = rect.inset(FRAME).split_top(TITLE_H - FRAME);
    title(ui, head, named, heading);
    match kind {
        Inset::FlightPlan => plan::draw(ui, view, ListId::Inset(index), inside),
        Inset::GMeter => {
            let radius = inside.h.min(inside.w) / 2.0 - 10.0;
            pfd::draw_g(ui, suite, inside.centre(), radius);
        }
        _ => lists::airports(ui, view, ListId::Inset(index), inside),
    }
    frame(ui, rect);
}
