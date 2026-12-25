//! The options of the flight instruments, the timer, the messages and the choice of a
//! data field.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, NavCommand, Select, Setting};
use sim3x_avionics::suite::alerts::MinimumsStage;
use sim3x_avionics::suite::nav::BearingSource;
use sim3x_avionics::suite::settings::{DataField, Inset, PfdSetup};
use sim3x_avionics::suite::timers::TimerCommand;

use super::super::View;
use super::super::act::{Act, Choices, Entry, FieldPlace, ListId, Popup, Setup};
use super::super::fields;
use super::super::forms::{self, Row, Tile};
use super::super::style::{bold, duration};
use super::super::{page, pfd};

/// A choice among the values of a setting of the flight display.
pub(super) fn pfd_choice<T: Copy + PartialEq>(
    setup: PfdSetup,
    name: &str,
    now: T,
    values: &[(&str, T)],
    put: impl Fn(&mut PfdSetup, T),
) -> Row {
    let chosen = values.iter().position(|(_, value)| *value == now);
    let options = values
        .iter()
        .map(|(label, value)| {
            let mut changed = setup;
            put(&mut changed, *value);
            let act = Act::SendClose(Command::Set(Setting::Pfd(changed)));
            ((*label).to_owned(), act)
        })
        .collect();
    Row::choice(name, chosen.unwrap_or(0), options)
}

const INSETS: [(&str, Inset); 6] = [
    ("Off", Inset::Off),
    ("Map", Inset::Map),
    ("Traffic", Inset::Traffic),
    ("Flight Plan", Inset::FlightPlan),
    ("Nearest Airports", Inset::NearestAirports),
    ("G Meter", Inset::GMeter),
];

fn bearing(suite: &Suite, name: &str, index: u8) -> Row {
    let mut sources = vec![
        ("Off", BearingSource::Off),
        ("GPS", BearingSource::Gps),
        ("VLOC 1", BearingSource::Vloc(0)),
        ("VLOC 2", BearingSource::Vloc(1)),
        ("Best Airport", BearingSource::BestAirport),
        ("Nearest Airport", BearingSource::NearestAirport),
    ];
    let receivers = suite.aircraft.nav_receivers;
    sources.retain(|(_, source)| !matches!(source, BearingSource::Vloc(n) if *n >= receivers));
    let now = suite.nav.bearing_sources.get(usize::from(index));
    let chosen = sources.iter().position(|(_, source)| Some(source) == now);
    let options = sources
        .iter()
        .map(|(label, source)| {
            let command = Command::Nav(NavCommand::Bearing(index, *source));
            ((*label).to_owned(), Act::SendClose(command))
        })
        .collect();
    Row::choice(name, chosen.unwrap_or(0), options)
}

/// Height of a row of that window with what is around it, pixels.
const ROW_H: f32 = 113.0;

/// Size of the window with the options of the flight instruments: as on page 145 of the guide,
/// and a row higher where there is a choice of sources, as on page 333.
pub(super) fn size(suite: &Suite) -> [f32; 2] {
    let above = if has_sources(suite) { ROW_H } else { 0.0 };
    [549.0, 425.0 + above]
}

/// Whether a navigator of another maker plans as well, and whether the needle follows more
/// than the satellites.
fn sources(suite: &Suite) -> [bool; 2] {
    let aircraft = &suite.aircraft;
    [aircraft.navigators.external, aircraft.nav_receivers > 0]
}

fn has_sources(suite: &Suite) -> bool {
    sources(suite).contains(&true)
}

/// Whose plan is flown, and what the needle follows, each a button that turns to the next.
fn pfd_sources(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, row: Rect) {
    let suite = view.suite;
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let plan = page::plan_source(view);
    let needle = Act::Send(Command::Nav(NavCommand::NextSource));
    if let Row::Value(_, _, act) = super::navigator::needle_source(suite) {
        ui.hit(row.part([308.0, 36.0], [137.5, 28.0]), act);
    }
    let offered = [
        plan.map(|p| ("FPL Source", p.value.unwrap_or_default(), look, p.act)),
        Some((
            "CDI Source",
            pfd::needle_name(suite),
            look.coloured(pfd::needle_colour(suite)),
            needle,
        )),
    ];
    let offered = offered.into_iter().zip(sources(suite));
    let offered: Vec<_> = offered
        .filter_map(|(v, there)| v.filter(|_| there))
        .collect();
    let wide = 204.0 * offered.len() as f32 - 38.5;
    for (index, (name, shown, look, act)) in (0_u8..).zip(offered) {
        let x = (row.w - wide) / 2.0 + 204.0 * f32::from(index);
        forms::framed(ui, row.part([x, 48.5], [165.5, 97.5]), name);
        let place = row.part([x + 14.0, 65.5], [137.5, TALL]);
        ui.button(place, &shown, look, act);
    }
}

/// The options of the flight instruments.
pub(super) fn pfd(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    ui.window(window, "PFD Options", Some(Act::Nothing));
    let window = if has_sources(view.suite) {
        pfd_sources(ui, view, window);
        window.split_top(ROW_H).1
    } else {
        window
    };
    let suite = view.suite;
    let setup = suite.settings.pfd;
    let [left, right] = setup.insets;
    let framed = [
        ("Inset Windows", [12.5, 48.5], [524.0, 97.5]),
        ("Bearing Pointers", [12.5, 161.5], [388.0, 97.0]),
        ("Timer", [12.5, 274.5], [252.0, 97.0]),
        ("Minimums", [275.0, 274.5], [125.5, 97.0]),
    ];
    for (name, at, size) in framed {
        forms::framed(ui, window.part(at, size), name);
    }
    let mut insets = INSETS.to_vec();
    if suite.aircraft.load_dial.is_none() {
        insets.retain(|(_, inset)| *inset != Inset::GMeter);
    }
    let left = pfd_choice(setup, "Left Inset Window", left, &insets, |s, inset| {
        s.insets = [inset, s.insets[1]];
    });
    let right = pfd_choice(setup, "Right Inset Window", right, &insets, |s, inset| {
        s.insets = [s.insets[0], inset];
    });
    let first = bearing(suite, "Bearing Pointer 1", 0);
    let second = bearing(suite, "Bearing Pointer 2", 1);
    let lists = [
        (left, [43.5, 65.5], 198.5),
        (right, [306.0, 65.5], 198.5),
        (first, [23.0, 178.0], 172.0),
        (second, [217.5, 178.0], 172.0),
    ];
    for (list, at, wide) in lists {
        if let Row::Value(_, chosen, act) = list {
            let chosen = chosen.replace(" Airport", "\nAirport");
            forms::drop_down(ui, window.part(at, [wide, TALL]), &chosen, act);
        }
    }
    for (x, y) in [(274.0, 66.5), (205.7, 179.5)] {
        let between = [
            pt(window.x + x, window.y + y),
            pt(window.x + x, window.y + y + 66.0),
        ];
        ui.canvas.path(&between, 1.0, Theme::EDGE);
    }
    beside_the_pointers(ui, suite, window.part([421.5, 161.5], [SHORT[0], 97.0]));
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let more = Act::Instead(Popup::Setup(Setup::Pfd));
    let place = window.part([421.5, 290.5], SHORT);
    ui.button(place, "More\nOptions...", look, more);
    pfd_timer(ui, view, window);
    pfd_minimums(ui, view, window.part([285.0, 290.5], SHORT));
    let foot = window.part([0.0, 383.0], [window.w, 32.0]);
    super::menus::to_main_menu(ui, foot);
}

/// The source of the course needle, and above it GPS steering where the display tells an
/// autopilot of another maker where to turn (page 333).
fn beside_the_pointers(ui: &mut Ui<'_, '_, Act>, suite: &Suite, place: Rect) {
    if suite.aircraft.has_own_autopilot() && suite.aircraft.load_dial.is_some() {
        let reset = Act::Send(Command::Select(Select::ResetG));
        ui.button(
            place.part([0.0, 16.5], SHORT),
            "Reset\nG Meter",
            ButtonLook::default().sized(PageCaps::ROW),
            reset,
        );
        return;
    }
    let source = if suite.aircraft.has_own_autopilot() {
        place.part([0.0, 16.5], SHORT)
    } else {
        let on = suite.selections.gps_steering;
        let toggle = Act::Send(Command::Select(Select::GpsSteering(!on)));
        let [above, beneath] = [0, 1].map(|row| place.cell([1, 2], [0, row], 5.0));
        Tile::new("GPSS", toggle).lamp(on).draw(ui, above);
        beneath
    };
    let look = ButtonLook::default().sized(PageCaps::ROW);
    if let Row::Value(name, chosen, act) = super::navigator::needle_source(suite) {
        ui.setting(source, &name, &chosen, look, act);
    }
}

/// Height of the buttons of that window, and size of the short ones.
const TALL: f32 = 70.5;
const SHORT: [f32; 2] = [104.5, TALL];

fn pfd_timer(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let timer = view.suite.timers.user;
    let (name, toggle) = if timer.running {
        ("Stop", TimerCommand::Stop)
    } else {
        ("Start", TimerCommand::Start)
    };
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let run = window.part([25.5, 290.5], [140.0, TALL]);
    ui.setting(run, name, "", look, Act::Send(Command::Timer(toggle)));
    let time = pt(run.centre().x, run.y + 43.5);
    let style = bold(PageCaps::VALUE, Theme::WHITE);
    ui.canvas.text(time, style, &duration(timer.elapsed_s));
    let reset = window.part([180.0, 290.5], [70.0, TALL]);
    let act = Act::Send(Command::Timer(TimerCommand::Reset));
    ui.button(reset, "Reset", look, act);
}

/// The altitude the crew is warned at.
fn pfd_minimums(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, place: Rect) {
    let set = view.suite.selections.minimums_ft;
    let look = ButtonLook::default().sized(PageCaps::ROW);
    let act = Act::Enter(Entry::Minimums);
    let Some(ft) = set else {
        return ui.button(place, "Set...", look, act);
    };
    ui.button(place, "", look, act);
    let colour = if view.suite.alerts.minimums == MinimumsStage::Reached {
        Theme::YELLOW
    } else {
        Theme::CYAN
    };
    let style = bold(PageCaps::ROW, colour);
    let figure = (&*format!("{ft:.0}"), "FT");
    forms::measured_within(ui, place.centre(), style, place.w - 12.0, figure);
}

/// The timer.
pub(super) fn timer(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let inside = ui.window(window, "Timer", Some(Act::Nothing));
    let timer = view.suite.timers.user;
    let (name, command) = if timer.running {
        ("Stop", TimerCommand::Stop)
    } else {
        ("Start", TimerCommand::Start)
    };
    let (run, reset) = inside.inset(5.0).split_left(inside.w * 0.62);
    let time = duration(timer.elapsed_s);
    let look = ButtonLook::default().sized(PageCaps::VALUE);
    let act = Act::Send(Command::Timer(command));
    ui.setting(run.inset(3.0), name, &time, look, act);
    let act = Act::Send(Command::Timer(TimerCommand::Reset));
    ui.button(reset.inset(3.0), "Reset", look, act);
}

/// The data fields that can stand where was pressed, with their present values.
pub(super) fn fields(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, place: FieldPlace) {
    let inside = ui.window(window, "Select Data Field", Some(Act::Nothing));
    let offered: Vec<DataField> = match place {
        FieldPlace::Bar(_) => DataField::of_the_bar(&view.suite.aircraft).collect(),
        FieldPlace::Page(_) => DataField::of_the_page(&view.suite.aircraft).collect(),
    };
    let place = (ListId::Popup, inside, 44.0);
    forms::list(ui, view.state, place, offered.len(), |ui, index, cell| {
        let Some(field) = offered.get(index) else {
            return;
        };
        let cell = cell.inset(2.0);
        ui.button_body(cell, sim_glass::ButtonLook::default());
        let shown = fields::value(view.suite, *field);
        let y = cell.centre().y;
        ui.canvas.text(
            pt(cell.x + 10.0, y),
            bold(PageCaps::ROW, Theme::CYAN).left(),
            field.label(),
        );
        ui.canvas.text_fitted(
            pt(cell.x + 144.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            cell.w - 274.0,
            field.title(),
        );
        let value = bold(PageCaps::ROW, Theme::MAGENTA);
        let right = pt(cell.right() - 10.0, y);
        forms::measured(ui, right, value, (&shown.text, shown.unit));
        ui.hit(cell, Act::Field(*field));
    });
}

/// A list of names, each doing something.
pub(crate) fn chooser(title: &str, options: Vec<(String, Act)>) -> Act {
    Act::Open(Popup::Choices(Box::new(Choices {
        title: title.to_owned(),
        options,
        chosen: None,
    })))
}
