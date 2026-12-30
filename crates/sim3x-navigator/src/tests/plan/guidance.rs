//! The page with the guidance (190-01004-03 Rev. P, sec. 1.11, 8.4 and 8.5).

use super::*;

pub(super) fn degrees(deg: f64) -> Direction {
    Direction::new(deg).unwrap()
}

fn magnetic(deg: f64) -> FieldValue {
    FieldValue::Angle(Angle {
        direction: degrees(deg),
        from: NavAngle::Magnetic,
    })
}

fn to(ident: &str) -> LegPoint {
    LegPoint {
        ident: text(ident),
        fix: None,
        course: None,
    }
}

/// The leg from KTWF to KPUC and on to KDEN, 100 degrees by the map, which goes on by itself.
pub(in crate::tests) fn leg() -> Leg {
    Leg {
        begin: LegBegin::At(text("KTWF")),
        to: to("KPUC"),
        next: Some(to("KDEN")),
        sequence: Sequence::Runs(Some(Stop::Course)),
        guidance: Some(Guidance {
            phase: text("TERM"),
            track: degrees(100.0),
            needle: Some(-0.4),
            across_nm: Some(0.4),
            to_from: Some(ToFrom::To),
            bearing: Direction::new(103.0).ok(),
            distance: miles(6.8),
            enroute: Seconds::new(242.0).ok(),
            destination: Some(Destination {
                distance: miles(187.0).unwrap(),
                enroute: Seconds::new(4_800.0).ok(),
            }),
        }),
        hold: None,
    }
}

pub(super) fn flying(leg: Leg, setup: Setup) -> Bench {
    let mut bench = Bench::of(memory(), setup);
    let noon = Seconds::new(20_812.5 * 86_400.0).ok();
    bench.inputs.leg = Some(leg);
    bench.inputs.course_source = Some(CourseSource::Gps);
    bench.inputs.variation.deg = Some(-11.0);
    bench.inputs.satellites.report = Some(PositionReport {
        ground_speed: GroundSpeed::new(101.0).ok(),
        track: Direction::new(98.0).ok(),
        utc: noon,
        ..report()
    });
    bench.wait(STEP_S);
    bench
}

/// The page over the Home page, for an aircraft on `leg`.
fn guided(leg: Leg) -> Bench {
    let mut bench = flying(leg, setup());
    bench
        .touch(Touch::Home(HomeKey::DefaultNavigation))
        .unwrap();
    bench
}

fn stopped(sequence: Sequence) -> Leg {
    Leg { sequence, ..leg() }
}

fn shown(bench: &Bench) -> GuidanceShown {
    match bench.page() {
        PageView::Guidance(GuidanceView::Shown(page)) => page,
        page => panic!("{page:?}"),
    }
}

fn values(bench: &Bench) -> [Option<FieldValue>; 6] {
    shown(bench).fields.map(|field| field.unwrap().value)
}

impl Bench {
    fn guide(&mut self, touch: GuidanceTouch) -> Result<(), Refused> {
        self.touch(Touch::Guidance(touch))
    }

    fn asked(&mut self) -> Option<PlanRequest> {
        self.unit.take_request()
    }
}

// Fig. 1-22.
#[test]
fn it_shows_the_leg_that_is_flown_and_six_values() {
    let bench = guided(leg());
    let page = shown(&bench);
    let names = page.fields.map(|field| field.unwrap().field.as_str());
    assert_eq!(names, ["DIS", "DTK", "BRG", "GS", "TRK", "ETE"]);
    let known = [
        FieldValue::Distance(miles(6.8).unwrap()),
        magnetic(111.0),
        magnetic(114.0),
        FieldValue::Speed(GroundSpeed::new(101.0).unwrap()),
        magnetic(109.0),
        FieldValue::Duration(Seconds::new(242.0).unwrap()),
    ];
    assert_eq!(values(&bench), known.map(Some));
    let leg = page.leg.unwrap();
    assert_eq!(leg.begin, BeginView::Leg(LegBegin::At(text("KTWF"))));
    let at = |ident| EndView::At(text(ident), None);
    assert_eq!((leg.to, leg.next), (at("KPUC"), Some(at("KDEN"))));
    let needle = NeedleView {
        right: Some(-0.4),
        to_from: Some(ToFrom::To),
    };
    assert_eq!(page.needle, Some(needle));
    assert_eq!(
        (page.source_key, page.hold_key),
        (Some(true), ("OBS", true))
    );
    let view = bench.view();
    let phase = view.bar.state.unwrap();
    assert_eq!((phase.as_str(), phase.ink()), ("TERM", Ink::Green));
    let source = view.bar.navigation.source.unwrap();
    assert_eq!((source.as_str(), source.ink()), ("GPS", Ink::Magenta));
    assert_eq!(view.bar.navigation.sequence, "");
    assert_eq!(
        (view.left.key, view.right),
        (Some(LeftKey::Menu), Right::Map)
    );
}

// NGP-001, fig. 15-6
#[test]
fn the_page_with_the_satellites_has_the_phase_of_flight() {
    let mut bench = flying(leg(), setup());
    let phase = |bench: &Bench| match bench.page() {
        PageView::GpsStatus(page) => page.phase,
        other => panic!("{other:?}"),
    };
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::GpsStatus)).unwrap();
    assert_eq!(phase(&bench), Some(text("TERM")));
    bench.inputs.leg.as_mut().unwrap().guidance = None;
    bench.wait(STEP_S);
    assert_eq!(phase(&bench), None);
}

// NGP-022
#[test]
fn without_a_position_nothing_guides() {
    let mut bench = guided(leg());
    bench.inputs.satellites.is_erroneous = true;
    bench.wait(STEP_S);
    assert_eq!(values(&bench), [None; 6]);
    let page = shown(&bench);
    assert_eq!((page.needle, page.hold_key), (None, ("OBS", false)));
    assert!(page.leg.is_some(), "the plan is still there");
    assert_eq!(bench.view().bar.state, None);
    assert_eq!(bench.guide(GuidanceTouch::Hold), REFUSED);

    let mut bench = guided(leg());
    bench.inputs.leg = None;
    bench.wait(STEP_S);
    let page = shown(&bench);
    assert_eq!((page.leg, page.needle), (None, None));
    assert_eq!(bench.guide(GuidanceTouch::Hold), REFUSED);
}

// Sec. 8.4.
#[test]
fn the_key_for_the_source_asks_for_the_other_one_and_the_line_tells_which_it_is() {
    let mut bench = guided(leg());
    bench.guide(GuidanceTouch::Source).unwrap();
    let receiver = PlanRequest::Follow(CourseSource::Receiver);
    assert_eq!(bench.asked(), Some(receiver));
    // It is the display that says what its needle follows.
    assert_eq!(bench.view().bar.navigation.source, Some(CourseSource::Gps));
    bench.inputs.course_source = Some(CourseSource::Receiver);
    bench.wait(STEP_S);
    let source = bench.view().bar.navigation.source.unwrap();
    assert_eq!((source.as_str(), source.ink()), ("VLOC", Ink::Green));
    // The page itself goes on with the plan.
    assert!(shown(&bench).needle.is_some());
    bench.guide(GuidanceTouch::Source).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Follow(CourseSource::Gps)));

    bench.inputs.course_source = None;
    bench.wait(STEP_S);
    assert_eq!(bench.view().bar.navigation.source, None);
    assert_eq!(shown(&bench).source_key, Some(false));
    assert_eq!(bench.guide(GuidanceTouch::Source), REFUSED);
}

// Sec. 8.4: whether there is the key is for the installer to say.
#[test]
fn a_unit_without_the_key_for_the_source_has_none() {
    let without = Setup {
        has_course_key: false,
        ..setup()
    };
    let mut bench = flying(leg(), without);
    bench
        .touch(Touch::Home(HomeKey::DefaultNavigation))
        .unwrap();
    assert_eq!(shown(&bench).source_key, None);
    assert_eq!(bench.guide(GuidanceTouch::Source), REFUSED);
    assert_eq!(bench.asked(), None);
    assert_eq!(bench.view().bar.navigation.source, Some(CourseSource::Gps));
}

// Sec. 8.5, fig. 8-48.
#[test]
fn a_course_is_held_and_another_one_entered() {
    let mut bench = guided(leg());
    bench.guide(GuidanceTouch::Hold).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Hold(degrees(100.0))));
    let PageView::Guidance(GuidanceView::Course(entry)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(entry.value(), Some(111.0), "by the compass");
    assert_eq!(bench.view().right, Right::Enter);
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.digits(&[2, 7, 4]);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Hold(degrees(263.0))));

    bench.inputs.leg = Some(stopped(Sequence::Held(degrees(263.0))));
    bench.wait(STEP_S);
    let page = shown(&bench);
    let course = Angle {
        direction: degrees(274.0),
        from: NavAngle::Magnetic,
    };
    assert_eq!(page.leg.unwrap().begin, BeginView::Held(Some(course)));
    assert_eq!(bench.view().bar.navigation.sequence, "OBS");
    assert_eq!(page.hold_key, ("OBS", true));
    bench.guide(GuidanceTouch::Hold).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Release));
    assert!(matches!(
        bench.page(),
        PageView::Guidance(GuidanceView::Shown(_))
    ));
}

#[test]
fn a_course_that_is_none_is_not_held_and_cancel_leaves_the_first() {
    let mut bench = guided(leg());
    bench.guide(GuidanceTouch::Hold).unwrap();
    bench.asked();
    bench.digits(&[3, 6, 1]);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::ValueOutOfRange));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(bench.asked(), None);
    assert_eq!(shown(&bench).hold_key, ("OBS", true));
}

// Sec. 8.5, the second paragraph.
#[test]
fn on_a_leg_that_takes_no_course_the_key_stops_the_plan_and_lets_it_go_on() {
    let mut bench = guided(stopped(Sequence::Runs(Some(Stop::Waiting))));
    assert_eq!(shown(&bench).hold_key, ("SUSP", true));
    assert_eq!(bench.view().bar.navigation.sequence, "");
    bench.guide(GuidanceTouch::Hold).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Suspend));

    let mut bench = guided(stopped(Sequence::Waits));
    assert_eq!(shown(&bench).hold_key, ("SUSP", true));
    assert_eq!(bench.view().bar.navigation.sequence, "SUSP");
    bench.guide(GuidanceTouch::Hold).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Resume));

    let mut bench = guided(stopped(Sequence::Runs(None)));
    assert_eq!(shown(&bench).hold_key, ("OBS", false));
    assert_eq!(bench.guide(GuidanceTouch::Hold), REFUSED);
}

// Sec. 1.11 and fig. 1-22.
#[test]
fn the_leg_leads_to_the_plan_and_a_key_to_the_map() {
    let mut bench = guided(leg());
    assert_eq!(bench.view().right, Right::Map);
    bench.guide(GuidanceTouch::Map).unwrap();
    assert!(matches!(bench.page(), PageView::Map(_)));
    bench.touch(Touch::Back).unwrap();
    bench.guide(GuidanceTouch::Leg).unwrap();
    assert!(matches!(
        bench.page(),
        PageView::Planning(PlanPageView::List(_))
    ));
}

/// Opens the lists for the value at `place` and takes the one that is called `name`.
fn choose(bench: &mut Bench, place: usize, tab: FieldTab, name: &str) {
    bench.guide(GuidanceTouch::Field(place)).unwrap();
    let setting = Setting::Field(FieldPlace::Navigation(place), tab);
    bench.touch(Touch::Tab(tab)).unwrap();
    let words = setting.words();
    let chosen = words.iter().position(|words| *words == name);
    bench.touch(Touch::Choice(chosen.unwrap())).unwrap();
}

// Sec. 1.11.1, fig. 1-23 and 1-24.
#[test]
fn the_values_on_it_are_chosen_and_set_back() {
    let mut bench = guided(leg());
    let side = bench.view().field;
    assert_eq!(bench.guide(GuidanceTouch::Configure), REFUSED);
    bench.guide(GuidanceTouch::Menu).unwrap();
    assert_eq!(bench.page(), PageView::Guidance(GuidanceView::Menu));
    bench.guide(GuidanceTouch::Configure).unwrap();
    assert_eq!(bench.guide(GuidanceTouch::Field(6)), REFUSED);
    for (place, name) in [
        (0, "DIS to Dest"),
        (1, "ACTV WPT"),
        (2, "ETA"),
        (3, "ETA at Dest"),
        (4, "ETE to Dest"),
        (5, "OFF"),
    ] {
        choose(&mut bench, place, FieldTab::Data, name);
    }
    let PageView::Guidance(GuidanceView::Fields(fields)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let [.., eta, eta_at_end, _, off] = fields;
    assert!(off.field.is_off());
    for (field, words) in [(eta, "12:04:02 UTC"), (eta_at_end, "13:20:00 UTC")] {
        let Some(FieldValue::Time(clock)) = field.value else {
            panic!("{field:?}");
        };
        assert_eq!(clock.to_string(), words);
    }
    bench.touch(Touch::Back).unwrap();
    let [end, point, .., enroute, off] = shown(&bench).fields;
    let value = |field: Option<FieldView>| field.unwrap().value.unwrap();
    assert_eq!(value(end), FieldValue::Distance(miles(187.0).unwrap()));
    assert_eq!(value(point), FieldValue::Name(text("KPUC")));
    let far = Seconds::new(4_800.0).unwrap();
    assert_eq!(value(enroute), FieldValue::Duration(far));
    assert_eq!(off, None);
    assert_eq!(
        bench.view().field,
        side,
        "the field at the side has its own"
    );

    bench.guide(GuidanceTouch::Menu).unwrap();
    bench.guide(GuidanceTouch::Restore).unwrap();
    let names = shown(&bench)
        .fields
        .map(|field| field.unwrap().field.as_str());
    assert_eq!(names, ["DIS", "DTK", "BRG", "GS", "TRK", "ETE"]);
}

// NSY-035 and NSY-036
#[test]
fn a_function_and_the_way_to_a_page_work_where_they_stand() {
    let mut bench = guided(leg());
    assert_eq!(bench.guide(GuidanceTouch::Field(0)), REFUSED, "a value");
    bench.guide(GuidanceTouch::Menu).unwrap();
    bench.guide(GuidanceTouch::Configure).unwrap();
    choose(&mut bench, 0, FieldTab::Function, "CDI");
    choose(&mut bench, 1, FieldTab::Function, "OBS/Suspend");
    choose(&mut bench, 2, FieldTab::Page, "Flight Plan");
    bench.touch(Touch::Back).unwrap();
    bench.guide(GuidanceTouch::Field(0)).unwrap();
    let receiver = PlanRequest::Follow(CourseSource::Receiver);
    assert_eq!(bench.asked(), Some(receiver));
    bench.guide(GuidanceTouch::Field(1)).unwrap();
    assert_eq!(bench.asked(), Some(PlanRequest::Hold(degrees(100.0))));
    bench.touch(Touch::Back).unwrap();
    bench.guide(GuidanceTouch::Field(2)).unwrap();
    assert!(matches!(bench.page(), PageView::Planning(_)));
    bench.touch(Touch::Back).unwrap();
    shown(&bench);
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

/// With a hand on the field at the right again and again, one keypad stands over the page.
#[test]
fn the_field_at_the_side_holds_the_course_as_well() {
    let mut bench = flying(leg(), setup());
    let page = SystemPage::Main(SystemKey::UserFields);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::UserFields)).unwrap();
    assert!(matches!(bench.page(), PageView::Settings(view) if view.page == page));
    bench.touch(Touch::Field).unwrap();
    bench.touch(Touch::Tab(FieldTab::Function)).unwrap();
    bench.touch(Touch::Choice(1)).unwrap();
    bench.press(Key::Home).unwrap();
    for _ in 0..3 {
        bench.touch(Touch::Field).unwrap();
        assert_eq!(bench.asked(), Some(PlanRequest::Hold(degrees(100.0))));
        assert!(matches!(
            bench.page(),
            PageView::Guidance(GuidanceView::Course(_))
        ));
    }
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

/// The start pages show nothing of the flight.
#[test]
fn the_line_along_the_bottom_tells_of_it_once_the_unit_has_started() {
    let mut bench = guided(leg());
    bench.lose_supply();
    bench.touch(Touch::Anywhere).unwrap();
    bench.wait(STEP_S);
    let bar = bench.view().bar;
    assert_eq!(
        (bar.state, bar.navigation),
        (None, Annunciations::default())
    );
}

/// Where it begins gives way to what is flown, as it does to a course that is held.
#[test]
fn a_leg_without_a_waypoint_tells_what_is_flown() {
    let heading = |is_all| LegCourse {
        by: CourseBy::Heading,
        direction: degrees(117.0),
        is_all,
    };
    let flown = |is_all| Leg {
        to: LegPoint {
            course: Some(heading(is_all)),
            ..to("4551FT")
        },
        ..leg()
    };
    let written = CourseView {
        by: CourseBy::Heading,
        angle: Some(Angle {
            direction: degrees(128.0),
            from: NavAngle::Magnetic,
        }),
    };
    let page = |leg| shown(&guided(leg)).leg.unwrap();
    let climb = page(flown(false));
    assert_eq!(climb.begin, BeginView::Flown(written));
    assert_eq!(climb.to, EndView::At(text("4551FT"), None));

    // Nothing else is to be told of one that ends with the turn onto the next.
    let turn = page(flown(true));
    assert_eq!(turn.begin, BeginView::Leg(LegBegin::At(text("KTWF"))));
    assert_eq!(turn.to, EndView::Turn(written));

    let held = Leg {
        sequence: Sequence::Held(degrees(100.0)),
        ..flown(false)
    };
    assert!(matches!(page(held).begin, BeginView::Held(Some(_))));
}
