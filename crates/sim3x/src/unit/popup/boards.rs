//! The menus that take a page's place: buttons with the sign and the name of what they open.

mod configuration;

use sim_glass::{ButtonLook, PAGE_BAND, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::command::TunerId;

use super::super::View;
use super::super::act::{Act, Entry, HazardWindow, ListId, Page, PlanWindow, Popup, Setup, Tool};
use super::super::forms;
use super::super::style::bold;
use super::super::symbols::{self, Sign};

pub(crate) use configuration::configuration;

/// How many buttons stand side by side.
const COLUMNS: usize = 4;
/// Size of a button, how far the rows are from one another and how far a button is beneath
/// the head of its row, pixels.
const BUTTON: [f32; 2] = [118.0, 136.0];
const PITCH: f32 = 160.0;
const DOWN: f32 = 17.0;
/// How far beneath the top of its button the sign is, over a name of one line and of two.
const SIGN: [f32; 2] = [60.0, 50.0];
/// The same of the last line of a name, and from a line to the next.
const NAME: f32 = 117.5;
const STEP: f32 = 20.0;
/// What lies over the sign of what cannot be opened now.
const DIMMED: Rgba8 = Rgba8::rgba(0, 0, 0, 150);

/// A button of a menu.
struct Entrance {
    sign: Sign,
    name: &'static str,
    act: Act,
    open: bool,
}

impl Entrance {
    const fn new(sign: Sign, name: &'static str, act: Act) -> Self {
        Self {
            sign,
            name,
            act,
            open: true,
        }
    }

    /// One that a window takes the menu's place from.
    const fn instead(sign: Sign, name: &'static str, popup: Popup) -> Self {
        Self::new(sign, name, Act::Instead(popup))
    }

    fn open(self, open: bool) -> Self {
        Self { open, ..self }
    }

    fn draw(self, ui: &mut Ui<'_, '_, Act>, cell: Rect) {
        let look = ButtonLook::default().enabled(self.open);
        ui.button_body(cell, look);
        let lines = self.name.lines().count();
        let [one, two] = SIGN;
        let down = if lines > 1 { two } else { one };
        let middle = cell.centre().x;
        symbols::picture(ui.canvas, pt(middle, cell.y + down), self.sign);
        let colour = if self.open {
            ui.hit(cell, self.act);
            Theme::WHITE
        } else {
            ui.canvas.fill(cell.inset(4.0), DIMMED);
            Theme::DISABLED
        };
        let style = bold(PageCaps::LABEL, colour);
        for (above, line) in self.name.lines().rev().enumerate() {
            let y = cell.y + NAME - above as f32 * STEP;
            ui.canvas
                .text_fitted(pt(middle, y), style, cell.w - 8.0, line);
        }
    }
}

/// Begins a page of its own with its title and the sign before it, and returns its body.
pub(super) fn headed(ui: &mut Ui<'_, '_, Act>, window: Rect, (title, sign): (&str, Sign)) -> Rect {
    let body = ui.page(window, "", Act::Nothing);
    let band = window.split_top(PAGE_BAND).0;
    forms::titled(ui, band, title, sign.wide(), |canvas, at| {
        symbols::sign(canvas, at, sign);
    });
    body
}

/// Draws a menu with its title and the sign before it.
fn board(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    window: Rect,
    title: (&str, Sign),
    entrances: Vec<Entrance>,
) {
    let body = headed(ui, window, title);
    ui.canvas.fill(body, Theme::BENEATH);
    let rows = entrances.len().div_ceil(COLUMNS);
    let mut entrances = entrances.into_iter().map(Some).collect::<Vec<_>>();
    let [wide, tall] = BUTTON;
    let list = (ListId::Popup, body, PITCH);
    forms::list(ui, view.state, list, rows, |ui, row, cell| {
        let share = body.w / COLUMNS as f32;
        let four = entrances.iter_mut().skip(row * COLUMNS).take(COLUMNS);
        for (column, entrance) in four.enumerate() {
            let x = body.x + column as f32 * share + (share - wide) / 2.0;
            if let Some(entrance) = entrance.take() {
                entrance.draw(ui, Rect::new(x, cell.y + DOWN, wide, tall));
            }
        }
    });
}

/// The main menu.
pub(super) fn main(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let tune = |sign, name, id| Entrance::new(sign, name, Act::Enter(Entry::Frequency(id)));
    let tool = |sign, name, tool| Entrance::instead(sign, name, Popup::Tool(tool));
    // With the instruments on the whole screen there is no page to put the logs on.
    let split = view.state.split;
    let mut entrances = vec![
        tune(Sign::Com(1), "COM 1\nRadio", TunerId::Com(0)),
        tune(Sign::Com(2), "COM 2\nRadio", TunerId::Com(1)),
        tune(Sign::Nav(1), "NAV 1\nRadio", TunerId::Nav(0)),
        tune(Sign::Nav(2), "NAV 2\nRadio", TunerId::Nav(1)),
        Entrance::instead(Sign::Headset, "Audio\nPanel", Popup::Audio),
        Entrance::new(Sign::Sweep, "XPDR", Act::Enter(Entry::Code)),
        Entrance::instead(Sign::Autopilot, "Flight\nControls", Popup::ModeController),
        tool(Sign::Book, "Flight Log", Tool::FlightLog).open(split),
        tool(Sign::Plans, "Flight Plan\nList", Tool::StoredPlans),
        Entrance::instead(Sign::Profile, "VNAV", Popup::Vnav),
        tool(Sign::Track, "Track Log", Tool::TrackLog).open(split),
        Entrance::instead(Sign::Watch, "User\nTimer", Popup::Timer),
        tool(Sign::Flag, "User\nWaypoints", Tool::UserPoints),
        tool(Sign::Scales, "Weight\n& Balance", Tool::WeightBalance),
        Entrance::instead(
            Sign::Tower,
            "Data Link",
            Popup::Hazard(HazardWindow::DataLink),
        ),
    ];
    // A list that is not there is not offered.
    if view.suite.checks.has_file() {
        let list = Act::Show(Page::Checklists);
        entrances.push(Entrance::new(Sign::Checks, "Checklists", list));
    }
    let navigator = Popup::Plan(PlanWindow::Navigator);
    entrances.extend([
        Entrance::instead(Sign::Setup(Setup::Pfd), "PFD", Popup::PfdOptions),
        Entrance::new(Sign::Flag, "Direct-To", Act::DirectTo),
        Entrance::instead(Sign::Navigator, "GPS\nNavigator", navigator),
        Entrance::instead(Sign::Warning, "Emergency", Popup::Emergency),
        Entrance::new(Sign::Toolbox, "Tools", Act::Open(Popup::Tool(Tool::More))),
        Entrance::new(Sign::Callipers, "Setup", Act::Open(Popup::SetupMenu)),
    ]);
    let aircraft = &view.suite.aircraft;
    entrances.retain(|item| match item.act {
        Act::Enter(Entry::Frequency(id)) => aircraft.has_radio(id),
        Act::Instead(Popup::Audio) => aircraft.fitted.audio_panel.is_worked_at_display(),
        Act::Instead(Popup::ModeController) => aircraft.has_own_autopilot(),
        Act::Instead(Popup::Plan(PlanWindow::Navigator)) => aircraft.navigators.external,
        _ => true,
    });
    board(ui, view, window, ("Main Menu", Sign::List), entrances);
}

/// The tools.
pub(super) fn tools(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let open = |sign, name, popup| Entrance::new(sign, name, Act::Open(popup));
    let link = Popup::Hazard(HazardWindow::DataLink);
    let wiping = Popup::Tool(Tool::Cleaning { right: true });
    let entrances = vec![
        open(Sign::Envelope, "Messages", Popup::Messages),
        open(Sign::Tower, "Data Link", link),
        open(Sign::Lamps, "CAS\nMessages", Popup::Tool(Tool::CrewAlerts)),
        open(
            Sign::Discs,
            "Database\nInformation",
            Popup::Tool(Tool::Databases),
        ),
        open(Sign::Cloth, "Screen\nCleaning", wiping),
    ];
    board(ui, view, window, ("Tools", Sign::Toolbox), entrances);
}

/// The pages of the setup.
pub(super) fn setup(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let entrances = [
        ("Data Bar", Setup::DataBar),
        ("Display", Setup::Display),
        ("Sound", Setup::Sound),
        ("Units", Setup::Units),
        ("Time", Setup::Time),
        ("Map", Setup::Map),
        ("Position", Setup::Position),
        ("Alarms", Setup::Alarms),
        ("Airspace", Setup::Airspace),
        ("Bluetooth", Setup::Devices),
        ("PFD", Setup::Pfd),
        ("Engine", Setup::Engine),
        ("XPDR", Setup::Transponder),
        ("Autopilot", Setup::Autopilot),
        ("Flight\nDirector", Setup::Director),
        ("Navigation", Setup::Navigation),
        ("Keyboard", Setup::Keyboard),
    ]
    .into_iter()
    .filter(|(_, page)| {
        view.suite.aircraft.has_own_autopilot()
            || !matches!(page, Setup::Autopilot | Setup::Director)
    })
    .map(|(name, page)| {
        let act = Act::Open(Popup::Setup(page));
        Entrance::new(Sign::Setup(page), name, act)
    });
    let title = ("Setup", Sign::Callipers);
    board(ui, view, window, title, entrances.collect());
}
