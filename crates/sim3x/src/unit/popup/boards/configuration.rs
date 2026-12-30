//! What the configuration mode begins with: a button for each of its pages
//! (190-01115-01 Rev. BA, sec. 31.2, figure 31-1).

use sim_glass::{Rect, Theme, Ui};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::configuration::ConfigurationCommand;

use super::super::super::act::{Act, Popup, Tool};
use super::super::super::symbols::Sign;
use super::{Entrance, headed};

/// How many buttons stand side by side.
const COLUMNS: usize = 6;
/// The side of a button, how far the first is beneath the band of the title, and from one row
/// to the next, pixels.
const SIDE: f32 = 132.0;
const DOWN: f32 = 23.0;
const PITCH: f32 = 175.3;

/// The pages in their order. One that sets up nothing of a simulated aircraft cannot be
/// opened.
const PAGES: [(&str, Option<Tool>); 22] = [
    ("System\nInformation", None),
    ("System\nOptions", None),
    ("LRU", None),
    ("ADAHRS", None),
    ("Magnetometer", None),
    ("Aircraft", None),
    ("Weight\n& Balance", Some(Tool::WeightConfiguration)),
    ("Units", None),
    ("Display", None),
    ("Backlight", None),
    ("Sound", None),
    ("RS-232", None),
    ("ARINC 429", None),
    ("PFD", None),
    ("GPS", None),
    ("Navigation", None),
    ("Audio Panel", None),
    ("COM Radio", None),
    ("Transponder", None),
    ("Data Link", None),
    ("Data Log", Some(Tool::DataLogConfiguration)),
    ("Engine\n& Airframe", None),
];

/// Draws them over the whole of `window`, and behind them the button that leaves the mode.
pub(crate) fn configuration(ui: &mut Ui<'_, '_, Act>, window: Rect) {
    let body = headed(ui, window, ("Configuration Mode", Sign::Scope));
    ui.canvas.fill(body, Theme::BENEATH);
    let pages = PAGES.into_iter().map(|(name, page)| {
        let open = page.map(|page| Act::Open(Popup::Tool(page)));
        let is_there = open.is_some();
        Entrance::new(Sign::Scope, name, open.unwrap_or(Act::Nothing)).open(is_there)
    });
    let save = Command::Configure(ConfigurationCommand::SaveAndReboot);
    let question = "Reboot Display And Return To Normal Operation?";
    let ask = Act::Open(Popup::asking(question, Act::Send(save)));
    let leave = Entrance::new(Sign::Return, "Save\n& Reboot", ask);
    let share = body.w / COLUMNS as f32;
    for (index, entrance) in pages.chain([leave]).enumerate() {
        let [column, row] = [index % COLUMNS, index / COLUMNS].map(|at| at as f32);
        let x = body.x + column * share + (share - SIDE) / 2.0;
        let y = body.y + DOWN + row * PITCH;
        entrance.draw(ui, Rect::new(x, y, SIDE, SIDE));
    }
}
