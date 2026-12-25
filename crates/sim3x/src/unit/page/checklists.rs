//! The checklists of the memory card: one of them at a time, beneath two bars that turn to the
//! others.

use sim_glass::{HitRegion, PageCaps, Rect, Rgba8, Text, Theme, Ui, pt};

use sim3x_avionics::checklists::{CheckItem, Checklist, Checklists, ListAt, Placing, Tone};
use sim3x_avionics::command::{CheckCommand, Command};
use sim3x_avionics::suite::checks::Checks;

use super::super::View;
use super::super::act::{Act, Choices, ListId, Page, Popup};
use super::super::forms::{self, Row};
use super::super::style::bold;

/// How far the bars are from the sides of the page, where the tops of the two are, how tall
/// they are and how wide their arrows, pixels.
const BESIDE: f32 = 8.0;
const TOPS: [f32; 2] = [8.0, 97.5];
const TALL: f32 = 77.5;
const ARROW_W: f32 = 80.0;
/// How far beneath the top of a bar the middles of its two lines are.
const LINES: [f32; 2] = [16.5, 48.5];
/// Where the list begins, and from one line of it to the next.
const LIST_Y: f32 = 188.0;
const PITCH: f32 = 32.0;
/// Where a box begins and how large it is, where the words beside it begin, and how far from
/// the right side of the page they end.
const BOX_X: f32 = 9.0;
const BOX: f32 = 28.0;
const WORDS_X: f32 = 45.0;
const RIGHT: f32 = 18.0;
/// The line round a box.
const ROUND_BOX: Rgba8 = Rgba8::rgb(120, 120, 120);
/// How far in a step is.
const STEP: f32 = 24.0;
/// The least room between an item and its response, and the most of a line that a response
/// takes.
const APART: f32 = 34.0;
const ANSWER: f32 = 0.6;

fn turn(at: ListAt) -> Command {
    Command::Check(CheckCommand::Turn(at))
}

/// Shows the first list of the group for emergencies, if there is one.
pub(crate) fn emergency(checks: &Checks) -> Option<Act> {
    let mut groups = checks.lists()?.groups.iter();
    let group = groups.position(|group| group.name.to_lowercase().contains("emergency"))?;
    let turn = Act::Send(turn(ListAt { group, list: 0 }));
    let show = Act::Show(Page::Checklists);
    Some(Act::All(vec![turn, show]))
}

/// The page.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    ui.canvas.fill(area, Theme::BLACK);
    let checks = &view.suite.checks;
    if let Some(fault) = checks.fault() {
        let style = bold(PageCaps::ROW, Theme::YELLOW);
        let words = fault.message();
        ui.canvas
            .text_fitted(area.centre(), style, area.w - 20.0, &words);
        return;
    }
    let at = checks.at();
    let shown = checks.lists();
    let shown = shown.and_then(|lists| Some((lists, lists.list(at)?)));
    let Some((lists, list)) = shown else {
        forms::nothing(ui, area, "No Checklists");
        return;
    };
    // The items come before the bars, so that a knob that is turned begins with them.
    let (_, below) = area.split_top(LIST_Y);
    let rows = rows(ui, list, below.w - RIGHT);
    let place = (ListId::Checklist(at), below, PITCH);
    forms::list(ui, view.state, place, rows.len(), |ui, index, cell| {
        if let Some(row) = rows.get(index) {
            let right = below.right() - RIGHT;
            let cell = Rect::new(cell.x, cell.y, right - cell.x, cell.h);
            draw_row(ui, checks, at, row, cell);
        }
    });
    bars(ui, area, lists, at);
}

/// The bars with the names of the group and of the list, which open the choice of another.
fn bars(ui: &mut Ui<'_, '_, Act>, area: Rect, lists: &Checklists, at: ListAt) {
    let groups = lists.groups.iter().map(|group| &group.name);
    let group = lists.groups.get(at.group);
    let titles = group.into_iter().flat_map(|group| &group.lists);
    let titles = titles.map(|list| &list.title);
    let of_group = |group| ListAt { group, list: 0 };
    let of_list = |list| ListAt { list, ..at };
    let bars: [(_, Vec<_>, _); 2] = [
        (
            "Group",
            groups.cloned().zip((0..).map(of_group)).collect(),
            at.group,
        ),
        (
            "Checklist",
            titles.cloned().zip((0..).map(of_list)).collect(),
            at.list,
        ),
    ];
    for ((name, all, now), top) in bars.into_iter().zip(TOPS) {
        let bar = Rect::new(area.x + BESIDE, area.y + top, area.w - 2.0 * BESIDE, TALL);
        let to = |index: Option<usize>| {
            let (_, at) = all.get(index?)?;
            Some(Act::Send(turn(*at)))
        };
        let turns = [now.checked_sub(1), now.checked_add(1)].map(to);
        let middle = forms::turning(ui, bar, ARROW_W, turns);
        let shown = all.get(now).map_or("", |(name, _)| name);
        let lettered = [(name, Theme::WHITE), (shown, Theme::CYAN)];
        for ((words, colour), down) in lettered.into_iter().zip(LINES) {
            let at = pt(middle.centre().x, bar.y + down);
            let style = bold(PageCaps::ROW, colour);
            ui.canvas.text_fitted(at, style, middle.w - 12.0, words);
        }
        let options = all.into_iter();
        let options = options.map(|(name, at)| (name, Act::SendClose(turn(at))));
        let choices = Choices {
            title: name.to_owned(),
            options: options.collect(),
            chosen: Some(now),
        };
        ui.hit(middle, Act::Open(Popup::Choices(Box::new(choices))));
    }
}

/// A row of the page. A long line takes several.
enum Drawn {
    /// Something to read, in its colour and so far in; in the middle if that is none.
    Words(String, Rgba8, Option<f32>),
    /// Something to check.
    Item(ItemRow),
}

struct ItemRow {
    /// The place of the item in its list.
    item: usize,
    /// How far in it is.
    x: f32,
    /// What of the item and of its response is in this row.
    words: [String; 2],
    /// How many rows the item takes, in the first of them.
    tall: Option<usize>,
}

/// The rows of `list`, no wider than `wide`.
fn rows(ui: &mut Ui<'_, '_, Act>, list: &Checklist, wide: f32) -> Vec<Drawn> {
    let mut rows = Vec::new();
    for (index, item) in list.items.iter().enumerate() {
        match item {
            CheckItem::Blank => rows.push(Drawn::Words(String::new(), Theme::BLACK, None)),
            CheckItem::Words {
                placing,
                tone,
                words,
            } => {
                let x = steps(*placing).map(|x| BOX_X + x);
                let colour = coloured(*tone);
                let style = bold(PageCaps::ROW, colour);
                let mut lines = forms::wrapped(ui, style, wide - x.unwrap_or(BOX_X), words);
                if lines.is_empty() {
                    lines.push(String::new());
                }
                let lines = lines.into_iter();
                rows.extend(lines.map(|line| Drawn::Words(line, colour, x)));
            }
            CheckItem::Check {
                placing,
                challenge,
                response,
            } => {
                // The box of an item is at the side, wherever its words are to be.
                let x = steps(*placing).unwrap_or_default();
                let words = [challenge, response.as_deref().unwrap_or_default()];
                let item = item_rows(ui, index, words, (x, wide));
                rows.extend(item.into_iter().map(Drawn::Item));
            }
        }
    }
    rows
}

/// How far in a line is; none if it is in the middle.
fn steps(placing: Placing) -> Option<f32> {
    match placing {
        Placing::In(steps) => Some(f32::from(steps) * STEP),
        Placing::Centred => None,
    }
}

/// The colour of what is nothing to check.
const fn coloured(tone: Tone) -> Rgba8 {
    match tone {
        Tone::Heading => Theme::WHITE,
        Tone::Warning => Theme::RED,
        Tone::Caution => Theme::YELLOW,
        Tone::Note | Tone::Plain => Theme::EDGE,
    }
}

/// The rows of an item that is `x` in: what there is to check on the left and its response on
/// the right.
fn item_rows(
    ui: &mut Ui<'_, '_, Act>,
    item: usize,
    [challenge, response]: [&str; 2],
    (x, wide): (f32, f32),
) -> Vec<ItemRow> {
    let style = bold(PageCaps::ROW, Theme::CYAN);
    let wide = wide - WORDS_X - x;
    let right = forms::wrapped(ui, style, wide * ANSWER, response);
    let widths = right.iter().map(|line| ui.canvas.width(style, line));
    let taken = widths.fold(0.0, f32::max);
    let room = if right.is_empty() {
        wide
    } else {
        wide - taken - APART
    };
    let left = forms::wrapped(ui, style, room, challenge);
    let tall = left.len().max(right.len()).max(1);
    let mut parts = [left.into_iter(), right.into_iter()];
    let rows = (0..tall).map(|row| ItemRow {
        item,
        x,
        words: parts.each_mut().map(|part| part.next().unwrap_or_default()),
        tall: (row == 0).then_some(tall),
    });
    rows.collect()
}

fn draw_row(ui: &mut Ui<'_, '_, Act>, checks: &Checks, at: ListAt, row: &Drawn, cell: Rect) {
    match row {
        Drawn::Words(words, colour, x) => {
            let style = bold(PageCaps::ROW, *colour);
            let middle = cell.centre();
            let (at, style, room) = match x {
                Some(x) => (pt(cell.x + x, middle.y), style.left(), cell.w - x),
                None => (middle, style, cell.w),
            };
            ui.canvas.text_fitted(at, style, room, words);
        }
        Drawn::Item(row) => {
            let ticked = checks.is_ticked(at, row.item);
            if let Some(tall) = row.tall {
                let x = cell.x + BOX_X + row.x;
                let whole = Rect::new(x, cell.y, cell.right() - x, cell.h * tall as f32);
                tick_box(ui, box_of(whole), ticked);
                let command = CheckCommand::Item(at, row.item, !ticked);
                ui.hit(whole, Act::Send(Command::Check(command)));
            }
            let colour = if ticked { Theme::GREEN } else { Theme::CYAN };
            letter_item(ui, row, bold(PageCaps::ROW, colour), cell);
        }
    }
}

/// Letters a row of an item, in the first with dots between the item and its response.
fn letter_item(ui: &mut Ui<'_, '_, Act>, row: &ItemRow, style: Text, cell: Rect) {
    let y = cell.centre().y;
    let left = cell.x + WORDS_X + row.x;
    let room = cell.right() - left;
    let [item, response] = &row.words;
    ui.canvas.text_fitted(pt(left, y), style.left(), room, item);
    if response.is_empty() {
        return;
    }
    let right = pt(cell.right(), y);
    ui.canvas.text_fitted(right, style.right(), room, response);
    if row.tall.is_none() {
        return;
    }
    let [ends, taken, one, two] =
        [item, response, ".", ". ."].map(|words| ui.canvas.width(style, words));
    let between = room - ends - taken - 2.0 * one;
    let more = (between / (two - one)).max(0.0) as usize;
    let dots = [".", &" .".repeat(more)].concat();
    ui.canvas.text(pt(left + ends, y), style.left(), &dots);
}

/// The box of an item, which takes the place `whole`.
fn box_of(whole: Rect) -> Rect {
    Rect::new(whole.x, whole.y + (PITCH - BOX) / 2.0, BOX, BOX)
}

/// What a knob's cursor goes round of something that can be pressed: of an item, its box.
pub(crate) fn outlined(hit: &HitRegion<Act>) -> Rect {
    match hit.action {
        Act::Send(Command::Check(CheckCommand::Item(..))) => box_of(hit.rect),
        _ => hit.rect,
    }
}

fn tick_box(ui: &mut Ui<'_, '_, Act>, square: Rect, ticked: bool) {
    ui.canvas.frame(square, 2.0, ROUND_BOX);
    if ticked {
        let tick = [(5.0, 14.5), (11.5, 21.5), (23.0, 5.5)];
        let tick = tick.map(|(x, y)| pt(square.x + x, square.y + y));
        ui.canvas.path(&tick, 4.0, Theme::GREEN);
    }
}

/// The page's menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let checks = &view.suite.checks;
    if checks.lists().is_none() {
        return Vec::new();
    }
    let clear = [
        ("Clear Current Checklist", CheckCommand::Clear(checks.at())),
        ("Clear All Checklists", CheckCommand::ClearAll),
    ];
    let clear = clear.map(|(name, command)| {
        Row::Button(name.to_owned(), Act::SendClose(Command::Check(command)))
    });
    clear.into()
}
