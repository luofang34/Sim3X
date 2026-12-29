//! What the crew sets at the navigator and the flight goes by (190-01004-03 Rev. P, sec. 15.4).

use sim3x_avionics::suite::fms::{PlanSource, WidestScale};
use sim3x_navigator::{
    CourseScale, Message, MessageLine, Setting, SharedPlans, SubKey, Switch, SystemKey,
};

use super::*;

/// With `sub` of the page 'Setup' on the screen.
fn setup(sub: Option<SubKey>) -> Planning {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::System));
    planning.touch(Touch::System(SystemKey::Setup));
    if let Some(sub) = sub {
        planning.touch(Touch::Sub(sub));
    }
    planning
}

/// The full scale that the needle is flown with, nautical miles.
fn full_scale_nm(planning: &Planning) -> f64 {
    planning.flown().guidance.as_ref().unwrap().full_scale_nm
}

/// Table 15-4.
#[test]
fn the_scale_that_is_chosen_at_the_navigator_is_the_widest_that_is_flown() {
    let mut planning = setup(Some(SubKey::Course));
    assert_eq!(full_scale_nm(&planning), 1.0, "near the airport");
    for (nth, widest, flown_nm) in [
        (0, WidestScale::Approach, 0.3),
        (1, WidestScale::Terminal, 1.0),
        (2, WidestScale::Enroute, 1.0),
        (0, WidestScale::Approach, 0.3),
        (3, WidestScale::Auto, 1.0),
    ] {
        planning.touch(Touch::Setting(Setting::Scale));
        planning.touch(Touch::Choice(nth));
        assert_eq!(planning.bench.suite.fms.navigator.widest, widest);
        assert_eq!(full_scale_nm(&planning), flown_nm, "{widest:?}");
    }
}

#[test]
fn the_scale_that_is_chosen_at_the_display_is_that_of_the_navigator_too() {
    let mut planning = setup(None);
    for (widest, scale) in [
        (WidestScale::Approach, CourseScale::Third),
        (WidestScale::Terminal, CourseScale::One),
        (WidestScale::Enroute, CourseScale::Two),
        (WidestScale::Auto, CourseScale::Auto),
    ] {
        let command = Command::Navigator(NavigatorCommand::Scale(widest));
        let bench = &mut planning.bench;
        let (suite, stack) = (&mut bench.suite, &mut bench.stack);
        suite.command_with(command, &planning.world, stack).unwrap();
        planning.step();
        let unit = planning.bench.stack.navigator().unwrap();
        assert_eq!(unit.memory().settings.scale, scale);
        assert_eq!(planning.bench.suite.fms.navigator.widest, widest);
    }
}

#[test]
fn whether_the_needle_changes_to_a_localizer_by_itself_is_set_at_the_navigator() {
    let mut planning = setup(Some(SubKey::Course));
    for captures in [true, false, true] {
        assert_eq!(
            planning.bench.suite.fms.navigator.captures_localizer,
            captures
        );
        planning.touch(Touch::Switch(Switch::LocalizerCapture));
    }
}

/// Sec. 15.4.6.3.
#[test]
fn a_plan_of_the_display_waits_until_the_crew_of_the_navigator_takes_it() {
    let mut planning = setup(None);
    let own = |planning: &mut Planning, command: PlanCommand| {
        let bench = &mut planning.bench;
        let (suite, stack) = (&mut bench.suite, &mut bench.stack);
        suite.command_with(Command::Plan(command), &planning.world, stack)
    };
    let shared = |planning: &Planning| planning.bench.stack.shared_plans(&planning.bench.suite);
    own(&mut planning, PlanCommand::Source(PlanSource::Internal)).unwrap();
    assert_eq!(shared(&planning), SharedPlans::InStep);
    own(&mut planning, PlanCommand::Edit(PlanEdit::Remove(0))).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.flown().plan.legs.len(), 3);
    assert_eq!(shared(&planning), SharedPlans::Offered);
    let told = |planning: &Planning| {
        let mut copy = *planning.bench.stack.navigator().unwrap();
        copy.act(Work::Touch(Touch::Messages)).unwrap();
        match copy.screen() {
            Some(Screen::Page(view)) => match view.page {
                PageView::Messages(list) => list.lines[0],
                page => panic!("{page:?}"),
            },
            screen => panic!("{screen:?}"),
        }
    };
    let off = Some(MessageLine::Unit(Message::PlansOff));
    assert_eq!(told(&planning), off);
    planning.touch(Touch::Switch(Switch::TakesPlans));
    planning.step();
    assert_eq!(planning.flown().plan.legs.len(), 2);
    assert_eq!(shared(&planning), SharedPlans::InStep);
    assert_ne!(told(&planning), off);
}
