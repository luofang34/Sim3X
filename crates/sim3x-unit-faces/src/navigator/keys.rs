//! What can be touched: where it lies, what it looks like and what it does.

use sim_glass::{ButtonLook, Canvas, PageCaps, Point, Rect, Text, Theme, Ui, pt};
use sim3x_navigator::{PointName, StretchView, Touch, Waypoint};

use super::measured::measured;
use super::parallel;
use super::signs::{direct, from_to, symbol};
use crate::faces::bold;

/// How much room the symbol of a waypoint has at the right of its key.
const MARK: f32 = 36.0;

/// The look of a key.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Look {
    /// It is drawn with what it stands in.
    Bare,
    /// Words, in lines, and whether the key is the chosen one of its list.
    Words(String, bool),
    /// A value that a touch changes, in cyan and without a name.
    Choice(&'static str),
    /// A figure or a word on a round key.
    Round(String),
    /// A name, and under it the value in cyan.
    Value(String, String),
    /// The same with a waypoint, and the symbol of what it is.
    Waypoint(String, Waypoint),
    /// The name of a waypoint, and beside it the symbol of what it is.
    Ident(Waypoint),
    /// A name, and under it the points at which something begins and ends, and whether that is all
    /// of the plan.
    FromTo(&'static str, [PointName; 2], bool),
    /// The same without a name in a list, and whether it is the chosen one.
    FromToRow([PointName; 2], bool, bool),
    /// A name over a bar that is green while it is on.
    Switch(String, bool),
    /// An arrow over a word.
    Arrow(Way, &'static str),
    /// A sign over a word.
    Signed(Sign, &'static str),
    /// A name at the left with more words under it.
    Titled(String, &'static str),
}

/// How far apart the two lines of a long value stand.
const VALUE_LINE: f32 = 20.0;

/// What stands on a key for a way to fly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sign {
    /// A direct course.
    Direct,
    /// One that ends in a hold.
    DirectHold,
    /// A course beside the plan.
    Parallel,
    /// The way back.
    Undo,
}

/// The way an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// A key. One that does nothing now is grey (sec. 1.7).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Key {
    /// Where it lies.
    pub(super) rect: Rect,
    look: Look,
    /// The height of its letters.
    size: f32,
    /// What it does, if it does anything now.
    pub(super) touch: Option<Touch>,
    /// It is drawn as if it did something, whether it does or not.
    is_lit: bool,
}

impl Key {
    pub(super) const fn new(rect: Rect, look: Look, touch: Touch) -> Self {
        Self {
            rect,
            look,
            size: PageCaps::ROW,
            touch: Some(touch),
            is_lit: false,
        }
    }

    pub(super) fn words(rect: Rect, words: impl Into<String>, touch: Touch) -> Self {
        Self::new(rect, Look::Words(words.into(), false), touch)
    }

    pub(super) fn sized(self, size: f32) -> Self {
        Self { size, ..self }
    }

    /// It, dead unless it `works`.
    pub(super) fn working(self, works: bool) -> Self {
        let touch = self.touch.filter(|_| works);
        Self { touch, ..self }
    }

    /// It, never grey while it `is_lit`.
    pub(super) fn lit(self, is_lit: bool) -> Self {
        Self { is_lit, ..self }
    }

    pub(super) fn draw(&self, canvas: &mut Canvas<'_>) {
        let (rect, works) = (self.rect, self.touch.is_some() || self.is_lit);
        let text = bold(self.size, Theme::WHITE);
        let look = ButtonLook {
            text,
            ..ButtonLook::default()
        }
        .enabled(works);
        let ink = if works { Theme::WHITE } else { Theme::DISABLED };
        // The keys of the table are what a finger goes by, not those that are collected here.
        let mut hits = Vec::new();
        let ui = &mut Ui::new(canvas, &mut hits, None);
        match &self.look {
            Look::Bare => {}
            Look::Words(words, is_chosen) => {
                ui.button(rect, words, look.selected(*is_chosen), ());
            }
            Look::Choice(value) => {
                let text = text.coloured(Theme::CYAN);
                ui.button(rect, value, ButtonLook { text, ..look }, ());
            }
            Look::Value(name, value) => {
                ui.button_body(rect, look);
                setting(ui.canvas, rect, text, [name, value], works);
            }
            Look::Waypoint(name, waypoint) => {
                ui.setting(rect, name, waypoint.ident.as_str(), look, ());
                let at = pt(rect.right() - 15.0, rect.y + rect.h * 0.68);
                symbol(ui.canvas, at, waypoint.kind);
            }
            Look::Ident(waypoint) => {
                ui.button_body(rect, look);
                ident(ui.canvas, rect, text.coloured(ink), waypoint);
            }
            Look::FromTo(name, names, is_whole) => {
                ui.setting(rect, name, "", look, ());
                let [_, lower] = Ui::<()>::name_and_value(rect);
                let ink = if works { Theme::CYAN } else { Theme::DISABLED };
                ends(ui.canvas, lower, text.coloured(ink), names, *is_whole);
            }
            Look::FromToRow(names, is_whole, is_chosen) => {
                ui.button_body(rect, look.selected(*is_chosen));
                let place = rect.inset(10.0);
                ends(ui.canvas, place, text.coloured(ink), names, *is_whole);
            }
            Look::Switch(name, is_on) => ui.toggle(rect, name, *is_on, look, ()),
            Look::Round(word) => {
                let radius = rect.w.min(rect.h) / 2.0;
                ui.canvas.disc(rect.centre(), radius, Theme::BUTTON_BOTTOM);
                ui.canvas
                    .ring(rect.centre(), radius - 1.0, 2.0, Theme::EDGE);
                let room = rect.w - 14.0;
                ui.canvas
                    .text_fitted(rect.centre(), text.coloured(ink), room, word);
            }
            Look::Arrow(way, word) => {
                ui.button_body(rect, look);
                let (above, below) = rect.split_bottom(if word.is_empty() { 0.0 } else { 20.0 });
                let colour = if works { Theme::FOCUS } else { Theme::DISABLED };
                arrow(ui.canvas, above.centre(), *way, colour);
                let small = bold(PageCaps::SMALL, ink);
                ui.canvas
                    .text_fitted(below.centre(), small, rect.w - 8.0, word);
            }
            Look::Signed(sign, word) => {
                ui.button_body(rect, look);
                signed(ui.canvas, rect, *sign, word, works);
            }
            Look::Titled(title, below) => {
                ui.button_body(rect, look);
                titled(ui.canvas, rect, text.coloured(ink), [title, below]);
            }
        }
    }
}

/// The name of a waypoint on the key at `rect`, and its symbol at the right of that.
fn ident(canvas: &mut Canvas<'_>, rect: Rect, style: Text, waypoint: &Waypoint) {
    let (words, mark) = rect.split_left(rect.w - MARK);
    let at = pt(words.right(), rect.centre().y);
    canvas.text_fitted(at, style.right(), words.w - 8.0, waypoint.ident.as_str());
    symbol(canvas, mark.centre(), waypoint.kind);
}

/// A name at the left of the key at `rect`, and more words under it.
fn titled(canvas: &mut Canvas<'_>, rect: Rect, style: Text, [title, below]: [&str; 2]) {
    let (left, room) = (rect.x + 10.0, rect.w - 20.0);
    let title_at = pt(left, rect.y + rect.h * 0.34);
    canvas.text_fitted(title_at, style.left(), room, title);
    let below_at = pt(left, rect.y + rect.h * 0.74);
    let small = bold(PageCaps::SMALL, Theme::LABEL).left();
    canvas.text_fitted(below_at, small, room, below);
}

/// A value under its name on the key at `rect`, which `works` or is dead. A long one can have two
/// lines (fig. 8-41).
fn setting(canvas: &mut Canvas<'_>, rect: Rect, text: Text, words: [&str; 2], works: bool) {
    let [above, below] = Ui::<()>::name_and_value(rect);
    let inks = if works {
        [Theme::WHITE, Theme::CYAN]
    } else {
        [Theme::DISABLED; 2]
    };
    let [name, value] = words;
    let [of_name, of_value] = inks.map(|ink| text.coloured(ink));
    canvas.text_fitted(above.centre(), of_name, above.w, name);
    let at = below.centre();
    let Some((first, second)) = value.split_once('\n') else {
        return measured(canvas, at, of_value, below.w, value);
    };
    for (line, down) in [(first, -VALUE_LINE / 2.0), (second, VALUE_LINE / 2.0)] {
        measured(canvas, pt(at.x, at.y + down), of_value, below.w, line);
    }
}

/// The points at which a part of the plan begins and ends, and what stands behind those of the
/// `whole` plan.
fn ends(canvas: &mut Canvas<'_>, place: Rect, style: Text, names: &[PointName; 2], whole: bool) {
    let names = names.each_ref().map(|name| name.as_str());
    let behind = if whole { StretchView::WHOLE } else { "" };
    from_to(canvas, place, style, names, behind);
}

/// `sign` over `word` on the key at `rect`, which `works` or is dead.
fn signed(canvas: &mut Canvas<'_>, rect: Rect, sign: Sign, word: &str, works: bool) {
    let [ink, colour] = if works {
        [Theme::WHITE, Theme::FOCUS]
    } else {
        [Theme::DISABLED; 2]
    };
    let style = bold(PageCaps::ROW, ink);
    let (above, below) = rect.split_bottom(24.0);
    match sign {
        Sign::Direct => direct(canvas, above.centre(), colour),
        Sign::DirectHold => {
            let Point { x, y } = above.centre();
            direct(canvas, pt(x - 34.0, y), colour);
            canvas.text_fitted(pt(x - 10.0, y), style.left(), 60.0, "Hold");
        }
        Sign::Parallel => parallel::sign(canvas, above.centre()),
        Sign::Undo => way_back(canvas, above.centre(), colour),
    }
    canvas.text_fitted(below.centre(), style, rect.w - 8.0, word);
}

/// An arrow that goes round `centre`, back to where it began.
fn way_back(canvas: &mut Canvas<'_>, centre: Point, colour: sim_glass::Rgba8) {
    const REACH: [f32; 2] = [18.0, 12.5];
    const STEPS: u8 = 24;
    let [wide, high] = REACH;
    // From the right over the top to the foot, where its head is.
    let ends = (0..=STEPS).map(|step| {
        let angle = (110.0 - 290.0 * f32::from(step) / f32::from(STEPS)).to_radians();
        pt(centre.x + wide * angle.sin(), centre.y - high * angle.cos())
    });
    canvas.path(&ends.collect::<Vec<Point>>(), 4.0, colour);
    let foot = pt(centre.x, centre.y + high);
    let head = [
        pt(foot.x, foot.y - 7.5),
        pt(foot.x + 14.0, foot.y),
        pt(foot.x, foot.y + 7.5),
    ];
    canvas.polygon(&head, colour);
}

/// An arrow head round `centre`.
fn arrow(canvas: &mut Canvas<'_>, centre: Point, way: Way, colour: sim_glass::Rgba8) {
    const HALF: [f32; 2] = [13.0, 10.0];
    let [wide, long] = HALF;
    let corners = [[0.0, -long], [wide, long], [-wide, long]];
    let points = corners.map(|[x, y]| {
        let [x, y] = match way {
            Way::Up => [x, y],
            Way::Down => [x, -y],
            Way::Left => [y, x],
            Way::Right => [-y, x],
        };
        pt(centre.x + x, centre.y + y)
    });
    canvas.polygon(&points, colour);
}
