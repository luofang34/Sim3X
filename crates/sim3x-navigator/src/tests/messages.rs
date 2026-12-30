use super::*;

/// Puts a fault in.
type Break = fn(&mut Inputs);

/// Every fault that has a message of its own, and what puts it in.
fn faults() -> [(Message, Break); 20] {
    [
        (Message::Flag, |i| i.faults.flag_output = true),
        (Message::ComWeak, |i| i.faults.com.is_hot = true),
        (Message::ComWeak, |i| i.faults.com.is_low = true),
        (Message::ComInoperative, |i| i.faults.com.is_silent = true),
        (Message::ComInoperative, |i| i.is_com_fed = false),
        (Message::ComService, |i| i.faults.com.needs_service = true),
        (Message::ConfigurationModule, |i| {
            i.faults.configuration = true
        }),
        (Message::Hot, |i| i.faults.hot = true),
        (Message::Fan, |i| i.faults.fan = true),
        (Message::CardError, |i| i.card = Some(Card::Unreadable)),
        (Message::GlideslopeFailed, |i| {
            i.faults.glideslope.is_silent = true
        }),
        (Message::GlideslopeService, |i| {
            i.faults.glideslope.needs_service = true
        }),
        (Message::ReceiverService, |i| {
            i.faults.satellites.needs_service = true
        }),
        (Message::ClockBattery, |i| i.faults.clock_battery = true),
        (Message::Calibration, |i| i.faults.calibration = true),
        (Message::InnerCardError, |i| {
            i.faults.inner_card = Some(InnerCardFault::Error);
        }),
        (Message::InnerCardRemoved, |i| {
            i.faults.inner_card = Some(InnerCardFault::Missing);
        }),
        (Message::Variation, |i| i.variation.is_unsure = true),
        (Message::NavFailed, |i| i.faults.nav.is_silent = true),
        (Message::NavService, |i| i.faults.nav.needs_service = true),
    ]
}

// NMS-017, NMS-019 to NMS-021, NMS-023 to NMS-025, NMS-032, NMS-045, NMS-046, NMS-050, NMS-051,
// NMS-053, NMS-055, NMS-056, NMS-064, NMS-085, NMS-086, NPW-029, NMS-007
#[test]
fn each_fault_has_its_message_from_when_it_comes_until_it_goes() {
    assert_eq!(Bench::new().messages(), []);
    for (message, put_in) in faults() {
        let mut bench = Bench::new();
        bench.wait(5.0);
        put_in(&mut bench.inputs);
        bench.wait(STEP_S);
        assert_eq!(bench.messages(), [message]);
        bench.inputs = healthy();
        bench.wait(STEP_S);
        let left: &[Message] = match message {
            // The card that could not be read is out now.
            Message::CardError => &[Message::CardRemoved],
            _ => &[],
        };
        assert_eq!(bench.messages(), left, "{message:?}");
    }
}

// NFL-018
#[test]
fn without_its_fan_everything_goes_on() {
    let mut bench = Bench::new();
    let before = bench.view();
    bench.inputs.faults.fan = true;
    bench.wait(600.0);
    let after = bench.view();
    assert_eq!((after.page, after.right), (before.page, before.right));
    assert!(bench.unit.position().is_some());
}

// NMS-035, NMS-036
#[test]
fn a_missing_heading_or_altitude_is_told_only_where_it_is_wired() {
    let mut bench = Bench::new();
    bench.inputs.heading = None;
    bench.inputs.pressure_altitude = None;
    bench.wait(STEP_S);
    let both = [Message::Heading, Message::PressureAltitude];
    assert_eq!(bench.messages(), both);
    let without = Setup {
        has_heading: false,
        has_pressure_altitude: false,
        ..setup()
    };
    let mut other = Bench::of(memory(), without);
    other.inputs = bench.inputs;
    other.wait(STEP_S);
    assert_eq!(other.messages(), []);
}

// NUN-026, NMS-033
#[test]
fn a_card_that_is_taken_out_is_told_until_it_is_back() {
    let mut bench = Bench::new();
    assert_eq!(bench.messages(), [], "there was none");
    let card = Some(Card::Readable([None; DATABASES]));
    bench.inputs.card = card;
    bench.wait(STEP_S);
    bench.inputs.card = None;
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), [Message::CardRemoved]);
    bench.inputs.card = card;
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), []);
}

fn blinks(bench: &Bench) -> bool {
    bench.view().left.messages.unwrap().blinks
}

// NMS-001, NMS-002, NMS-006, NMS-009
#[test]
fn a_new_message_blinks_until_the_list_was_shown_and_stays_in_it() {
    let mut bench = Bench::new();
    assert!(!blinks(&bench));
    bench.inputs.faults.fan = true;
    bench.wait(STEP_S);
    assert!(blinks(&bench) && bench.unit.has_unread_message());
    bench.touch(Touch::Messages).unwrap();
    assert!(!blinks(&bench) && !bench.unit.has_unread_message());
    bench.touch(Touch::Back).unwrap();
    bench.wait(1.0);
    assert!(!blinks(&bench));
    assert_eq!(bench.messages(), [Message::Fan]);
}

// NMS-006
#[test]
fn a_message_that_comes_back_blinks_again() {
    let mut bench = Bench::new();
    for _ in 0..2 {
        bench.inputs.faults.fan = true;
        bench.wait(STEP_S);
        assert!(blinks(&bench));
        bench.touch(Touch::Messages).unwrap();
        bench.touch(Touch::Messages).unwrap();
        bench.inputs.faults.fan = false;
        bench.wait(STEP_S);
        assert!(!blinks(&bench));
    }
}

// NMS-003, NMS-004
#[test]
fn back_and_the_same_key_again_lead_from_the_list_to_the_page_before() {
    for way_out in [Touch::Back, Touch::Messages] {
        let mut bench = Bench::new();
        bench.touch(Touch::Messages).unwrap();
        assert!(matches!(bench.page(), PageView::Messages(_)));
        bench.touch(way_out).unwrap();
        assert!(bench.is_home());
    }
}

// NMS-008, NUN-021
#[test]
fn the_newest_message_stands_at_the_top_and_three_are_in_view() {
    let mut bench = Bench::new();
    let in_turn: [fn(&mut Inputs); 4] = [
        |i| i.faults.nav.is_silent = true,
        |i| i.faults.fan = true,
        |i| i.faults.clock_battery = true,
        |i| i.faults.hot = true,
    ];
    for put_in in in_turn {
        put_in(&mut bench.inputs);
        bench.wait(STEP_S);
    }
    bench.touch(Touch::Messages).unwrap();
    let PageView::Messages(list) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let top =
        [Message::Hot, Message::ClockBattery, Message::Fan].map(|m| Some(MessageLine::Unit(m)));
    assert_eq!(list.lines, top);
    bench.touch(Touch::Down).unwrap();
    // The list gets shorter while it is moved down.
    bench.inputs = healthy();
    bench.inputs.faults.hot = true;
    bench.wait(STEP_S);
    let PageView::Messages(list) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(
        list.lines,
        [Some(MessageLine::Unit(Message::Hot)), None, None]
    );
}

// Sec. 16, "FLIGHT PLAN IMPORT"
#[test]
fn a_plan_that_the_display_shares_in_vain_is_told_until_the_crew_takes_it() {
    let table = [
        (Some(false), SharedPlans::Offered, &[Message::PlansOff][..]),
        (Some(false), SharedPlans::InStep, &[]),
        (Some(false), SharedPlans::Silent, &[]),
        (Some(true), SharedPlans::Offered, &[]),
        (Some(true), SharedPlans::InStep, &[]),
        (Some(true), SharedPlans::Silent, &[Message::PlansLost]),
        (None, SharedPlans::Offered, &[]),
        (None, SharedPlans::Silent, &[]),
    ];
    for (takes_plans, comes, told) in table {
        let setup = Setup {
            takes_plans,
            ..setup()
        };
        let mut bench = Bench::of(memory(), setup);
        assert_eq!(bench.messages(), [], "the display may still be starting");
        bench.inputs.shared_plans = SharedPlans::InStep;
        bench.wait(STEP_S);
        assert_eq!(bench.messages(), []);
        bench.inputs.shared_plans = comes;
        bench.wait(STEP_S);
        assert_eq!(bench.messages(), told, "{takes_plans:?} {comes:?}");
        bench.inputs.shared_plans = SharedPlans::InStep;
        bench.wait(STEP_S);
        assert_eq!(bench.messages(), []);
    }
}

// NMS-005
#[test]
fn a_message_has_a_title_in_capitals_and_a_text_with_the_name_of_the_setup() {
    for message in Message::ALL {
        let title = message.title("NAV").to_string();
        assert_eq!(title, title.to_uppercase());
        let text = message.text("NAV").to_string();
        assert!(text.ends_with('.'), "{text}");
        assert!(!format!("{title}{text}").contains(['{', '}']));
    }
    let hot = Message::Hot.text(PRODUCT.short_name).to_string();
    assert_eq!(hot, "NAV too hot. The display is dimmed.");
    let title = Message::Calibration.title("NAV").to_string();
    assert_eq!(title, "NAV");
}

#[test]
fn every_message_can_stand_in_the_list_at_the_same_time() {
    let mut bench = Bench::new();
    for (message, put_in) in faults() {
        if message != Message::InnerCardError {
            put_in(&mut bench.inputs);
        }
    }
    bench.wait(STEP_S);
    // Two of them come from two faults each, and one was left out.
    assert_eq!(bench.messages().len(), faults().len() - 3);
}
