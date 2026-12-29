//! The pages with the flight plan.

mod airway;
mod along;
mod banner;
mod direct;
mod fields;
mod guidance;
mod hold;
mod info;
mod nearest;
mod parallel;
mod preview;

use sim3x_lines::{GroundSpeed, Miles};

use super::*;

pub(super) const REFUSED: Result<(), Refused> = Err(Refused::KeyInhibited);

pub(super) fn text<const N: usize>(words: &str) -> Text<N> {
    Text::new(words).unwrap()
}

fn miles(nm: f64) -> Option<Miles> {
    Miles::new(nm).ok()
}

/// Airports so called, with legs of ten miles to the east.
pub(super) fn plan(idents: &[&str], active: Option<usize>) -> Plan {
    let mut rows = [None; PLAN_ROWS];
    for (nth, (row, ident)) in rows.iter_mut().zip(idents).enumerate() {
        let ahead = nth > 0 && active.is_none_or(|active| nth >= active);
        *row = Some(PlanRow {
            place: nth,
            ident: text(ident),
            name: text("Somewhere"),
            kind: RowKind::Waypoint(WaypointKind::Airport),
            fix: None,
            course: None,
            waypoint: Some(place(ident, "").waypoint),
            is_under_head: false,
            track: Direction::new(90.0).ok().filter(|_| ahead),
            distance: miles(10.0).filter(|_| ahead),
            total: miles(10.0 * nth as f64).filter(|_| ahead),
            is_beside: false,
        });
    }
    let end = |ident: Option<&&str>| ident.map_or(Text::EMPTY, |ident| text(ident));
    Plan {
        ends: [end(idents.first()), end(idents.last())],
        count: idents.len(),
        lines: idents.len(),
        from: 0,
        rows,
        active: active.map(|place| ActiveRow {
            place,
            line: place,
            waypoint: rows[place].and_then(|row| row.waypoint),
            is_direct: false,
        }),
        direct: None,
        airport: None,
        beside: Beside::Impossible,
        is_hold_expired: false,
    }
}

pub(super) fn place(ident: &str, name: &str) -> Place {
    Place {
        waypoint: Waypoint {
            ident: text(ident),
            kind: WaypointKind::Airport,
            latitude: Latitude::new(41.0).unwrap(),
            longitude: Longitude::new(-74.0).unwrap(),
        },
        name: text(name),
        region: text("New York"),
        distance: miles(7.0),
        bearing: Direction::new(30.0).ok(),
        ahead: Direction::new(300.0).ok(),
        listed: Listed::Nothing,
    }
}

/// The page of the plan with `plan` in it.
fn planning(plan: Plan) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan);
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::FlightPlan)).unwrap();
    bench
}

fn page(bench: &Bench) -> PlanPageView {
    match bench.view().page {
        PageView::Planning(page) => page,
        page => panic!("{page:?}"),
    }
}

fn list(bench: &Bench) -> PlanListView {
    match page(bench) {
        PlanPageView::List(list) => list,
        page => panic!("{page:?}"),
    }
}

fn keypad(bench: &Bench) -> IdentView {
    match page(bench) {
        PlanPageView::Ident(keypad) => keypad,
        page => panic!("{page:?}"),
    }
}

fn question(bench: &Bench) -> QuestionView {
    match page(bench) {
        PlanPageView::Asks(question) => question,
        page => panic!("{page:?}"),
    }
}

/// The identifiers in view, or what stands on the key for one more.
fn idents(bench: &Bench) -> Vec<String> {
    let lines = list(bench).lines;
    let words = |line: PlanLine| match line {
        PlanLine::Point(line) => line.ident.as_str().to_owned(),
        PlanLine::Head(line) => match line.head {
            Head::Airway { name, exit } => format!("{}.{}", name.as_str(), exit.as_str()),
            Head::Procedure(kind, loaded) => format!("{} {}", kind.as_str(), loaded.name.as_str()),
        },
        PlanLine::Add => PlanLine::ADD.to_owned(),
    };
    lines.into_iter().flatten().map(words).collect()
}

fn marks(bench: &Bench) -> [Option<LegMark>; 3] {
    list(bench).lines.map(|line| match line {
        Some(PlanLine::Point(line)) => line.leg,
        Some(PlanLine::Head(line)) => line.leg,
        line => panic!("{line:?}"),
    })
}

fn point(place: usize, ident: &str) -> PlanPoint {
    PlanPoint {
        place,
        ident: text(ident),
    }
}

impl Bench {
    fn plan(&mut self, touch: PlanTouch) -> Result<(), Refused> {
        self.touch(Touch::Plan(touch))
    }

    fn of_point(&mut self, key: WaypointKey) -> Result<(), Refused> {
        self.plan(PlanTouch::Waypoint(key))
    }

    /// Enters `ident` and answers what the unit asks then.
    pub(super) fn look_up(&mut self, ident: &str, found: &[Place], predicted: Option<Place>) {
        for sign in ident.chars() {
            self.touch(Touch::Sign(sign)).unwrap();
        }
        self.find(found, predicted);
    }

    /// Answers what the unit looks for now.
    fn find(&mut self, found: &[Place], predicted: Option<Place>) {
        self.inputs.places = self.unit.search().map(|search| {
            let mut all = found.iter().copied();
            Places {
                search,
                found: std::array::from_fn(|_| all.next()),
                predicted,
            }
        });
        self.wait(STEP_S);
    }
}

// Sec. 4.1, fig. 4-2.
#[test]
fn a_plan_begins_with_the_key_for_its_first_point() {
    let mut bench = planning(plan(&[], None));
    assert_eq!(idents(&bench), ["Add Waypoint"]);
    assert_eq!(list(&bench).ends, [Text::EMPTY; 2]);
    assert_eq!(bench.view().left.key, Some(LeftKey::Menu));
    assert_eq!(bench.plan(PlanTouch::Point(0)), REFUSED);

    bench.plan(PlanTouch::Add).unwrap();
    assert_eq!(bench.unit.search(), None);
    assert_eq!(bench.touch(Touch::Enter), REFUSED);
    bench.look_up("KFRG", &[place("KFRG", "Republic")], None);
    let looks_for = Search::Called {
        ident: text("KFRG"),
        around: Around::Before(0),
        kind: None,
    };
    assert_eq!(bench.unit.search(), Some(looks_for));
    let shown = keypad(&bench);
    assert_eq!(shown.found, Some(place("KFRG", "Republic")));
    assert!(!shown.has_several);
    bench.touch(Touch::Enter).unwrap();
    let asked = bench.unit.take_request();
    let republic = place("KFRG", "Republic").waypoint;
    assert_eq!(asked, Some(PlanRequest::Append(republic)));
    assert_eq!(bench.unit.take_request(), None);
    assert_eq!(idents(&bench), ["Add Waypoint"]);
}

// Sec. 4.2, fig. 4-3.
#[test]
fn it_opens_with_the_leg_that_is_flown() {
    let bench = planning(plan(&["KA", "KB", "KC", "KD", "KE"], Some(3)));
    assert_eq!(idents(&bench), ["KC", "KD", "KE"]);
    let shown = list(&bench);
    assert_eq!(shown.ends, [text("KA"), text("KE")]);
    assert_eq!(
        shown.columns,
        [PlanField::DesiredTrack, PlanField::Distance]
    );
    assert_eq!(
        marks(&bench),
        [Some(LegMark::From), Some(LegMark::To), None]
    );
    let [Some(PlanLine::Point(flown)), Some(PlanLine::Point(now)), _] = shown.lines else {
        panic!("{shown:?}");
    };
    let dashes = [PlanValue::Angle(None), PlanValue::Distance(None)];
    assert_eq!(flown.values, dashes);
    assert_eq!(now.values[1], PlanValue::Distance(miles(10.0)));
}

// Sec. 5.2: the aircraft flies to a point of the plan by itself.
#[test]
fn a_leg_that_is_flown_directly_begins_at_no_point() {
    let mut plan = plan(&["KA", "KB", "KC"], Some(1));
    if let Some(active) = &mut plan.active {
        active.is_direct = true;
    }
    let bench = planning(plan);
    assert_eq!(marks(&bench), [None, Some(LegMark::Direct), None]);
}

#[test]
fn the_list_moves_and_ends_with_the_key_for_one_more() {
    let mut bench = planning(plan(&["KA", "KB", "KC", "KD"], Some(1)));
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
    assert_eq!(bench.touch(Touch::Up), REFUSED);
    bench.touch(Touch::Down).unwrap();
    bench.touch(Touch::Down).unwrap();
    assert_eq!(idents(&bench), ["KC", "KD", "Add Waypoint"]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(bench.plan(PlanTouch::Point(2)), REFUSED);
    assert_eq!(bench.plan(PlanTouch::Point(3)), REFUSED);
    bench.plan(PlanTouch::Point(1)).unwrap();
    let PlanPageView::Options(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(options.point, point(3, "KD"));
}

#[test]
fn a_long_plan_is_told_round_what_is_in_view() {
    let many = ["KP"; PLAN_ROWS];
    let mut long = plan(&many, Some(1));
    [long.count, long.lines] = [40; 2];
    let mut bench = planning(long);
    assert_eq!(bench.unit.plan_from(), 0);
    for _ in 0..20 {
        bench.touch(Touch::Down).unwrap();
    }
    let from = bench.unit.plan_from();
    assert!(from < 20 && from + PLAN_ROWS > 23, "{from}");
    // What it has not been told yet is empty, and is no key.
    assert_eq!(idents(&bench), [""; 0]);
    assert_eq!(bench.plan(PlanTouch::Point(0)), REFUSED);
    long.from = from;
    bench.inputs.plan = Some(long);
    bench.wait(STEP_S);
    assert_eq!(idents(&bench), ["KP"; 3]);
}

// Sec. 1.12.2 and fig. 1-26 to 1-29.
#[test]
fn an_answer_to_something_else_is_not_shown() {
    let mut bench = planning(plan(&["KA"], None));
    bench.plan(PlanTouch::Add).unwrap();
    assert_eq!(bench.touch(Touch::Sign(' ')), REFUSED);
    let near = place("KPACK", "");
    bench.look_up("KPA", &[near], Some(near));
    assert_eq!(keypad(&bench).found, Some(near));
    assert_eq!(keypad(&bench).predicted, Some(near));
    bench.touch(Touch::Sign('X')).unwrap();
    let shown = keypad(&bench);
    assert_eq!([shown.found, shown.predicted], [None; 2]);
    assert_eq!(bench.touch(Touch::Enter), REFUSED);
    assert_eq!(bench.plan(PlanTouch::Predicted), REFUSED);
    bench.touch(Touch::Erase).unwrap();
    bench.plan(PlanTouch::Predicted).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Append(near.waypoint)));
}

// Sec. 1.12.1: several waypoints have the same identifier.
#[test]
fn of_several_that_are_called_alike_the_crew_takes_one() {
    let mut bench = planning(plan(&["KA"], None));
    bench.plan(PlanTouch::Add).unwrap();
    let alike = [place("ABC", "Here"), place("ABC", "There")];
    bench.look_up("ABC", &alike, None);
    assert!(keypad(&bench).has_several);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(bench.unit.take_request(), None);
    let PlanPageView::Several(several) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(several.ident, text("ABC"));
    let [first, second, ..] = several.lines;
    assert_eq!([first, second], alike.map(Some));
    assert_eq!(bench.plan(PlanTouch::Found(2)), REFUSED);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(keypad(&bench).entry.text().as_str(), "ABC");
    bench.touch(Touch::Enter).unwrap();
    bench.plan(PlanTouch::Found(1)).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Append(alike[1].waypoint)));
    assert_eq!(idents(&bench), ["KA", "Add Waypoint"]);
}

// Sec. 4.2.1.1, fig. 4-10.
#[test]
fn a_leg_is_flown_once_the_crew_says_so() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Point(0)).unwrap();
    assert_eq!(bench.of_point(WaypointKey::Activate), REFUSED);
    bench.touch(Touch::Back).unwrap();
    bench.plan(PlanTouch::Point(2)).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    let asked = question(&bench);
    assert_eq!(asked.question, PlanQuestion::Activate(point(2, "KC")));
    assert_eq!(asked.from, Some(text("KB")));
    // 'Cancel' leads to the plan, and past the options.
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
    assert_eq!(bench.unit.take_request(), None);
    bench.plan(PlanTouch::Point(2)).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    bench.plan(PlanTouch::Accept).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Activate(point(2, "KC"))));
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
}

// Sec. 4.2.1.2 and 4.2.1.3.
#[test]
fn a_point_is_put_before_or_behind_another() {
    for (key, around) in [
        (WaypointKey::InsertBefore, Around::Before(1)),
        (WaypointKey::InsertAfter, Around::Before(2)),
    ] {
        let mut bench = planning(plan(&["KA", "KB"], Some(1)));
        bench.plan(PlanTouch::Point(1)).unwrap();
        bench.of_point(key).unwrap();
        // 'Cancel' leads back to the options.
        bench.touch(Touch::Back).unwrap();
        assert!(matches!(page(&bench), PlanPageView::Options(_)));
        bench.of_point(key).unwrap();
        let new = place("KX", "New");
        bench.look_up("KX", &[new], None);
        let ident = text("KX");
        assert_eq!(
            bench.unit.search(),
            Some(Search::Called {
                ident,
                around,
                kind: None
            })
        );
        bench.touch(Touch::Enter).unwrap();
        let beside = point(1, "KB");
        let asked = bench.unit.take_request();
        let wanted = match key {
            WaypointKey::InsertBefore => PlanRequest::InsertBefore(beside, new.waypoint),
            _ => PlanRequest::InsertAfter(beside, new.waypoint),
        };
        assert_eq!(asked, Some(wanted));
        assert_eq!(idents(&bench), ["KA", "KB", "Add Waypoint"]);
    }
}

// Sec. 4.2.1.5 and 4.2.3.2.
#[test]
fn a_point_and_a_hold_are_taken_out() {
    let mut with_hold = plan(&["KA", "KB", "HOLD"], Some(1));
    if let Some(row) = &mut with_hold.rows[2] {
        row.kind = RowKind::Hold;
    }
    let mut bench = planning(with_hold);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Remove).unwrap();
    let removes = point(1, "KB");
    assert_eq!(question(&bench).question, PlanQuestion::Remove(removes));
    bench.plan(PlanTouch::Accept).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Remove(removes)));

    bench.plan(PlanTouch::Point(2)).unwrap();
    let PlanPageView::Options(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    let keys: Vec<_> = options.keys.into_iter().flatten().collect();
    assert_eq!(keys, [(WaypointKey::Remove, true)]);
    assert_eq!(bench.of_point(WaypointKey::InsertAfter), REFUSED);
    bench.of_point(WaypointKey::Remove).unwrap();
    assert_eq!(question(&bench).words(), "Remove Holding Pattern?");
}

// Sec. 4.3.2 and 4.3.8.3.
#[test]
fn the_menu_turns_the_plan_round_and_takes_it_away() {
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Invert)).unwrap();
    assert_eq!(bench.unit.take_request(), Some(PlanRequest::Invert));
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Delete)).unwrap();
    assert_eq!(question(&bench).question, PlanQuestion::Delete);
    assert_eq!(bench.unit.take_request(), None);
    bench.plan(PlanTouch::Accept).unwrap();
    assert_eq!(bench.unit.take_request(), Some(PlanRequest::Delete));

    let mut bench = planning(plan(&[], None));
    bench.plan(PlanTouch::Menu).unwrap();
    for key in [PlanKey::Invert, PlanKey::Delete] {
        assert_eq!(bench.plan(PlanTouch::Key(key)), REFUSED);
    }
    assert_eq!(bench.view().notice, None);
}

#[test]
fn what_nobody_has_taken_is_not_lost_to_the_next() {
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Invert)).unwrap();
    bench.plan(PlanTouch::Menu).unwrap();
    assert_eq!(bench.plan(PlanTouch::Key(PlanKey::Invert)), REFUSED);
    assert_eq!(bench.unit.take_request(), Some(PlanRequest::Invert));
    bench.unit.refuse_request();
    assert_eq!(bench.view().notice, Some(Notice::NotPossible));
    // The dark takes along what was asked.
    bench.plan(PlanTouch::Key(PlanKey::Invert)).unwrap();
    bench.lose_supply();
    assert_eq!(bench.unit.take_request(), None);
}

// Angles are counted from where the crew says.
#[test]
fn the_tracks_are_counted_as_the_crew_likes() {
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    let track = |bench: &Bench| match list(bench).lines[1] {
        Some(PlanLine::Point(line)) => line.values[0],
        line => panic!("{line:?}"),
    };
    assert_eq!(track(&bench), PlanValue::Angle(None));
    for (variation_deg, wanted_deg) in [(12.0, 78.0), (-14.0, 104.0), (100.0, 350.0)] {
        bench.inputs.variation_deg = Some(variation_deg);
        bench.wait(STEP_S);
        let wanted = Angle {
            direction: Direction::new(wanted_deg).unwrap(),
            from: NavAngle::Magnetic,
        };
        assert_eq!(track(&bench), PlanValue::Angle(Some(wanted)));
    }
}
