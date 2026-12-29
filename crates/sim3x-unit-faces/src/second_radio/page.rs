//! The open page, at the right of the radio for speech.

use sim_glass::{Canvas, FaceId, PageCaps, Rect, Text, Theme, pt};
use sim3x_second_radio::{
    ComItem, ComSettings, ComSettingsView, MESSAGES, MenuItem, MenuView, Message, PageView, Tab,
};

use super::{FRAME, RULE};
use crate::faces::bold;

/// The strip of the menu's tabs.
const TABS: f32 = 70.0;
/// The height of a line of a page, and how many there are room for.
const LINE: f32 = 20.0;
const LINES: usize = 6;
/// From the edge of the page to what stands on it.
const EDGE: f32 = 6.0;
/// The mark of a choice that holds.
const HOLDS: f32 = 3.5;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: Rect, open: &PageView) {
    match open {
        PageView::Menu(menu) => self::menu(canvas, page, menu),
        PageView::ComSettings(settings) => com_settings(canvas, page, settings),
        PageView::Messages(messages) => self::messages(canvas, page, *messages),
        PageView::Search(search) => super::search::draw(canvas, page, search),
        PageView::Sheet(sheet) => super::lines::draw(canvas, page, sheet),
        PageView::Editor(editor) => super::editor::draw(canvas, page, editor),
    }
}

/// The tabs one below the other, and beside them what stands on the open one.
fn menu(canvas: &mut Canvas<'_>, page: Rect, view: &MenuView) {
    let tall = page.h / 3.0;
    let high = page.h / view.items.len().clamp(3, 5) as f32;
    for (nth, tab) in [Tab::Display, Tab::Setup, Tab::System]
        .into_iter()
        .enumerate()
    {
        let place = Rect::new(page.x, page.y + tall * nth as f32, TABS, tall);
        let is_open = tab == view.tab;
        let ink = if is_open {
            canvas.frame(inside(place), FRAME, Theme::CYAN);
            Theme::CYAN
        } else {
            Theme::WHITE
        };
        canvas.text_fitted(
            place.centre(),
            bold(PageCaps::LABEL, ink),
            TABS - 12.0,
            tab.as_str(),
        );
    }
    let left = page.x + TABS;
    canvas.line(pt(left, page.y), pt(left, page.bottom()), RULE, Theme::RULE);
    let room = Rect::new(left, page.y, page.w - TABS, page.h);
    let mut rows = [0_u8; 2];
    for item in view.items {
        // The two choices of the first tab have a column each.
        let (column, holds) = match item {
            MenuItem::VorInfo(info) => (0, *info == view.vor_info),
            MenuItem::Function(function) => (1, *function == view.function),
            MenuItem::ComSettings | MenuItem::Messages | MenuItem::Sheet(_) => (0, false),
        };
        let is_choice = matches!(item, MenuItem::VorInfo(_) | MenuItem::Function(_));
        let wide = if is_choice { room.w / 2.0 } else { room.w };
        let Some(row) = rows.get_mut(column) else {
            continue;
        };
        let high = if is_choice { tall } else { high };
        let place = Rect::new(
            room.x + wide * column as f32,
            room.y + high * f32::from(*row),
            wide,
            high,
        );
        *row = row.wrapping_add(1);
        self::item(
            canvas,
            place,
            item.as_str(),
            (view.marked == Some(*item), holds),
        );
    }
}

/// One thing to select: filled where the knob stands, with a mark where it is what holds.
fn item(canvas: &mut Canvas<'_>, place: Rect, name: &str, (is_marked, holds): (bool, bool)) {
    let ink = if is_marked {
        canvas.fill(inside(place), Theme::CYAN);
        Theme::BLACK
    } else {
        Theme::WHITE
    };
    let middle = place.centre();
    if holds {
        let mark = if is_marked { ink } else { Theme::GREEN };
        canvas.disc(pt(place.x + 12.0, middle.y), HOLDS, mark);
    }
    let at = pt(middle.x + HOLDS, middle.y);
    canvas.text_fitted(at, bold(PageCaps::LABEL, ink), place.w - 34.0, name);
}

/// The lines, as many as there is room for, with the marked one among them.
fn com_settings(canvas: &mut Canvas<'_>, page: Rect, view: &ComSettingsView) {
    let marked = view
        .items
        .iter()
        .position(|item| Some(*item) == view.marked);
    let above = marked.unwrap_or(0).saturating_sub(LINES - 1);
    for (nth, item) in view.items.iter().skip(above).take(LINES).enumerate() {
        let place = Rect::new(page.x, page.y + 2.0 + LINE * nth as f32, page.w, LINE);
        let is_marked = view.marked == Some(*item);
        let ink = if is_marked {
            canvas.fill(place, Theme::CYAN);
            Theme::BLACK
        } else {
            Theme::WHITE
        };
        let y = place.centre().y;
        let name = bold(PageCaps::SMALL, ink);
        canvas.text_fitted(pt(place.x + EDGE, y), name.left(), 130.0, item.as_str());
        let right = place.right() - EDGE;
        let value = value(*item, &view.settings);
        canvas.text_fitted(pt(right, y), name.right(), 104.0, &value);
        if *item == ComItem::Squelch && view.settings.is_squelch_by_hand {
            let scale = Rect::new(right - 98.0, y - 3.0, 62.0, 6.0);
            threshold(canvas, scale, &view.settings, ink);
        }
    }
}

/// What the line of `item` says. The word for a threshold that the radio sets is assumed.
fn value(item: ComItem, settings: &ComSettings) -> String {
    let is_on = |is_on| if is_on { "On" } else { "Off" }.to_owned();
    match item {
        ComItem::Squelch if settings.is_squelch_by_hand => {
            format!("{}%", settings.threshold.get())
        }
        ComItem::Squelch => "Auto".to_owned(),
        ComItem::Spacing => settings.spacing.as_str().to_owned(),
        ComItem::Sidetone => settings.sidetone.as_str().to_owned(),
        ComItem::SidetoneOffset => match settings.sidetone_offset.get() {
            0 => "0%".to_owned(),
            offset => format!("{offset:+}%"),
        },
        ComItem::ThreeD => is_on(settings.has_3d),
        ComItem::MutesIntercom => is_on(settings.mutes_intercom),
        ComItem::MutesMusic => is_on(settings.mutes_music),
    }
}

/// The threshold on its scale, with the second mark at the one it has at first (RCM-020).
fn threshold(canvas: &mut Canvas<'_>, scale: Rect, settings: &ComSettings, ink: sim_glass::Rgba8) {
    let along = |percent: u8| scale.x + scale.w * f32::from(percent) / 100.0;
    canvas.frame(scale, 1.0, ink);
    let set = along(settings.threshold.get());
    canvas.fill(Rect::new(scale.x, scale.y, set - scale.x, scale.h), ink);
    let first = along(ComSettings::DEFAULT_THRESHOLD.get());
    let [top, foot] = [scale.y - 4.0, scale.bottom() + 4.0];
    canvas.line(pt(first, top), pt(first, foot), 1.5, ink);
}

/// As many of the messages as there is room for. The knob brings the others.
fn messages(canvas: &mut Canvas<'_>, page: Rect, messages: [Option<Message>; MESSAGES]) {
    let style = Text::new(FaceId::Regular, PageCaps::SMALL, Theme::WHITE).left();
    let mut y = page.y + LINE / 2.0 + 2.0;
    for message in messages.into_iter().flatten() {
        let lines = lines(canvas, style, page.w - 2.0 * EDGE, message.as_str());
        if y + LINE * (lines.len() as f32 - 0.5) > page.bottom() {
            break;
        }
        for line in lines {
            canvas.text(pt(page.x + EDGE, y), style, &line);
            y += LINE;
        }
        y += LINE / 2.0;
    }
}

/// The lines that `text` takes in no more than `width`.
pub(super) fn lines(canvas: &mut Canvas<'_>, style: Text, width: f32, text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let Some(line) = lines.last_mut() else { break };
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || canvas.width(style, &longer) <= width {
            *line = longer;
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

/// `place` without its edge.
fn inside(place: Rect) -> Rect {
    Rect::new(place.x + 3.0, place.y + 3.0, place.w - 6.0, place.h - 6.0)
}
