//! What helps in an emergency: the code and the frequency everybody watches, the airport
//! that is the best to glide to, and the checklists.

mod mode;
#[cfg(test)]
mod tests;

use sim_glass::{ButtonLook, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::navdata::{Airport, NavPoint};
use sim3x_avionics::suite::glide::LandingRunway;
use sim3x_avionics::suite::radios::GUARD_KHZ;

use super::super::View;
use super::super::act::Act;
use super::super::forms::{self, Tile};
use super::super::page::{self, called};
use super::super::style::{bold, compass};
use super::super::symbols::{self, Ground};

/// The code of an aircraft in distress.
const DISTRESS: u16 = 0o7700;
/// The widths of the buttons at the foot of the window, pixels.
const BACK_W: f32 = 104.0;
const LIST_W: f32 = 140.0;

fn send(command: RadioCommand) -> Act {
    Act::Send(Command::Radio(command))
}

/// Offers `khz` to the first radio.
fn tune(khz: u32) -> Act {
    send(RadioCommand::Standby(TunerId::Com(0), khz))
}

fn has_glide(suite: &Suite) -> bool {
    suite.aircraft.navigators.emergency_glide.is_fitted()
}

/// Size of the window: that of an aircraft with the emergency glide has more to say.
pub(super) fn size(suite: &Suite) -> [f32; 2] {
    [480.0, if has_glide(suite) { 580.0 } else { 470.0 }]
}

/// Draws the window.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let inside = ui.window(window, "Emergency", Some(Act::Nothing));
    let (calls, rest) = inside.split_top(92.0);
    ui.canvas.frame(calls.inset(2.0), 1.5, Theme::RULE);
    let look = ButtonLook::default();
    let khz = f64::from(GUARD_KHZ) / 1_000.0;
    let buttons = [
        (
            "Squawk\n7700".to_owned(),
            send(RadioCommand::Code(DISTRESS)),
        ),
        (format!("Tune COM\n{khz:.3}"), tune(GUARD_KHZ)),
    ];
    for (index, (name, act)) in buttons.into_iter().enumerate() {
        let half = calls.cell([2, 1], [index, 0], 0.0);
        let place = Rect::centred(half.centre(), 132.0, 62.0);
        ui.button(place, &name, look, act);
    }
    let (middle, foot) = rest.split_bottom(64.0);
    let framed = Rect::new(middle.x, middle.y + 6.0, middle.w, middle.h - 14.0);
    if has_glide(view.suite) {
        let between = foot.w - BACK_W - LIST_W;
        let between = Rect::new(foot.x + BACK_W, foot.y, between, foot.h);
        mode::draw(ui, view, framed, between);
    } else {
        let framed = forms::group(ui, framed, "Best Glide Airport");
        best(ui, view, framed);
    }
    let (back, more) = foot.split_left(foot.w * 0.5);
    Tile::back().draw(ui, Rect::new(back.x, back.y, BACK_W, back.h));
    let place = Rect::new(more.right() - LIST_W, more.y, LIST_W, more.h);
    let lists = page::emergency_checklists(&view.suite.checks);
    let look = look.enabled(lists.is_some());
    let act = lists.unwrap_or(Act::Nothing);
    ui.button(place, "Emergency\nChecklist", look, act);
}

/// The airport to glide to, its runway and its wind.
fn best(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let glide = &view.suite.glide;
    let Some((point, runway)) = glide.best.as_ref().zip(glide.runway.as_ref()) else {
        forms::nothing(ui, area, "None Within Glide Range");
        return;
    };
    let (button, told) = area.split_top(64.0);
    airport(ui, view, button, [21.0, 45.0], point);
    landing(
        ui,
        view,
        told,
        point,
        &described(runway.ident.as_deref(), runway),
    );
}

/// What is told of the runway and the wind there.
fn landing(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, told: Rect, point: &NavPoint, runway: &str) {
    let line = |down: f32| pt(told.centre().x, told.y + down);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    ui.canvas.text_fitted(line(28.0), style, told.w, runway);
    ui.canvas
        .text_fitted(line(58.0), style, told.w, &wind(view, &point.ident));
}

/// The button with the airport's name and the frequency it is called on, which it offers
/// to the first radio. Its two lines are so far below its edge.
fn airport(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    button: Rect,
    lines: [f32; 2],
    point: &NavPoint,
) {
    let known = view.db.airport(&point.ident);
    let station = known.as_ref().and_then(|known| heard(known));
    ui.button_body(button, ButtonLook::default());
    let (named, tuned) = button.split_left(button.w * 0.68);
    let [upper, lower] = lines.map(|down| button.y + down);
    symbol(ui, view, pt(named.x, upper), point, Theme::WHITE);
    arrowhead(ui, pt(named.x + 26.0, lower));
    name(ui, named, lower, point);
    let Some((name, khz)) = station else {
        return;
    };
    divided(ui, button, tuned.x);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let middle = tuned.centre().x;
    let text = format!("{:.3}", f64::from(khz) / 1_000.0);
    ui.canvas.text(
        pt(middle, upper),
        bold(PageCaps::VALUE, Theme::WHITE),
        &text,
    );
    ui.canvas
        .text_fitted(pt(middle, lower), style, tuned.w - 8.0, name);
    ui.hit(button, tune(khz));
}

/// How far from the left of a button its lettering begins, clear of the symbol.
const LETTERS_X: f32 = 40.0;

/// The symbol of an airport and its identifier, in `colour`, on the line that begins `at`.
fn symbol(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, at: Point, point: &NavPoint, colour: Rgba8) {
    let place = (pt(at.x + 21.0, at.y), 11.0);
    symbols::known(ui.canvas, view.db, place, point, Ground::Coloured);
    ui.canvas.text(
        pt(at.x + LETTERS_X, at.y),
        bold(PageCaps::VALUE, colour).left(),
        &point.ident,
    );
}

/// The name of an airport within `named`, on the line at `y`.
fn name(ui: &mut Ui<'_, '_, Act>, named: Rect, y: f32, point: &NavPoint) {
    let left = named.x + LETTERS_X;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let wide = named.right() - left - 6.0;
    ui.canvas
        .text_fitted(pt(left, y), style.left(), wide, &point.name);
}

/// The line at `x` between the two parts of a button.
fn divided(ui: &mut Ui<'_, '_, Act>, button: Rect, x: f32) {
    let [top, bottom] = [button.y + 3.0, button.bottom() - 3.0].map(|y| pt(x, y));
    ui.canvas.line(top, bottom, 1.5, Theme::RULE);
}

/// What answers at an airport and on which frequency. A tower that closes leaves its
/// frequency to the traffic.
fn heard(airport: &Airport) -> Option<(&str, u32)> {
    let (service, khz) = called(airport)?;
    let mut lines = airport.frequencies.iter();
    let common = lines.any(|line| line.khz == khz && line.is_common());
    let name = match (service.contains("Tower"), common) {
        (true, true) => "Tower/CTAF",
        (false, true) => "CTAF",
        (_, false) => service,
    };
    Some((name, khz))
}

fn arrowhead(ui: &mut Ui<'_, '_, Act>, tip: Point) {
    let back = tip.x - 11.0;
    let head = [tip, pt(back, tip.y - 6.0), pt(back, tip.y + 6.0)];
    ui.canvas.polygon(&head, Theme::GREEN);
}

/// What the database has of the runway called `ident`, and nothing in the place of what it
/// has not.
fn described(ident: Option<&str>, runway: &LandingRunway) -> String {
    let named = ident.map_or_else(|| "Runway".to_owned(), |ident| format!("Runway {ident}"));
    let long = runway.length_ft;
    let size = match runway.width_ft {
        Some(wide) => format!("{long:.0} x {wide:.0} ft"),
        None => format!("{long:.0} ft"),
    };
    let surface = runway.hard.map(|hard| if hard { "Hard" } else { "Soft" });
    let surface = surface.map(|surface| format!("{surface} Surface"));
    let parts = [Some(named), Some(size), surface];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    parts.join("   ")
}

/// The wind the airport reports.
fn wind(view: &View<'_>, ident: &str) -> String {
    let weather = view.suite.sensed.weather.as_ref();
    let mut reports = weather.iter().flat_map(|weather| &weather.metars);
    match reports.find(|report| report.ident == ident) {
        None => "Wind ____".to_owned(),
        Some(report) if report.wind_kt < 0.5 => "Wind Calm".to_owned(),
        Some(report) => {
            let from = report
                .wind_deg
                .map_or_else(|| "Variable".to_owned(), |deg| format!("{}°", compass(deg)));
            format!("Wind {from} at {:.0} kt", report.wind_kt)
        }
    }
}
