//! The window: a strip of the map as it is set up, three of the tabs, and the settings of the
//! one in front.

use sim_glass::{GlassError, PAGE_BAND, Rect, Theme, Ui, pt};

use super::super::super::View;
use super::super::super::act::{Act, ListId, MapAct, Setup, Tabs};
use super::super::super::forms;
use super::super::super::painter::Painter;
use super::super::super::state::State;
use super::super::super::symbols::{self, Sign};
use super::super::chart_frame::{self, Framing};
use super::super::{layers, map};
use super::{TABS, field};

/// Where the map is and where the panel with the settings begins, from the corner of the
/// page, pixels.
const MAP: [f32; 4] = [10.0, 50.0, 547.0, 191.0];
const PANEL: f32 = 291.0;
/// Room beneath the panel, pixels.
const FOOT: f32 = 9.0;
/// Size of a tab, and from one to the next, pixels.
const TAB: [f32; 2] = [160.0, 40.0];
const PITCH: f32 = 170.0;
/// Tabs in sight at a time.
const IN_SIGHT: usize = 3;
/// The first of the tabs in sight.
fn first(state: &State) -> usize {
    let first = (state.scroll(ListId::MapTabs) / PITCH).round();
    (first.max(0.0) as usize).min(TABS.len() - IN_SIGHT)
}

/// Brings the tab `index`, which is now in front, in sight and shows its settings from the
/// first on.
pub(crate) fn turned_to(state: &mut State, index: usize) {
    let first = first(state).clamp((index + 1).saturating_sub(IN_SIGHT), index);
    state.scrolls.insert(ListId::MapTabs, first as f32 * PITCH);
    state.scrolls.remove(&ListId::MapSettings);
}

/// Draws the window over the whole of `area`.
pub(crate) fn draw(p: &mut Painter<'_>, view: &View<'_>, area: Rect) -> Result<(), GlassError> {
    let [x, y, wide, tall] = MAP;
    let map = Rect::new(area.x + x, area.y + y, wide, tall);
    p.scene(|ui| {
        ui.hit(area, Act::Nothing);
        // The ground beneath the map is not the scene's: it shows through what is left open.
        for part in area.around(map) {
            ui.canvas.fill(part, Theme::BENEATH);
        }
        let (head, rest) = area.split_top(PAGE_BAND);
        ui.canvas.fill(head, Theme::WINDOW);
        let under = [pt(head.x, rest.y), pt(head.right(), rest.y)];
        ui.canvas.path(&under, 1.5, Theme::FRAME);
        let sign = Sign::Setup(Setup::Map);
        forms::titled(ui, head, "Map Setup", sign.wide(), |canvas, at| {
            symbols::sign(canvas, at, sign);
        });
        let foot = area.h - PANEL - FOOT;
        let panel = Rect::new(map.x, area.y + PANEL, map.w, foot);
        ui.panel(panel, Some(Theme::WINDOW));
        tabs(ui, view.state, panel);
        settings(ui, view, panel);
    })?;
    strip(p, view, map)
}

/// The map as it is set up, at the range the pilot has it at.
fn strip(p: &mut Painter<'_>, view: &View<'_>, rect: Rect) -> Result<(), GlassError> {
    let framing = Framing {
        ahead: true,
        ..Framing::of_scale(rect, view.state.map.scale_nm())
    };
    let map = chart_frame::frame(view.suite, &view.state.map, framing);
    if let Some(map) = map {
        p.map(chart_frame::ground(view, "page", map));
        let ages = map::ages(p, view, &map, 0.0);
        map::ground_and_symbols(p, view, &map, ages.as_ref())?;
        p.scene(|ui| {
            // It shows what is chosen beneath it; the page is where it is moved.
            ui.hit(rect, Act::Nothing);
            ui.clip(rect, |ui| {
                let setup = &view.suite.settings.map;
                if setup.compass_arc && view.state.map.centre.is_none() {
                    chart_frame::compass_arc(ui, view, &map);
                }
                let zooms = [1, -1].map(|steps| Act::Map(MapAct::Zoom(steps)));
                chart_frame::chrome_of(ui, view, &map, zooms);
                if let Some(ages) = &ages {
                    ages.draw(ui.canvas);
                }
            });
        })?;
    } else {
        p.scene(|ui| layers::no_position(ui.canvas, rect))?;
    }
    p.scene(|ui| ui.panel(rect, None))
}

/// Three of the tabs, over `panel`. A finger draws the others in sight; so do the arrows,
/// which are lit where there are more.
fn tabs(ui: &mut Ui<'_, '_, Act>, state: &State, panel: Rect) {
    let [wide, tall] = TAB;
    let bar = Rect::new(panel.x, panel.y - tall, panel.w, tall);
    let hidden = TABS.len() - IN_SIGHT;
    let along = Act::Scroll(ListId::MapTabs, (hidden as f32 * PITCH) as u32);
    ui.hit(bar, along);
    let (chosen, first) = (state.tab(Tabs::MapSetup), first(state));
    let start = bar.centre().x - (IN_SIGHT as f32 * PITCH - (PITCH - wide)) / 2.0;
    let in_sight = TABS.iter().enumerate().skip(first).take(IN_SIGHT);
    for (place, (index, (name, ..))) in in_sight.enumerate() {
        let cell = Rect::new(start + place as f32 * PITCH, bar.y, wide, tall);
        forms::tab(ui, cell, name, index == chosen);
        ui.hit(cell, Act::Tab(Tabs::MapSetup, index));
    }
    let before = first.checked_sub(1);
    let after = Some(first + IN_SIGHT).filter(|next| *next < TABS.len());
    let beside = (start - bar.x) / 2.0 - 1.5;
    for (side, x, tab) in [
        (-1.0, bar.x + beside, before),
        (1.0, bar.right() - beside, after),
    ] {
        let at = pt(x, bar.centre().y);
        let half = side * 5.0;
        let arrow = [
            pt(at.x - half, at.y - 9.0),
            pt(at.x + half, at.y),
            pt(at.x - half, at.y + 9.0),
        ];
        let colour = if tab.is_some() {
            Theme::GREEN
        } else {
            Theme::DISABLED
        };
        ui.canvas.polygon(&arrow, colour);
        if let Some(tab) = tab {
            let place = Rect::centred(at, 2.0 * beside, bar.h);
            ui.hit(place, Act::Tab(Tabs::MapSetup, tab));
        }
    }
}

/// The settings of the tab in front.
fn settings(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, panel: Rect) {
    let fields = TABS.get(view.state.tab(Tabs::MapSetup));
    let fields = fields.map_or_else(Vec::new, |(_, fields, _)| fields(view));
    let list = (ListId::MapSettings, panel.inset(4.0), field::TALL);
    let mut fields: Vec<_> = fields.into_iter().map(Some).collect();
    forms::list(ui, view.state, list, fields.len(), |ui, index, cell| {
        if let Some(field) = fields.get_mut(index).and_then(Option::take) {
            // The bar of the list is beside the settings, whether there is one or not.
            field.draw(ui, Rect::new(panel.x + 11.0, cell.y + 4.0, 525.0, 116.0));
        }
    });
}
