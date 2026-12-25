//! Rows of names, values and switches, and grids of buttons: what most windows are made
//! of.

mod kept;
mod measured;
mod parts;
mod side;
mod tabs;
mod turning;

use sim_glass::{ButtonLook, ListLook, PageCaps, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::settings::DisplaySetup;

use super::act::{Act, Choices, Entry, ListId, Popup, Slider};
use super::pad::keys::{Sign, key};
use super::state::State;
use super::style::bold;
pub(crate) use kept::kept;
pub(crate) use measured::{
    measured, measured_from, measured_setting, measured_width, measured_within, rimmed_measured,
    setting, valued, written,
};
pub(crate) use parts::{Face, Part, joined, parts};
pub(crate) use side::{side_tab, side_tabs};
pub(crate) use tabs::{first_tabs, tab, tabs, tabs_apart, tabs_round, titled};
pub(crate) use turning::turning;

/// Height of a row.
pub(crate) const ROW: f32 = 48.0;
/// Room between two lines of a name.
pub(crate) const LINE_GAP: f32 = 6.0;
/// The line round a row of a panel.
pub(crate) const ROUND_ROW: Rgba8 = Rgba8::rgb(62, 67, 72);
/// Gap between buttons.
pub(crate) const GAP: f32 = 6.0;

/// A row of a form.
#[derive(Debug, Clone)]
pub(crate) enum Row {
    /// A name and a value that pressing changes.
    Value(String, String, Act),
    /// A name and a switch.
    Switch(String, bool, Act),
    /// A name and a value that cannot be changed here.
    Fact(String, String),
    /// A button across the row.
    Button(String, Act),
    /// A name and buttons side by side, each lit or not.
    Buttons(String, Vec<(String, bool, Act)>),
    /// A name and a value between a button that lowers it and one that raises it. Pressing
    /// the value may do something too.
    Steps(&'static str, String, Box<[Act; 2]>, Option<Act>),
    /// A name and a slider that stands at this part of its track.
    Slider(&'static str, Slider, f32),
    /// A button across the row with a lamp that is green while something is on.
    Lamp(String, bool, Act),
}

impl Row {
    /// A value chosen from a list. `options` are its names and what choosing each does.
    pub(crate) fn choice(name: &str, chosen: usize, options: Vec<(String, Act)>) -> Self {
        let value = options
            .get(chosen)
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        let choices = Choices {
            title: name.to_owned(),
            options,
            chosen: Some(chosen),
        };
        Self::Value(
            name.to_owned(),
            value,
            Act::Open(Popup::Choices(Box::new(choices))),
        )
    }

    /// A value with a button on each side that makes it less or more.
    pub(crate) fn stepped(name: &'static str, value: String, acts: [Act; 2]) -> Self {
        Self::Steps(name, value, Box::new(acts), None)
    }

    /// A value typed on a keypad.
    pub(crate) fn typed(name: &str, value: String, entry: Entry) -> Self {
        Self::Value(name.to_owned(), value, Act::Enter(entry))
    }

    /// A button that asks `question` and does `act` when the answer is yes.
    pub(crate) fn sure(name: &str, question: &str, act: Act) -> Self {
        Self::Button(name.to_owned(), Act::Instead(Popup::asking(question, act)))
    }

    /// A switch.
    pub(crate) fn switch(name: &str, on: bool, act: Act) -> Self {
        Self::Switch(name.to_owned(), on, act)
    }
}

/// A scrolling list whose place the display remembers.
pub(crate) fn list(
    ui: &mut Ui<'_, '_, Act>,
    state: &State,
    (id, window, row): (ListId, Rect, f32),
    count: usize,
    draw: impl FnMut(&mut Ui<'_, '_, Act>, usize, Rect),
) {
    let look = ListLook {
        row,
        scroll: state.scroll(id),
    };
    let limit = look.limit(count, window).ceil() as u32;
    ui.hit(window, Act::Scroll(id, limit));
    ui.list(window, look, count, draw);
}

/// Draws `rows` in a scrolling form.
pub(crate) fn form(ui: &mut Ui<'_, '_, Act>, state: &State, id: ListId, area: Rect, rows: &[Row]) {
    list(ui, state, (id, area, ROW), rows.len(), |ui, index, cell| {
        if let Some(row) = rows.get(index) {
            draw_row(ui, cell.inset(2.0), row);
        }
    });
}

fn draw_row(ui: &mut Ui<'_, '_, Act>, cell: Rect, row: &Row) {
    let y = cell.centre().y;
    let name_at = pt(cell.x + 8.0, y);
    let value = Rect::new(cell.x + cell.w * 0.52, cell.y, cell.w * 0.48, cell.h);
    let look = ButtonLook::default();
    let named = |ui: &mut Ui<'_, '_, Act>, name: &str, colour| {
        let room = cell.w * 0.5 - 8.0;
        let row = bold(PageCaps::ROW, colour).left();
        // There is room for two lines of the usual height, and for three lower ones.
        let style = if wrapped(ui, row, room, name).len() > 2 {
            row.sized(PageCaps::LABEL)
        } else {
            row
        };
        let lines = wrapped(ui, style, room, name);
        let step = style.size + LINE_GAP;
        let top = y - (lines.len() as f32 - 1.0) * step / 2.0;
        for (index, line) in lines.iter().enumerate() {
            let at = pt(name_at.x, top + index as f32 * step);
            ui.canvas.text_fitted(at, style, room + 6.0, line);
        }
    };
    match row {
        Row::Value(name, shown, act) => {
            named(ui, name, Theme::WHITE);
            let look = look.coloured(Theme::CYAN);
            valued(ui, value, shown, look, act.clone());
        }
        Row::Switch(name, on, act) => {
            named(ui, name, Theme::WHITE);
            let shown = if *on { "On" } else { "Off" };
            ui.toggle(value, shown, *on, look, act.clone());
        }
        Row::Fact(name, shown) => {
            named(ui, name, Theme::LABEL);
            let style = bold(PageCaps::ROW, Theme::WHITE);
            ui.canvas.text_fitted(value.centre(), style, value.w, shown);
        }
        Row::Button(name, act) => ui.button(cell, name, look, act.clone()),
        Row::Buttons(name, buttons) => {
            named(ui, name, Theme::WHITE);
            for (index, (name, lit, act)) in buttons.iter().enumerate() {
                let place = value.cell([buttons.len(), 1], [index, 0], 4.0);
                ui.button(place, name, look.selected(*lit), act.clone());
            }
        }
        Row::Steps(name, shown, acts, act) => {
            named(ui, name, Theme::WHITE);
            let [less, more] = &**acts;
            steps(ui, value, shown, [less, more], act.as_ref());
        }
        Row::Slider(name, slider, at) => {
            named(ui, name, Theme::WHITE);
            draw_slider(ui, value, *slider, *at);
        }
        Row::Lamp(name, on, act) => ui.toggle(cell, name, *on, look, act.clone()),
    }
}

/// A value between a button that lowers it and one that raises it.
pub(crate) fn steps(
    ui: &mut Ui<'_, '_, Act>,
    area: Rect,
    shown: &str,
    [less, more]: [&Act; 2],
    act: Option<&Act>,
) {
    let look = ButtonLook::default().sized(PageCaps::TITLE);
    let side = (area.w * 0.24).min(52.0);
    let (minus, rest) = area.split_left(side);
    let (middle, plus) = rest.split_left(rest.w - side);
    ui.button(minus, "-", look, less.clone());
    ui.button(plus, "+", look, more.clone());
    let middle = Rect::new(middle.x + 2.0, middle.y, middle.w - 4.0, middle.h);
    let value = look.sized(PageCaps::ROW).coloured(Theme::CYAN);
    if let Some(act) = act {
        valued(ui, middle, shown, value, act.clone());
    } else {
        let style = bold(PageCaps::ROW, Theme::CYAN);
        ui.canvas
            .text_fitted(middle.centre(), style, middle.w, shown);
    }
}

/// The part of a slider's place that its handle runs along.
fn track(place: Rect) -> Rect {
    Rect::new(place.x + 14.0, place.centre().y - 3.0, place.w - 84.0, 6.0)
}

pub(crate) fn draw_slider(ui: &mut Ui<'_, '_, Act>, place: Rect, slider: Slider, at: f32) {
    let track = track(place);
    let x = track.x + track.w * at.clamp(0.0, 1.0);
    ui.canvas.rounded(track, 3.0, Some(Theme::RULE), None);
    let filled = Rect::new(track.x, track.y, x - track.x, track.h);
    ui.canvas.fill(filled, Theme::CYAN);
    let handle = Rect::centred(pt(x, track.centre().y), 18.0, 30.0);
    let edge = Some((1.5, Theme::EDGE));
    ui.canvas
        .rounded(handle, 5.0, Some(Theme::BUTTON_TOP), edge);
    let shown = format!("{:.0}%", at * 100.0);
    let right = pt(place.right() - 4.0, track.centre().y);
    ui.canvas
        .text(right, bold(PageCaps::ROW, Theme::CYAN).right(), &shown);
    ui.hit(place, Act::Slide(slider));
}

/// What a finger at `x` on `slider`, which stands at `place`, sets.
pub(crate) fn slid(slider: Slider, place: Rect, x: f32, suite: &Suite) -> Command {
    let track = track(place);
    let part = ((x - track.x) / track.w).clamp(0.0, 1.0);
    let part = (part * 100.0).round() / 100.0;
    let settings = &suite.settings;
    match slider {
        Slider::Volume(level) => level.slid(place, x),
        Slider::Backlight => {
            let mut display = settings.display;
            display.backlight = part.max(DisplaySetup::DIMMEST);
            Command::Set(Setting::Display(display))
        }
        Slider::MessageVolume => {
            let mut sound = settings.sound;
            sound.messages = part;
            Command::Set(Setting::Sound(sound))
        }
    }
}

/// The line round a group.
pub(crate) const GROUP: Rgba8 = Rgba8::rgb(151, 154, 157);

/// A frame with its title set into the top edge. Returns what lies inside it.
pub(crate) fn group(ui: &mut Ui<'_, '_, Act>, area: Rect, title: &str) -> Rect {
    let r = Rect::new(area.x, area.y + 8.0, area.w, area.h - 8.0);
    framed(ui, r, title);
    r.inset(8.0)
}

/// The line `r` round a group with its title in the middle of the upper edge.
pub(crate) fn framed(ui: &mut Ui<'_, '_, Act>, r: Rect, title: &str) {
    ui.canvas.rounded(r, 5.0, None, Some((1.0, GROUP)));
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let wide = ui.canvas.width(style, title) + 14.0;
    let at = pt(r.centre().x, r.y);
    ui.canvas.fill(Rect::centred(at, wide, 14.0), Theme::WINDOW);
    ui.canvas.text(at, style, title);
}

/// A button of a grid.
#[derive(Debug, Clone)]
pub(crate) struct Tile {
    pub(crate) label: String,
    pub(crate) act: Act,
    pub(crate) look: ButtonLook,
    /// A lamp beneath the name, for a switch.
    pub(crate) lamp: Option<bool>,
    /// A value beneath the name.
    pub(crate) value: Option<String>,
    /// The arrow of the way back stands over the name.
    returns: bool,
}

impl Tile {
    pub(crate) fn new(label: &str, act: Act) -> Self {
        Self {
            label: label.to_owned(),
            act,
            look: ButtonLook::default(),
            lamp: None,
            value: None,
            returns: false,
        }
    }

    /// The button that closes the window.
    pub(crate) fn back() -> Self {
        Self {
            returns: true,
            ..Self::new("Back", Act::Close)
        }
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.look = self.look.enabled(enabled);
        self
    }

    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.look = self.look.selected(selected);
        self
    }

    pub(crate) const fn lamp(mut self, on: bool) -> Self {
        self.lamp = Some(on);
        self
    }

    pub(crate) fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub(crate) fn draw(self, ui: &mut Ui<'_, '_, Act>, cell: Rect) {
        if self.returns {
            key(ui, cell, Sign::Back, self.act);
            return;
        }
        match (self.value, self.lamp) {
            (Some(value), _) => setting(ui, cell, [&self.label, &value], self.look, self.act),
            (None, Some(on)) => ui.toggle(cell, &self.label, on, self.look, self.act),
            (None, None) => ui.button(cell, &self.label, self.look, self.act),
        }
    }
}

/// Draws `tiles` in rows of `columns`, each `tall`.
pub(crate) fn grid(
    ui: &mut Ui<'_, '_, Act>,
    area: Rect,
    columns: usize,
    tall: f32,
    tiles: Vec<Tile>,
) {
    let wide = (area.w - GAP * (columns as f32 - 1.0)) / columns as f32;
    for (index, tile) in tiles.into_iter().enumerate() {
        let (column, row) = ((index % columns) as f32, (index / columns) as f32);
        let cell = Rect::new(
            area.x + column * (wide + GAP),
            area.y + row * (tall + GAP),
            wide,
            tall,
        );
        tile.draw(ui, cell);
    }
}

/// `text` broken into lines no wider than `width`.
pub(crate) fn wrapped(
    ui: &mut Ui<'_, '_, Act>,
    style: sim_glass::Text,
    width: f32,
    text: &str,
) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            // A word that is wider than the line has one to itself.
            if line.is_empty() || ui.canvas.width(style, &longer) <= width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        lines.push(line);
    }
    lines
}

/// A line of text at the left of `cell` and one at its right.
pub(crate) fn facing(ui: &mut Ui<'_, '_, Act>, cell: Rect, left: &str, right: &str) {
    let y = cell.centre().y;
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    ui.canvas
        .text_fitted(pt(cell.x, y), style.left(), cell.w * 0.6, left);
    ui.canvas.text(pt(cell.right(), y), style.right(), right);
}

/// A button with what is chosen, and the arrow that says there is more to choose from.
pub(crate) fn drop_down(ui: &mut Ui<'_, '_, Act>, cell: Rect, chosen: &str, act: Act) {
    ui.button_body(cell, ButtonLook::default());
    let (words, arrow) = cell.split_left(cell.w - if cell.w > 200.0 { 52.0 } else { 40.0 });
    let style = bold(PageCaps::ROW, Theme::WHITE);
    if chosen.contains('\n') {
        ui.lines(words.inset(6.0), chosen, style);
    } else {
        written(ui, words.centre(), style, words.w - 12.0, chosen);
    }
    let edge = [pt(arrow.x, cell.y + 5.0), pt(arrow.x, cell.bottom() - 5.0)];
    ui.canvas.path(&edge, 1.5, Theme::EDGE);
    let at = arrow.centre();
    let down = [
        pt(at.x - 9.0, at.y - 5.0),
        pt(at.x + 9.0, at.y - 5.0),
        pt(at.x, at.y + 6.0),
    ];
    ui.canvas.polygon(&down, Theme::GREEN);
    ui.hit(cell, act);
}

/// What a page or a list says when there is nothing to show.
pub(crate) fn nothing(ui: &mut Ui<'_, '_, Act>, area: Rect, words: &str) {
    ui.lines(area, words, bold(PageCaps::ROW, Theme::LABEL));
}
