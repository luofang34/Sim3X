//! The messages of the system.

use sim_glass::{PageCaps, Rect, Text, Theme, Ui, pt};

use super::super::super::View;
use super::super::super::act::Act;
use super::super::super::forms;
use super::super::super::style::bold;

/// The panel with the messages, in the middle of the page.
const SIZE: [f32; 2] = [550.0, 418.0];
/// How far the line beneath the title is from the sides and the top of the panel.
const RULE: [f32; 2] = [4.0, 34.0];
/// How far the messages are from the sides of the panel, and from one to the next.
const ASIDE: [f32; 2] = [10.0, 7.0];
const PITCH: f32 = 54.0;
/// Distance between two lines of a message.
const LINE: f32 = 19.0;
/// How far a message is from the sides of its row, and what a pitch has more than its lines.
const INSIDE: f32 = 6.0;
const AROUND: f32 = 14.0;

/// The messages whose cause lasts or that have not been read yet, latest first.
pub(crate) fn messages(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    ui.hit(window, Act::Nothing);
    ui.canvas.fill(window, Theme::BENEATH);
    let [wide, tall] = SIZE;
    let panel = Rect::centred(window.centre(), wide, tall);
    ui.window(panel, "Messages", Some(Act::Nothing));
    let [aside, down] = RULE;
    let list = panel.part([0.0, down], [wide - aside, tall - down - aside]);
    let messages = &view.suite.alerts.messages;
    if messages.is_empty() {
        forms::nothing(ui, list, "No Messages");
    }
    // Every row is as high as the longest message needs.
    let [left, right] = ASIDE;
    let room = list.w - left - right - 2.0 * INSIDE;
    let lines = messages.iter().map(|message| {
        let (_, lines) = lettered(ui, room, &message.text);
        lines.len()
    });
    let most = lines.max().unwrap_or_default() as f32;
    let place = (list, ASIDE, most.mul_add(LINE, AROUND).max(PITCH));
    forms::kept(ui, view.state, place, messages.len(), |ui, index, row| {
        if let Some(message) = messages.get(index) {
            told(ui, row, &message.text);
        }
    });
    let under = [aside, wide - aside].map(|x| pt(panel.x + x, panel.y + down));
    ui.canvas.path(&under, 1.0, Theme::WHITE);
}

/// A message in one line, or in lower ones that fit `room`.
fn lettered(ui: &mut Ui<'_, '_, Act>, room: f32, text: &str) -> (Text, Vec<String>) {
    let usual = bold(PageCaps::ROW, Theme::WHITE);
    if ui.canvas.width(usual, text) <= room {
        return (usual, vec![text.to_owned()]);
    }
    let lower = usual.sized(PageCaps::LABEL);
    (lower, forms::wrapped(ui, lower, room, text))
}

/// Letters a message at the left of its row.
fn told(ui: &mut Ui<'_, '_, Act>, row: Rect, text: &str) {
    let room = row.w - 2.0 * INSIDE;
    let (style, lines) = lettered(ui, room, text);
    let count = lines.len();
    let first = row.centre().y - 1.0 - (count.saturating_sub(1)) as f32 * LINE / 2.0;
    for (index, line) in lines.iter().enumerate() {
        let at = pt(row.x + INSIDE, first + index as f32 * LINE);
        ui.canvas.text_fitted(at, style.left(), room, line);
    }
}
