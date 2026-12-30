//! The page of the configuration mode on which the empty aircraft gets its weight and its arm
//! (190-01115-01 Rev. BA, sec. 31.4.16). The envelope and the stations are those of the
//! aircraft, and are only read here.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::aircraft::MassLayout;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::configuration::{Configuration, ConfigurationCommand};

use super::super::super::super::View;
use super::super::super::super::act::{Act, Entry, ListId, NumberFor};
use super::super::super::super::forms;
use super::super::super::super::style::bold;
use super::super::super::super::symbols::Sign;
use super::super::super::boards::headed;
use super::{Carried, LINE, Scale, graph};

/// How far the tabs are beneath the band of the title and how far the panels are, and what is
/// free beneath them, pixels.
const TABS_AT: f32 = 4.0;
const PANELS_AT: f32 = 43.0;
const FREE: f32 = 11.0;
/// Between the two panels, and width of a tab, which stands in the middle of its panel.
const APART: f32 = 8.0;
const TAB: f32 = 350.0;
/// Size of a button that says what is set, and how far its middle is from that of the panel.
const BUTTON: [f32; 2] = [151.0, 80.0];
const ASIDE: f32 = 128.0;
/// From the top of a panel to its first row, height of that row and of the next, and how far
/// the rows are from the sides of the panel and from one another.
const FIRST: f32 = 9.0;
const TALL: [f32; 2] = [100.0, 97.0];
const WITHIN: f32 = 11.0;
const BETWEEN: f32 = 8.0;
/// Size of the button at the end of a row, and height of a row about a station.
const SMALL: [f32; 2] = [121.0, 79.0];
const STATION: f32 = 84.0;

/// Draws it over the whole of `window`.
pub(in super::super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let title = ("Weight & Balance Configuration", Sign::Scope);
    let body = headed(ui, window, title);
    ui.canvas.fill(body, Theme::BENEATH);
    let Some(set_up) = view.suite.status.display.configuration() else {
        return;
    };
    let high = body.h - PANELS_AT - FREE;
    let area = Rect::new(body.x + 1.5, body.y + PANELS_AT, body.w - 3.0, high);
    let [envelope, stations] = [0, 1].map(|index| area.cell([2, 1], [index, 0], APART));
    let names = [
        (envelope, "Loading Envelope - Weight vs CG", false),
        // What can be set is on it.
        (stations, "Stations", true),
    ];
    for (panel, name, front) in names {
        ui.panel(panel, Some(Theme::WINDOW));
        let left = panel.centre().x - TAB / 2.0;
        let tab = Rect::new(left, body.y + TABS_AT, TAB, PANELS_AT - TABS_AT);
        forms::tab(ui, tab, name, front);
    }
    read_only(ui, view, envelope);
    empty(ui, view, stations, set_up);
}

/// The first row of `panel`, and the places of its two buttons.
fn first_row(panel: Rect) -> (Rect, [Rect; 2]) {
    let [tall, _] = TALL;
    let row = panel.part([WITHIN, FIRST], [panel.w - 2.0 * WITHIN, tall]);
    let [wide, high] = BUTTON;
    let middle = row.centre();
    let at = |x: f32| Rect::centred(pt(middle.x + x, middle.y), wide, high);
    (row, [at(-ASIDE), at(ASIDE)])
}

/// The envelope of the aircraft.
fn read_only(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, panel: Rect) {
    let (row, [kind, edit]) = first_row(panel);
    let look = ButtonLook::default().enabled(false);
    ui.setting(kind, "Envelope Type", "Advanced", look, Act::Nothing);
    ui.button(edit, "Edit\nEnvelope", look, Act::Nothing);
    let top = row.bottom() + 2.0 * WITHIN;
    let plot = Rect::new(
        panel.x + 70.0,
        top,
        panel.w - 90.0,
        panel.bottom() - top - 36.0,
    );
    graph(ui, view.suite, plot, (false, None));
}

/// The two values of the empty aircraft and the way back to its papers, and what the stations
/// can carry.
fn empty(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, panel: Rect, set_up: Configuration) {
    let layout = &view.suite.aircraft.mass;
    let empty = set_up.empty;
    let scale = Scale::new(view.suite);
    let (row, [arm, weight]) = first_row(panel);
    ui.canvas.frame(row, 1.0, Theme::RULE);
    let look = ButtonLook::default();
    let enter = |number| Act::Enter(Entry::Number(number));
    let arm_in = format!("{:.2}", empty.arm_in);
    ui.setting(
        arm,
        "Empty CG Arm",
        &arm_in,
        look,
        enter(NumberFor::EmptyArm),
    );
    let lb = scale.weight(Some(empty.weight_lb)).replace(' ', "");
    let number = NumberFor::EmptyWeight;
    ui.setting(weight, "Empty Weight", &lb, look, enter(number));
    let [_, tall] = TALL;
    let row = Rect::new(row.x, row.bottom() + BETWEEN, row.w, tall);
    ui.canvas.frame(row, 1.0, Theme::RULE);
    let add = at_the_end(row);
    ui.button(add, "Add", look.enabled(false), Act::Nothing);
    // The manual has no way back to the papers.
    let restore = Rect::new(row.x + 6.0, add.y, 200.0, add.h);
    let differs = empty != layout.empty_aircraft();
    let back = Act::Send(Command::Configure(ConfigurationCommand::RestoreEmpty));
    ui.button(restore, "Restore Default", look.enabled(differs), back);
    let top = row.bottom() + BETWEEN;
    let rest = Rect::new(row.x, top, row.w + 6.0, panel.bottom() - top - 6.0);
    stations(ui, view, rest, layout);
}

/// The place of the button at the right end of `row`.
fn at_the_end(row: Rect) -> Rect {
    let [wide, high] = SMALL;
    let high = high.min(row.h - 8.0);
    Rect::new(
        row.right() - 6.0 - wide,
        row.centre().y - high / 2.0,
        wide,
        high,
    )
}

fn stations(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, layout: &MassLayout) {
    let place = (ListId::Popup, area, STATION);
    let count = layout.stations.len();
    forms::list(ui, view.state, place, count, |ui, index, cell| {
        let Some(station) = layout.stations.get(index) else {
            return;
        };
        let row = Rect::new(area.x, cell.y, area.w - 6.0, cell.h - BETWEEN);
        ui.canvas.frame(row, 1.0, Theme::RULE);
        let edit = at_the_end(row);
        let dimmed = ButtonLook::default().enabled(false);
        ui.button(edit, "Edit", dimmed, Act::Nothing);
        let carried = Carried::at(view.suite, index, station, None);
        let told = [
            station.name.clone(),
            format!("Arm {:+.2}", station.arm_in),
            format!("Max {}", carried.most),
        ];
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        let wide = edit.x - row.x - 18.0;
        for (line, text) in told.iter().enumerate() {
            let y = row.centre().y + (line as f32 - 1.0) * LINE;
            ui.canvas.text_fitted(pt(row.x + 9.0, y), style, wide, text);
        }
    });
}
