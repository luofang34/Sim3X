//! The external GPS navigator: a unit of its own, with its plan and its keys. It is drawn as
//! a unit and not as a window of the display, so that nobody takes one plan for the other.

use sim_glass::{Align, ButtonLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, NavCommand};
use sim3x_avionics::navdata::ProcedureKind;
use sim3x_avionics::suite::emergency_glide::GlideCommand;
use sim3x_avionics::suite::fms::{
    Navigation, NavigatorCommand, NavigatorMessage, NavigatorUnit, PlanCommand, PlanSource,
    WidestScale,
};
use sim3x_avionics::suite::nav::NavSource;

use super::super::View;
use super::super::act::{Act, ListId, PlanWindow, Popup};
use super::super::fields::to_magnetic;
use super::super::forms::{self, Row, Tile};
use super::super::page::{Listed, plan_list};
use super::super::planning::Worked;
use super::super::style::{bold, compass};
use super::menus::procedures_airport;

/// Height of the band a message stands on.
const MESSAGE_H: f32 = 38.0;
/// The receiver that is part of the unit.
const RECEIVER: NavSource = NavSource::Vloc(0);

/// Draws the unit.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let screen = casing(ui, window);
    let unit = &view.suite.fms.navigator;
    if !unit.is_on() {
        forms::nothing(ui, screen, "The GPS navigator is not working");
        return;
    }
    let (told, rest) = screen.split_top(28.0);
    annunciations(ui, told, view.suite);
    let rest = turn(ui, rest, view.suite);
    let rest = question(ui, rest, unit);
    let rest = messages(ui, rest, unit);
    let rest = offered(ui, rest, view.suite);
    let rest = hold_to_skip(ui, rest, &unit.flown);
    let body = super::footer(ui, rest, keys(view, &unit.flown));
    if let Some(listed) = Listed::of(Worked::Navigator, view.suite) {
        plan_list(ui, view, (ListId::Popup, body), &listed, Vec::new());
    }
}

/// The unit's face round its screen. Returns the screen.
fn casing(ui: &mut Ui<'_, '_, Act>, window: Rect) -> Rect {
    ui.hit(window, Act::Nothing);
    let metal = Rgba8::rgb(74, 78, 84);
    let edge = Some((2.0, Rgba8::rgb(150, 156, 162)));
    ui.canvas.rounded(window, 16.0, Some(metal), edge);
    let (head, rest) = window.split_top(34.0);
    let name = bold(PageCaps::ROW, Theme::WHITE);
    ui.canvas.text(head.centre(), name, "GPS NAVIGATOR");
    let glass = Rect::new(rest.x + 14.0, rest.y, rest.w - 28.0, rest.h - 14.0);
    ui.canvas
        .rounded(glass, 4.0, Some(Theme::BLACK), Some((1.5, Theme::EDGE)));
    glass.inset(6.0)
}

/// What the unit gives the needle, the phase of the flight with the scale the crew has set,
/// and what keeps the plan from going on by itself.
fn annunciations(ui: &mut Ui<'_, '_, Act>, area: Rect, suite: &Suite) {
    let unit = &suite.fms.navigator;
    let flown = &unit.flown;
    let y = area.centre().y;
    let style = bold(PageCaps::ROW, Theme::MAGENTA);
    let phase = match flown.guidance {
        Some(_) => flown.unit_phase_name(),
        None if unit.advice.reckoned.is_some() => "DR",
        None => "",
    };
    let scale = match unit.widest {
        WidestScale::Auto => String::new(),
        set => format!("   {}", scale_name(set)),
    };
    let given = if needle(suite) == Some(RECEIVER) {
        (bold(PageCaps::ROW, Theme::GREEN), "VLOC   ")
    } else {
        (style, "GPS   ")
    };
    let runs = [given, (style, phase), (style, scale.as_str())];
    ui.canvas.runs(pt(area.x + 8.0, y), Align::Left, &runs);
    if unit.advice.low_altitude {
        let low = bold(PageCaps::ROW, Theme::YELLOW);
        ui.canvas.text(area.centre(), low, "LOW ALT");
    }
    let halted = if flown.is_suspended() {
        "SUSP"
    } else if flown.obs_deg().is_some() {
        "OBS"
    } else {
        return;
    };
    let right = pt(area.right() - 8.0, y);
    ui.canvas
        .text(right, bold(PageCaps::ROW, Theme::YELLOW).right(), halted);
}

/// The seconds that are left until the next turn. The words are assumed.
fn turn(ui: &mut Ui<'_, '_, Act>, area: Rect, suite: &Suite) -> Rect {
    let Some(turn) = suite.fms.navigator.advice.turn else {
        return area;
    };
    let (band, rest) = area.split_top(MESSAGE_H);
    let onto = turn.course_deg.map_or_else(String::new, |deg| {
        format!("to {}° ", compass(to_magnetic(suite, deg)))
    });
    let words = format!("Turn {onto}in {} s", turn.in_s);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    ui.canvas.text(band.centre(), style, &words);
    rest
}

/// What the unit asks at the missed approach point.
fn question(ui: &mut Ui<'_, '_, Act>, area: Rect, unit: &NavigatorUnit) -> Rect {
    if !unit.advice.asks_missed {
        return area;
    }
    let (band, rest) = area.split_top(MESSAGE_H);
    let half = band.w / 2.0;
    let stay = Command::Navigator(NavigatorCommand::RemainSuspended);
    let fly = Worked::Navigator.command(PlanCommand::MissedApproach);
    let answers = [
        ("Remain Suspended", stay),
        ("Activate GPS Missed Approach", fly),
    ];
    let look = ButtonLook::default().sized(PageCaps::LABEL);
    for (place, (words, command)) in answers.into_iter().enumerate() {
        let button = Rect::new(band.x + half * place as f32, band.y, half, band.h);
        ui.button(button.inset(2.0), words, look, Act::Send(command));
    }
    rest
}

/// What the unit tells its crew, yellow until it is read. Touching it reads it.
fn messages(ui: &mut Ui<'_, '_, Act>, area: Rect, unit: &NavigatorUnit) -> Rect {
    let read = || Act::Send(Command::Navigator(NavigatorCommand::ReadMessages));
    let colour = if unit.unread {
        Theme::YELLOW
    } else {
        Theme::WHITE
    };
    let look = ButtonLook::default().sized(PageCaps::ROW).coloured(colour);
    let mut rest = area;
    for message in &unit.messages {
        let (band, below) = rest.split_top(MESSAGE_H);
        let act = if *message == NavigatorMessage::PlanReceived {
            let answer = Act::Open(Popup::Plan(PlanWindow::Received(Worked::Navigator)));
            Act::All(vec![read(), answer])
        } else {
            read()
        };
        ui.button(band.inset(2.0), &words(unit, *message), look, act);
        rest = below;
    }
    rest
}

/// A message, with the seconds that are left where it counts them.
fn words(unit: &NavigatorUnit, message: NavigatorMessage) -> String {
    let left_s = unit.advice.parallel_ends_s;
    match left_s.filter(|_| message == NavigatorMessage::ParallelEnds) {
        Some(left_s) => format!("{} in {left_s:.0} seconds.", message.text()),
        None => message.text().to_owned(),
    }
}

/// The airport that has come within reach of a glide that goes to none. Touching it has the
/// unit steer there.
fn offered(ui: &mut Ui<'_, '_, Act>, area: Rect, suite: &Suite) -> Rect {
    let Some(airport) = suite.offered_airport() else {
        return area;
    };
    let (band, rest) = area.split_top(MESSAGE_H);
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let act = Act::Send(Command::EmergencyGlide(GlideCommand::FlyOffered));
    let name = format!("Glide To {}", airport.ident);
    ui.button(band.inset(2.0), &name, look.coloured(Theme::CYAN), act);
    rest
}

/// The hold on the way in to the approach being flown. Touching it leaves it out.
fn hold_to_skip(ui: &mut Ui<'_, '_, Act>, area: Rect, flown: &Navigation) -> Rect {
    let Some(hold) = flown.hold_ahead() else {
        return area;
    };
    let (band, rest) = area.split_top(MESSAGE_H);
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let act = Act::Send(Worked::Navigator.command(PlanCommand::SkipHold));
    let name = format!("Skip Hold {}", hold.ident());
    ui.button(band.inset(2.0), &name, look.coloured(Theme::CYAN), act);
    rest
}

fn scale_name(scale: WidestScale) -> String {
    match scale {
        WidestScale::Auto => "Auto".to_owned(),
        set => format!("{:.1} NM", set.nm()),
    }
}

/// The widest scale of the needle, in the menu of the unit.
pub(super) fn scale_row(suite: &Suite) -> Row {
    let scales = [
        WidestScale::Auto,
        WidestScale::Enroute,
        WidestScale::Terminal,
        WidestScale::Approach,
    ];
    let now = suite.fms.navigator.widest;
    let chosen = scales.iter().position(|scale| *scale == now);
    let set = |scale| Act::SendClose(Command::Navigator(NavigatorCommand::Scale(scale)));
    let options = scales.map(|scale| (scale_name(scale), set(scale)));
    Row::choice("CDI Scale", chosen.unwrap_or(0), options.to_vec())
}

/// The keys at the foot of the unit.
fn keys(view: &View<'_>, flown: &Navigation) -> Vec<Tile> {
    let airport = procedures_airport(view);
    let known = airport.is_some();
    let procedures = Popup::Procedures {
        airport: airport.unwrap_or_default(),
        kind: ProcedureKind::Approach,
    };
    vec![
        needle_key(view.suite),
        Tile::new("Direct-To", Act::Open(Popup::Direct)),
        Tile::new("Procedures", Act::Open(procedures)).enabled(known),
        hold_key(view, flown),
        Tile::new("Menu", Act::Open(Popup::WindowMenu)),
    ]
}

/// What the needle of the display follows of this unit: its plan, its receiver, or neither.
fn needle(suite: &Suite) -> Option<NavSource> {
    let leads = suite.fms.source == PlanSource::Navigator;
    let source = suite.nav.source;
    (leads && [NavSource::Gps, RECEIVER].contains(&source)).then_some(source)
}

/// The key that changes the needle of the display between the plan and the receiver of this
/// unit. It does nothing for a needle that follows another one.
fn needle_key(suite: &Suite) -> Tile {
    let other = needle(suite).map(|source| match source {
        NavSource::Gps => RECEIVER,
        NavSource::Vloc(_) => NavSource::Gps,
    });
    let act = other.map_or(Act::Nothing, |source| {
        Act::Send(Command::Nav(NavCommand::Source(source)))
    });
    Tile::new("CDI", act).enabled(other.is_some())
}

/// The key that holds the course of the leg and lets it go. On a leg along no such course it
/// stops the plan instead, and it lets one go on that waits.
fn hold_key(view: &View<'_>, flown: &Navigation) -> Tile {
    let worked = Worked::Navigator;
    let send = |command| Act::Send(worked.command(command));
    if flown.is_suspended() {
        return Tile::new("SUSP", send(PlanCommand::Resume)).lamp(true);
    }
    let held = flown.obs_deg().is_some();
    if flown.leg.is_some() && !held && !flown.takes_a_course() {
        return Tile::new("SUSP", send(PlanCommand::Suspend));
    }
    let course = worked.course(view.suite).filter(|_| !flown.on_vectors());
    let act = match course {
        _ if held => send(PlanCommand::Obs(None)),
        Some(course) => send(PlanCommand::Obs(Some(course))),
        None => Act::Nothing,
    };
    let key = Tile::new("OBS", act).lamp(held);
    key.enabled(held || course.is_some())
}
pub(super) fn needle_source(suite: &Suite) -> Row {
    let plan = |source| Act::Send(Command::Plan(PlanCommand::Source(source)));
    let needle = |source| Act::SendClose(Command::Nav(NavCommand::Source(source)));
    let along = |source| Act::All(vec![plan(source), needle(NavSource::Gps)]);
    let (gps, vloc) = (NavSource::Gps, NavSource::Vloc);
    let mut options: Vec<_> = (0..suite.aircraft.nav_receivers)
        .map(|n| (suite.receiver_name(n), (vloc(n), None), needle(vloc(n))))
        .collect();
    let ours = (gps, Some(PlanSource::Internal));
    if suite.aircraft.navigators.external {
        let theirs = (gps, Some(PlanSource::Navigator));
        options.insert(0, ("GPS".to_owned(), theirs, along(PlanSource::Navigator)));
        options.push(("Internal GPS".to_owned(), ours, along(PlanSource::Internal)));
    } else {
        options.insert(0, ("GPS".to_owned(), ours, needle(gps)));
    }
    let now = suite.nav.source;
    let now = (now, (now == gps).then_some(suite.fms.source));
    let chosen = options.iter().position(|(_, source, _)| *source == now);
    let options = options.into_iter().map(|(name, _, act)| (name, act));
    Row::choice("CDI Source", chosen.unwrap_or(0), options.collect())
}
