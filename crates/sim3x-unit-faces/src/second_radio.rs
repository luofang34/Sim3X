//! The screen of the second radio.
//!
//! The windows stand where the unit's own [`Layout`] has them, which is that of its guide. How
//! high the letters are and how a window is filled is assumed: no figure of that guide could be
//! measured.

mod bar;
mod com;
mod editor;
mod lines;
mod navigation;
mod needle;
mod page;
mod search;
mod timer;

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_second_radio::{
    Area, Ink, LABEL, Layout, Lit, Look, SCREEN as AREA, Side, SoftKey, Text, View, VolumeView,
};

use crate::faces::bold;

/// Its size, pixels.
pub const SCREEN: [u32; 2] = [480, 127];
/// What the unit lays out, in the middle of it.
pub(crate) const PLACE: Rect = Rect::new(0.0, 1.5, 480.0, 124.0);

/// Height of an active frequency.
const ACTIVE: f32 = PageCaps::KEY;
/// Height of a standby frequency.
const STANDBY: f32 = PageCaps::VALUE;
/// Between a frequency and the name of its station beneath.
const GAP: f32 = 4.0;
/// The rows of signs at the left of a window, of which the first names it.
const ROWS: f32 = 3.0;
/// The strip at the left of a window with the signs of its radio.
const SIGNS: f32 = 38.0;
/// How wide the line between two parts of the screen is, and the frame round a window.
const RULE: f32 = 1.5;
const FRAME: f32 = 2.0;
/// The window over the page while the unit powers off.
const OFF: [f32; 2] = [230.0, 44.0];

/// The pixels of `area`.
pub(crate) fn rect(area: Area) -> Rect {
    let [left, top, right, bottom] = [area.left, area.top, area.right, area.bottom].map(f32::from);
    Rect::new(left, top, right - left, bottom - top)
}

/// The middle of the `nth` row of signs at the left of `window`.
fn row(window: Rect, nth: u8) -> f32 {
    let line = ((window.h - 4.0) / ROWS).min(16.0);
    window.y + 2.0 + line * (f32::from(nth) + 0.5)
}

/// What a sign is written in on a window with `look`: on a filled one only black can be read.
fn on(look: Look, colour: Rgba8) -> Rgba8 {
    if look == Look::Filled {
        Theme::BLACK
    } else {
        colour
    }
}

/// The name of a window in its first row. Returns where it ends.
fn title(canvas: &mut Canvas<'_>, (window, look): (Rect, Look), name: &str) -> f32 {
    let style = bold(PageCaps::SMALL, on(look, Theme::LABEL)).left();
    let left = window.x + 6.0;
    canvas.text(pt(left, row(window, 0)), style, name);
    left + canvas.width(style, name)
}

/// A sign in the `nth` row at the left of a window.
fn sign(canvas: &mut Canvas<'_>, (window, look): (Rect, Look), nth: u8, sign: Lit<&str>) {
    let style = bold(PageCaps::SMALL, on(look, colour(sign.ink))).left();
    let at = pt(window.x + 8.0, row(window, nth));
    canvas.text_fitted(at, style, SIGNS - 8.0, sign.value);
}

/// A frequency as high as `size` at the right of `window`, and beneath it the name of its
/// station. The frequency stands where it does whether there is a name or not.
fn frequency(
    canvas: &mut Canvas<'_>,
    window: Rect,
    room: f32,
    size: f32,
    (channel, name): (Lit<&str>, Option<Lit<Text<LABEL>>>),
) {
    let right = window.right() - 7.0;
    let top = window.y + (window.h - size - GAP - PageCaps::LABEL) / 2.0;
    let style = bold(size, colour(channel.ink)).right();
    canvas.text_fitted(pt(right, top + size / 2.0), style, room, channel.value);
    if let Some(name) = name {
        let style = bold(PageCaps::LABEL, colour(name.ink)).right();
        let y = top + size + GAP + PageCaps::LABEL / 2.0;
        canvas.text_fitted(pt(right, y), style, room, name.value.as_str());
    }
}

/// The colour that `ink` stands for.
pub(crate) const fn colour(ink: Ink) -> Rgba8 {
    match ink {
        Ink::Red => Theme::RED,
        Ink::Green => Theme::GREEN,
        Ink::White => Theme::WHITE,
        Ink::Cyan => Theme::CYAN,
        Ink::Black => Theme::BLACK,
        Ink::Magenta => Theme::MAGENTA,
        Ink::Grey => Theme::DISABLED,
    }
}

/// Draws the screen of a unit that works.
pub(crate) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    let layout = Layout::of(matches!(view.side, Side::Page(_)));
    canvas.fill(rect(AREA), Theme::BLACK);
    soft_keys(canvas, &layout, view);
    com::draw(canvas, &layout, &view.com);
    match &view.side {
        Side::Nav(nav) => {
            let windows = layout.nav_active.zip(layout.nav_lower);
            if let Some((active, lower)) = windows {
                navigation::draw(canvas, [rect(active), rect(lower)], nav);
            }
        }
        Side::Page(open) => {
            if let Some(area) = layout.page {
                page::draw(canvas, rect(area), open);
            }
        }
    }
    bar::draw(canvas, rect(layout.bar), &view.bar);
    rules(canvas, &layout);
    if let Some(seconds) = view.off_in_s {
        powering_off(canvas, seconds);
    }
}

/// Draws the screen of a unit that starts: the name, as the display has it.
pub(crate) fn start(canvas: &mut Canvas<'_>) {
    let screen = rect(AREA);
    canvas.fill(screen, Theme::BLACK);
    canvas.text(
        screen.centre(),
        bold(PageCaps::BANNER, Theme::WHITE),
        "SIM3X",
    );
}

fn soft_keys(canvas: &mut Canvas<'_>, layout: &Layout, view: &View) {
    for (area, name) in layout.soft_keys.into_iter().zip(view.soft_keys) {
        let Some(name) = name else { continue };
        if name == SoftKey::Messages {
            if !view.is_key_dark {
                message_key(canvas, rect(area), name.as_str());
            }
            continue;
        }
        words(canvas, rect(area), PageCaps::LABEL, name.as_str());
    }
}

/// The sign that there are messages: a triangle over a white field with the name of the key.
fn message_key(canvas: &mut Canvas<'_>, place: Rect, name: &str) {
    let middle = place.centre();
    let top = middle.y - 22.0;
    let sign = [
        pt(middle.x, top),
        pt(middle.x + 10.0, top + 17.0),
        pt(middle.x - 10.0, top + 17.0),
    ];
    canvas.outline(&sign, RULE, Theme::WHITE);
    canvas.line(
        pt(middle.x, top + 6.0),
        pt(middle.x, top + 11.0),
        1.8,
        Theme::WHITE,
    );
    canvas.disc(pt(middle.x, top + 14.0), 1.1, Theme::WHITE);
    let field = Rect::new(place.x, middle.y, place.w - 6.0, 21.0);
    canvas.rounded(field, 3.0, Some(Theme::WHITE), None);
    let style = bold(PageCaps::LABEL, Theme::BLACK);
    canvas.text_fitted(field.centre(), style, field.w - 6.0, name);
}

/// Letters the words of `text` in white one below the other in the middle of `place`.
fn words(canvas: &mut Canvas<'_>, place: Rect, size: f32, text: &str) {
    let count = text.split(' ').count() as f32;
    let line = size * 1.6;
    let middle = place.centre();
    let first = middle.y - line * (count - 1.0) / 2.0;
    for (nth, word) in text.split(' ').enumerate() {
        let at = pt(middle.x, first + line * nth as f32);
        canvas.text_fitted(at, bold(size, Theme::WHITE), place.w - 6.0, word);
    }
}

/// The lines between the parts of the screen.
fn rules(canvas: &mut Canvas<'_>, layout: &Layout) {
    let bar = rect(layout.bar);
    let [upper, _] = layout.soft_keys.map(rect);
    let left = (upper.right() + bar.x) / 2.0;
    let screen = rect(AREA);
    let mut line = |from: Point, to: Point| canvas.line(from, to, RULE, Theme::RULE);
    line(pt(left, 0.0), pt(left, screen.bottom()));
    line(pt(0.0, upper.bottom()), pt(left, upper.bottom()));
    line(pt(left, bar.y), pt(bar.right(), bar.y));
    let beside = layout.nav_active.or(layout.page).map(rect);
    if let Some(beside) = beside {
        let between = (rect(layout.com_active).right() + beside.x) / 2.0;
        let foot = if layout.page.is_some() {
            screen.bottom()
        } else {
            bar.y
        };
        line(pt(between, 0.0), pt(between, foot));
    }
}

/// How the window at `place` stands out.
fn window(canvas: &mut Canvas<'_>, place: Rect, look: Look) {
    let place = Rect::new(place.x + 2.0, place.y + 2.0, place.w - 4.0, place.h - 4.0);
    match look {
        Look::Plain => {}
        Look::Framed => canvas.frame(place, FRAME, Theme::CYAN),
        Look::Filled => canvas.fill(place, Theme::CYAN),
    }
}

/// A volume: its name, a wedge that is filled so far, and the number.
fn volume(canvas: &mut Canvas<'_>, place: Rect, view: VolumeView) {
    let middle = place.centre().y;
    let label = bold(PageCaps::SMALL, Theme::WHITE);
    canvas.text_fitted(pt(place.x + 6.0, middle), label.left(), 52.0, view.name);
    let number = format!("{}%", view.percent.get());
    let right = place.right() - 6.0;
    canvas.text_fitted(pt(right, middle), label.right(), 34.0, &number);
    let (from, to) = (place.x + 64.0, right - 40.0);
    let (foot, tall) = (middle + 9.0, 18.0);
    let wedge = |share: f32| {
        let x = from + (to - from) * share;
        [pt(from, foot), pt(x, foot - tall * share), pt(x, foot)]
    };
    let share = f32::from(view.percent.get()) / 100.0;
    if share > 0.0 {
        canvas.polygon(&wedge(share), Theme::GREEN);
    }
    canvas.outline(&wedge(1.0), RULE, Theme::WHITE);
}

/// The cross over a radio that has failed.
fn cross(canvas: &mut Canvas<'_>, over: Rect, ink: Ink) {
    let inside = Rect::new(over.x + 6.0, over.y + 6.0, over.w - 12.0, over.h - 12.0);
    let [top, foot] = [inside.y, inside.bottom()];
    for [from, to] in [[top, foot], [foot, top]] {
        canvas.line(pt(inside.x, from), pt(inside.right(), to), 4.0, colour(ink));
    }
}

/// The window over the page while the unit powers off. Its words are assumed.
fn powering_off(canvas: &mut Canvas<'_>, seconds: u8) {
    let window = Rect::centred(rect(AREA).centre(), OFF[0], OFF[1]);
    canvas.rounded(window, 4.0, Some(Theme::BLACK), Some((FRAME, Theme::WHITE)));
    canvas.text(
        window.centre(),
        bold(PageCaps::ROW, Theme::WHITE),
        &format!("Powering off in {seconds} s"),
    );
}
