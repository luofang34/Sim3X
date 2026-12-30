//! The columns at both sides of the page and the bar under it (sec. 1.7).

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    AirwayTouch, Annunciations, DescentTouch, DescentView, DirectTouch, Field, FieldData,
    FieldFunction, FieldPage, Filter, Found, FuelView, GuidanceTouch, GuidanceView, HoldTouch, Ink,
    KnobWords, LeftKey, MapTouch, MessageKey, PageView, ParallelTouch, PlanPageView, PlanTouch,
    ProcedureTouch, ProceduresView, RadioWindow, RemindersView, Right, SelectionKey, Side, SubKey,
    SystemKey, SystemPage, TimeView, Touch, TripPlanView, UserTouch, UserView, UtilitiesView,
    UtilityTouch, View, Written, Zoom,
};

use super::keys::{Key, Look, Sign, Way};
use super::measured::measured;
use super::user;
use super::writing::{Writing, in_lines};
use crate::faces::bold;

/// The ground of the column at the left, and that at the right.
const LEFT: Rect = Rect::new(0.0, 0.0, 68.0, 252.0);
const RIGHT: Rect = Rect::new(480.0, 0.0, 120.0, 252.0);
const BAR: Rect = Rect::new(0.0, 252.0, 600.0, 14.0);
/// Where the state of the navigation, the source of the course indicator, what holds the plan and
/// a notice stand in the bar.
const STATE: f32 = 143.0;
const SOURCE: f32 = 273.0;
const SEQUENCE: f32 = 349.0;
const NOTICE: f32 = 290.0;
/// Where the words of the volume knob begin.
const VOLUME_WORDS: [Point; 2] = [pt(34.0, 9.0), pt(34.0, 25.0)];
/// The three keys at the left.
const PAGE_KEY: Rect = Rect::new(3.0, 42.0, 62.0, 64.0);
const MESSAGE_KEY: Rect = Rect::new(3.0, 112.0, 62.0, 66.0);
const BACK_KEY: Rect = Rect::new(3.0, 186.0, 62.0, 64.0);
/// The windows of the radio, the field and the key under them.
const ACTIVE: Rect = Rect::new(482.0, 3.0, 116.0, 57.0);
const STANDBY: Rect = Rect::new(482.0, 64.0, 116.0, 57.0);
const FIELD: Rect = Rect::new(482.0, 124.0, 116.0, 57.0);
const RIGHT_KEY: Rect = Rect::new(482.0, 187.0, 116.0, 62.0);
/// How far below the top of a window of the radio its name, its figures and its station stand.
const NAME: f32 = 9.0;
const FIGURES: f32 = 29.0;
const STATION: f32 = 49.0;
/// The edge round a window.
const EDGE: f32 = 1.5;

pub(super) fn keys(view: &View) -> Vec<Key> {
    let mut keys = Vec::new();
    if let Some((words, touch)) = of_the_page(view) {
        // A keypad that asks something wants its answer first.
        let asks = matches!(&view.page, PageView::Dial(page) if page.asks);
        let is_dead = asks || view.left.key == Some(LeftKey::RemoveDirect { works: false });
        let key = Key::words(PAGE_KEY, words, touch).sized(PageCaps::LABEL);
        keys.push(key.working(!is_dead));
    }
    if let Some(MessageKey { blinks }) = view.left.messages {
        // The picture stands still, so a message that waits lights the key.
        let look = Look::Words(MessageKey::WORD.to_owned(), blinks);
        keys.push(Key::new(MESSAGE_KEY, look, Touch::Messages));
    }
    if let Some(back) = view.left.back {
        keys.push(Key::words(BACK_KEY, back.as_str(), Touch::Back));
    }
    let works = !view.radio.is_failed;
    keys.push(Key::new(ACTIVE, Look::Bare, Touch::ActiveWindow).working(works));
    let dials = works && !is_of_a_radio(&view.page);
    keys.push(Key::new(STANDBY, Look::Bare, Touch::StandbyWindow).working(dials));
    if view.field.is_some() || chooses_the_field(view) {
        keys.push(Key::new(FIELD, Look::Bare, Touch::Field).working(field_leads_on(view)));
    }
    keys.extend(at_the_right(view));
    keys
}

/// The key at the left that belongs to the page. That of the nearest stations goes on to the next
/// kind of them: the unit has no page to choose one from (sec. 2.4).
fn of_the_page(view: &View) -> Option<(String, Touch)> {
    if let PageView::NearestFrequencies(page) = view.page {
        let all = Filter::all(page.filter.side());
        let mut following = all.iter().skip_while(|filter| **filter != page.filter);
        let next = following.nth(1).or(all.first())?;
        return Some(("Filter".to_owned(), Touch::Filter(*next)));
    }
    let key = view.left.key?;
    let touch = match key {
        LeftKey::SetCapacities => Touch::SetCapacities,
        LeftKey::Providers => Touch::Sub(SubKey::Providers),
        LeftKey::Find => Touch::Find,
        LeftKey::Delete => Touch::DeleteOwn,
        LeftKey::Menu => match view.page {
            PageView::Guidance(_) => Touch::Guidance(GuidanceTouch::Menu),
            PageView::Utilities(UtilitiesView::Checklists(_)) => Touch::Utility(
                UtilityTouch::Checklist(sim3x_navigator::ChecklistTouch::Menu),
            ),
            PageView::Utilities(_) => Touch::Utility(UtilityTouch::Descent(DescentTouch::Menu)),
            PageView::User(_) => Touch::User(UserTouch::Menu),
            PageView::Map(_) => Touch::Map(MapTouch::Menu),
            _ => Touch::Plan(PlanTouch::Menu),
        },
        LeftKey::FindWaypoint => Touch::Plan(PlanTouch::Find),
        LeftKey::Format => Touch::User(UserTouch::Format),
        LeftKey::RemoveDirect { .. } => Touch::Plan(PlanTouch::Direct(DirectTouch::Remove)),
    };
    let words = match view.page {
        PageView::User(UserView::Coordinates(_, format)) => {
            format!("{}\n{}", key.as_str(), user::format(format))
        }
        _ => in_lines(key.as_str()),
    };
    Some((words, touch))
}

/// The pages of a radio, from which the window of the standby frequency leads nowhere.
const fn is_of_a_radio(page: &PageView) -> bool {
    matches!(
        page,
        PageView::Dial(_)
            | PageView::Find(_)
            | PageView::Recent(_)
            | PageView::NearestFrequencies(_)
            | PageView::Station(_)
            | PageView::Details(_)
            | PageView::Plan(_)
            | PageView::Owns(_)
            | PageView::Own(_)
            | PageView::OwnName(_)
    )
}

/// Whether the page is the one on which the crew chooses what the field at the right shows.
fn chooses_the_field(view: &View) -> bool {
    matches!(
        &view.page,
        PageView::Settings(page) if page.page == SystemPage::Main(SystemKey::UserFields)
    )
}

/// Whether the field at the right can be touched (sec. 15.6).
fn field_leads_on(view: &View) -> bool {
    let field = view.field.map(|shown| shown.field);
    let holds_a_key = match field {
        Some(Field::Page(page)) => page != FieldPage::Off,
        Some(Field::Function(function)) => function != FieldFunction::Off,
        Some(Field::Data(_)) | None => false,
    };
    // The key 'MSG' is there once the start pages are over.
    chooses_the_field(view) || (holds_a_key && view.left.messages.is_some())
}

/// Whether there is something that 'Enter' takes.
fn can_enter(page: &PageView) -> bool {
    match page {
        PageView::Number(page) => page.entry.value().is_some(),
        PageView::Amount(page) => page.entry.value().is_some(),
        PageView::Dial(page) => page.entry.frequency().is_some() && !page.asks,
        PageView::OwnName(page) => !page.entry.text().is_empty(),
        PageView::Own(page) => page.frequency.is_some() && !page.name.is_empty(),
        PageView::Planning(PlanPageView::Ident(page)) => page.found.is_some(),
        PageView::Planning(PlanPageView::Number(_, entry)) => entry.value().is_some(),
        PageView::Guidance(GuidanceView::Course(entry)) => entry.value().is_some(),
        PageView::Procedures(ProceduresView::Channel(page)) => page.found.is_some(),
        PageView::Utilities(
            UtilitiesView::Preset(entry)
            | UtilitiesView::AirEntry(_, entry, _)
            | UtilitiesView::Descent(DescentView::Number(_, entry, _))
            | UtilitiesView::Fuel(FuelView::Number(_, entry))
            | UtilitiesView::Time(TimeView { entry, .. })
            | UtilitiesView::Reminders(RemindersView::Timer(entry))
            | UtilitiesView::TripPlan(TripPlanView::GroundSpeed(entry)),
        ) => entry.value().is_some(),
        PageView::Utilities(UtilitiesView::Reminders(RemindersView::Draft(page))) => page.is_whole,
        PageView::Utilities(UtilitiesView::Reminders(RemindersView::Words(entry, _))) => {
            !entry.text().as_str().trim().is_empty()
        }
        PageView::Utilities(UtilitiesView::Date(page)) => page.list.is_none(),
        PageView::User(UserView::Name(page)) => !page.entry.text().is_empty(),
        PageView::User(UserView::Comment(_)) => true,
        PageView::User(UserView::Number(_, entry)) => entry.value().is_some(),
        PageView::User(UserView::Coordinates(entry, _)) => entry.spot().is_some(),
        _ => false,
    }
}

fn of_a_utility(name: &str, touch: UtilityTouch) -> Vec<Key> {
    vec![Key::words(RIGHT_KEY, name, Touch::Utility(touch))]
}

/// 'In' and 'Out' of the map on the `page` (fig. 4-70 and 8-1).
fn zoom(page: &PageView, closer: bool, farther: bool) -> Vec<Key> {
    let key = |column, words, zoom| {
        let place = RIGHT_KEY.cell([2, 1], [column, 0], 2.0);
        let touch = match page {
            PageView::Map(_) => Touch::Map(MapTouch::Zoom(zoom)),
            _ => Touch::Plan(PlanTouch::Preview(zoom)),
        };
        Key::words(place, words, touch)
    };
    vec![
        key(0, "In", Zoom::In).working(closer),
        key(1, "Out", Zoom::Out).working(farther),
    ]
}

fn at_the_right(view: &View) -> Vec<Key> {
    match view.right {
        Right::Empty => Vec::new(),
        Right::Continue => vec![Key::words(RIGHT_KEY, "Continue", Touch::Continue)],
        Right::Enter => {
            let enter = Key::words(RIGHT_KEY, "Enter", Touch::Enter);
            // Fig. 14-50: it is lit while there is nothing yet that it would take.
            let is_lit = matches!(
                &view.page,
                PageView::Utilities(UtilitiesView::Reminders(RemindersView::Draft(_)))
            );
            vec![enter.working(can_enter(&view.page)).lit(is_lit)]
        }
        Right::Update(is_chosen) => {
            vec![Key::words(RIGHT_KEY, "Update", Touch::Update).working(is_chosen)]
        }
        Right::ActivateDirect { works, holds } => {
            let touch = Touch::Plan(PlanTouch::Direct(DirectTouch::Activate));
            let sign = if holds {
                Sign::DirectHold
            } else {
                Sign::Direct
            };
            vec![Key::new(RIGHT_KEY, Look::Signed(sign, "Activate"), touch).working(works)]
        }
        Right::ActivateParallel(is_possible) => {
            let touch = Touch::Plan(PlanTouch::Parallel(ParallelTouch::Activate));
            let look = Look::Signed(Sign::Parallel, "Activate");
            vec![Key::new(RIGHT_KEY, look, touch).working(is_possible)]
        }
        Right::LoadHold(is_whole) => {
            let touch = Touch::Plan(PlanTouch::Hold(HoldTouch::Load));
            vec![Key::words(RIGHT_KEY, "Load Hold", touch).working(is_whole)]
        }
        Right::LoadAirway => {
            let touch = Touch::Plan(PlanTouch::Airway(AirwayTouch::Load));
            vec![Key::words(RIGHT_KEY, "Load", touch)]
        }
        Right::LoadProcedure(kind, key) => {
            // Fig. 6-20 has the word that fig. 6-2 has for an approach in the plan.
            let does = match key {
                SelectionKey::LoadAndActivate => "Activate",
                _ => "Load",
            };
            let touch = Touch::Procedures(ProcedureTouch::Selection(key));
            let words = format!("{does}\n{}", kind.as_str());
            vec![Key::words(RIGHT_KEY, words, touch)]
        }
        Right::StoreUser { is_new, works } => {
            let words = if is_new { "Create" } else { "Save" };
            vec![Key::words(RIGHT_KEY, words, Touch::User(UserTouch::Store)).working(works)]
        }
        Right::TripTimers => of_a_utility("Trip / DEP\nTimers", UtilityTouch::OtherTimers),
        Right::GenericTimer => of_a_utility("Generic\nTimer", UtilityTouch::OtherTimers),
        Right::ComputeData => of_a_utility("Compute\nData", UtilityTouch::Compute),
        Right::EditData => of_a_utility("Edit Input\nData", UtilityTouch::Compute),
        Right::Zoom { closer, farther } => zoom(&view.page, closer, farther),
        Right::Map => {
            vec![Key::words(
                RIGHT_KEY,
                "Map",
                Touch::Guidance(GuidanceTouch::Map),
            )]
        }
        Right::Scroll(ways) => {
            let half = |column| RIGHT_KEY.cell([2, 1], [column, 0], 2.0);
            let up = Key::new(half(0), Look::Arrow(Way::Up, "Up"), Touch::Up);
            let down = Key::new(half(1), Look::Arrow(Way::Down, "Down"), Touch::Down);
            vec![up.working(ways.up()), down.working(ways.down())]
        }
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    for column in [LEFT, RIGHT] {
        canvas.shade(column, Theme::BENEATH, Theme::BLACK);
    }
    knob(canvas, &view.knobs);
    radio(canvas, &view.radio);
    if let Some(field) = view.field {
        let label = bold(PageCaps::LABEL, Theme::LABEL);
        let value = bold(PageCaps::VALUE, Theme::WHITE);
        let (at, room) = (FIELD.centre(), FIELD.w - 8.0);
        canvas.text_fitted(pt(at.x, FIELD.y + 14.0), label, room, field.field.as_str());
        if !matches!(field.field, Field::Page(_) | Field::Function(_)) {
            let written = Writing::of(view).field(&field);
            measured(canvas, pt(at.x, FIELD.y + 38.0), value, room, &written);
        }
    } else if chooses_the_field(view) {
        // Else nothing would tell where to touch. No figure shows it.
        let style = bold(PageCaps::VALUE, Theme::WHITE);
        canvas.text(FIELD.centre(), style, FieldData::Off.as_str());
    }
    bar(canvas, view);
}

/// The words of the volume knob, at the top of the column beside it.
fn knob(canvas: &mut Canvas<'_>, words: &KnobWords) {
    let style = bold(PageCaps::SMALL, Theme::LABEL);
    let [turning, pressing] = words.volume;
    let in_lines = in_lines(turning);
    let lines: Vec<&str> = if pressing.is_empty() {
        in_lines.lines().collect()
    } else {
        vec![turning, pressing]
    };
    for (at, line) in VOLUME_WORDS.into_iter().zip(lines) {
        canvas.text_fitted(at, style, LEFT.w - 4.0, line);
    }
}

/// The bar, with the state of the navigation and the words of the double knob.
fn bar(canvas: &mut Canvas<'_>, view: &View) {
    canvas.shade(BAR, Theme::BUTTON_TOP, Theme::BLACK);
    let middle = BAR.centre().y;
    let style = bold(PageCaps::SMALL, Theme::LABEL);
    if view.bar.is_testing {
        canvas.text(pt(STATE, middle), style.coloured(Theme::YELLOW), "TEST");
    } else if let Some(state) = view.bar.state {
        let style = style.coloured(colour(state.ink()));
        canvas.text(pt(STATE, middle), style, state.as_str());
    }
    let Annunciations { source, sequence } = view.bar.navigation;
    if let Some(notice) = view.notice {
        // That a notice takes the place of the source for so long is assumed.
        let style = style.coloured(Theme::WHITE);
        canvas.text(pt(NOTICE, middle), style, notice.as_str());
    } else {
        if let Some(source) = source {
            let style = style.coloured(colour(source.ink()));
            canvas.text(pt(SOURCE, middle), style, source.as_str());
        }
        let style = style.coloured(Theme::GREEN);
        canvas.text(pt(SEQUENCE, middle), style, sequence);
    }
    let [turning, pressing] = view.knobs.double;
    let words = if pressing.is_empty() {
        turning.to_owned()
    } else {
        format!("{turning} / {pressing}")
    };
    canvas.text_fitted(pt(584.0, middle), style.right(), 220.0, &words);
    let tip = [
        pt(588.0, middle - 4.5),
        pt(597.0, middle),
        pt(588.0, middle + 4.5),
    ];
    canvas.polygon(&tip, Theme::LABEL);
}

pub(super) const fn colour(ink: Ink) -> Rgba8 {
    match ink {
        Ink::White => Theme::WHITE,
        Ink::Cyan => Theme::CYAN,
        Ink::Green => Theme::GREEN,
        Ink::Magenta => Theme::MAGENTA,
        Ink::Amber => Theme::YELLOW,
        Ink::Grey => Theme::DISABLED,
    }
}

fn radio(canvas: &mut Canvas<'_>, radio: &RadioWindow) {
    for window in [ACTIVE, STANDBY] {
        canvas.rounded(window, 5.0, Some(Theme::BLACK), Some((EDGE, Theme::EDGE)));
    }
    active(canvas, radio);
    let standby = if radio.is_highlighted {
        Theme::WHITE
    } else {
        Theme::CYAN
    };
    let small = bold(PageCaps::SMALL, Theme::WHITE);
    let left = pt(STANDBY.x + 6.0, STANDBY.y + NAME);
    canvas.text(left, small.left(), "STBY");
    if radio.is_monitoring {
        let at = pt(STANDBY.right() - 6.0, STANDBY.y + NAME);
        canvas.text(at, small.right().coloured(Theme::GREEN), "MON");
    }
    figures(canvas, STANDBY, standby, radio.frequencies.standby);
    if let Some(found) = radio.stations.standby {
        station(canvas, STANDBY, &found);
    }
    if radio.is_failed {
        let both = Rect::new(ACTIVE.x, ACTIVE.y, ACTIVE.w, STANDBY.bottom() - ACTIVE.y);
        let inside = both.inset(6.0);
        for (from, to) in [(inside.y, inside.bottom()), (inside.bottom(), inside.y)] {
            let ends = [pt(inside.x, from), pt(inside.right(), to)];
            canvas.path(&ends, 4.0, Theme::RED);
        }
    } else {
        exchange(
            canvas,
            pt(ACTIVE.centre().x, (ACTIVE.bottom() + STANDBY.y) / 2.0),
        );
    }
}

/// The window of the frequency in use. The places of its signs beside the name are assumed; the
/// volume is shown there and under the figures just after it was changed.
fn active(canvas: &mut Canvas<'_>, radio: &RadioWindow) {
    let small = bold(PageCaps::SMALL, Theme::WHITE);
    let line = ACTIVE.y + NAME;
    let name = match radio.side {
        Side::Com => "COM",
        Side::Nav => "NAV",
    };
    canvas.text(pt(ACTIVE.x + 6.0, line), small.left(), name);
    if let Some(sign) = radio.sign {
        canvas.text(pt(ACTIVE.x + 48.0, line), small, sign.as_str());
    }
    let second = if radio.has_open_squelch {
        "SQ"
    } else if radio.has_ident {
        "ID"
    } else {
        ""
    };
    canvas.text(pt(ACTIVE.x + 69.0, line), small, second);
    figures(canvas, ACTIVE, Theme::GREEN, radio.frequencies.active);
    let corner = pt(ACTIVE.right() - 5.0, line);
    if let Some(percent) = radio.volume {
        let words = format!("{percent}%");
        canvas.text_fitted(corner, small.right(), 32.0, &words);
        wedge(canvas, f32::from(percent) / 100.0);
        return;
    }
    if let Some(decoded) = radio.decoded {
        canvas.text_fitted(corner, small.right(), 34.0, decoded.as_str());
    }
    if let Some(found) = radio.stations.active {
        station(canvas, ACTIVE, &found);
    }
}

/// How loud the radio is, as a wedge.
fn wedge(canvas: &mut Canvas<'_>, share: f32) {
    let (left, foot) = (ACTIVE.x + 18.0, ACTIVE.y + STATION + 4.0);
    let wedge = |share: f32| {
        let right = left + 80.0 * share;
        [
            pt(left, foot),
            pt(right, foot - 9.0 * share),
            pt(right, foot),
        ]
    };
    canvas.polygon(&wedge(1.0), Theme::RULE);
    if share > 0.0 {
        canvas.polygon(&wedge(share), Theme::CYAN);
    }
}

fn figures(canvas: &mut Canvas<'_>, window: Rect, colour: Rgba8, frequency: Written) {
    let at = pt(window.centre().x, window.y + FIGURES);
    let style = bold(PageCaps::DIALLED, colour);
    canvas.text_fitted(at, style, window.w - 10.0, &frequency.to_string());
}

/// The station with a frequency, and a plus if there are others that have it (sec. 2.6).
fn station(canvas: &mut Canvas<'_>, window: Rect, found: &Found) {
    let more = if found.has_others { "+" } else { "" };
    let words = format!("{} {}{more}", found.station.as_str(), found.kind.as_str());
    let at = pt(window.centre().x, window.y + STATION);
    let style = bold(PageCaps::UNIT, Theme::WHITE);
    canvas.text_fitted(at, style, window.w - 10.0, &words);
}

/// The two arrows between the windows, whose frequencies a touch exchanges.
fn exchange(canvas: &mut Canvas<'_>, at: Point) {
    const HALF: [f32; 2] = [4.0, 5.0];
    let [wide, long] = HALF;
    for way in [-1.0, 1.0] {
        let tip = pt(at.x, at.y + way * long);
        let foot = at.y + way * 1.0;
        let arrow = [tip, pt(at.x - wide, foot), pt(at.x + wide, foot)];
        canvas.polygon(&arrow, Theme::WHITE);
    }
}
