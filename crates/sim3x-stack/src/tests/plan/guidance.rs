//! The guidance on the navigator's own page, and its keys for the needle and for a course that is
//! held (190-01004-03 Rev. P, sec. 1.11, 8.4 and 8.5).

use sim3x_avionics::command::NavCommand;
use sim3x_avionics::suite::fms::{PlanLeg, PlanSource};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_lines::Miles;
use sim3x_navigator::{
    BeginView, CourseSource, EndView, FieldValue, GuidanceShown, GuidanceTouch, GuidanceView,
    LegBegin, Text, ToFrom,
};

use super::*;

/// The airport to the west and a point behind it, with the page on the screen of the unit.
pub(super) fn guided() -> Planning {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::DefaultNavigation));
    planning
}

impl Planning {
    pub(super) fn guide(&mut self, touch: GuidanceTouch) {
        self.touch(Touch::Guidance(touch));
    }

    pub(super) fn guidance(&self) -> GuidanceShown {
        match self.page() {
            PageView::Guidance(GuidanceView::Shown(page)) => page,
            page => panic!("{page:?}"),
        }
    }

    fn sequence(&self) -> &'static str {
        self.view().bar.navigation.sequence
    }

    fn source(&self) -> Option<CourseSource> {
        self.view().bar.navigation.source
    }

    fn follow(&mut self, command: Command) {
        let bench = &mut self.bench;
        bench
            .suite
            .command_with(command, &self.world, &mut bench.stack)
            .unwrap();
        self.step();
        self.step();
    }
}

#[test]
fn the_page_shows_the_leg_as_the_display_flies_it() {
    let mut planning = guided();
    let flown = planning.flown();
    let guidance = flown.guidance.unwrap();
    let (leg, next) = (flown.leg.clone().unwrap(), flown.next_leg().unwrap());
    let page = planning.guidance();
    let shown = page.leg.unwrap();
    let at = |leg: &PlanLeg| EndView::At(Text::new(leg.ident()).unwrap(), None);
    assert_eq!((shown.to, shown.next), (at(&leg.to), Some(at(&next))));
    let from = LegBegin::At(Text::new(&leg.from_ident).unwrap());
    assert_eq!(shown.begin, BeginView::Leg(from));
    let [distance, track, bearing, ..] = page.fields.map(|field| field.unwrap().value.unwrap());
    let variation_deg = planning.bench.suite.flight.variation_deg;
    let deg = |value| match value {
        FieldValue::Angle(angle) => angle.direction.get() + variation_deg,
        value => panic!("{value:?}"),
    };
    assert!(wrap_180(deg(track) - guidance.shown_deg).abs() < 1e-6);
    assert!(wrap_180(deg(bearing) - guidance.bearing_deg.unwrap()).abs() < 1e-6);
    let far = Miles::new(guidance.distance_nm.unwrap()).unwrap();
    assert_eq!(distance, FieldValue::Distance(far));
    let phase = planning.view().bar.state.unwrap();
    assert_eq!(phase.as_str(), flown.unit_phase_name());

    planning
        .display(PlanCommand::DirectTo(
            leg.to.point().unwrap().clone().into(),
            None,
        ))
        .unwrap();
    planning.step();
    planning.step();
    let shown = planning.guidance().leg.unwrap();
    assert_eq!(shown.begin, BeginView::Leg(LegBegin::Direct));
}

/// A point along the plan is called there as in the list.
#[test]
fn a_leg_from_a_point_along_the_plan_tells_its_name_with_the_gap() {
    let mut planning = guided();
    for command in [
        PlanCommand::Edit(PlanEdit::AlongTrack(1, 3)),
        PlanCommand::ActivateLeg(3),
    ] {
        planning.display(command).unwrap();
        planning.step();
    }
    planning.step();
    let shown = planning.guidance().leg.unwrap();
    assert_eq!(shown.to, EndView::At(Text::new("ALPHA").unwrap(), None));
    let from = LegBegin::At(Text::new("BRAVO +3").unwrap());
    assert_eq!(shown.begin, BeginView::Leg(from));
}

/// The needle points to the course: to the right of an aircraft that has it on its right.
#[test]
fn the_needle_lies_on_the_side_of_the_course() {
    let planning = guided();
    let leg = planning.flown().leg.clone().unwrap();
    let (begin, end) = (leg.from.unwrap(), leg.to.point().unwrap().at);
    let course_deg = begin.course_deg(end);
    let on_it = begin.moved(course_deg, begin.distance_nm(end) / 2.0);
    for (across_deg, is_right) in [(90.0, false), (-90.0, true)] {
        let begun = planning.clone_with(|bench| {
            let fix = bench.readings.navigator.fix.as_mut().unwrap();
            fix.at = on_it.moved(course_deg + across_deg, 0.3);
        });
        let across_nm = begun.flown().guidance.unwrap().across_nm.unwrap();
        assert_eq!(across_nm < 0.0, is_right, "{across_nm}");
        let needle = begun.guidance().needle.unwrap();
        assert_eq!(needle.right.unwrap() > 0.0, is_right, "{needle:?}");
        assert_eq!(needle.to_from, Some(ToFrom::To));
        let Some(FieldValue::CrossTrack(right_nm)) = begun.value("XTK") else {
            panic!("{:?}", begun.value("XTK"));
        };
        assert!(
            (right_nm - across_deg / 90.0 * 0.3).abs() < 1e-3,
            "{right_nm}"
        );
    }
}

/// 190-02472-00 Rev. G, "Changing the Navigation Source": the key of the navigator changes what the
/// needle of the display follows, which is one choice for both screens.
#[test]
fn the_key_for_the_source_works_the_needle_of_the_display() {
    let mut planning = guided();
    assert_eq!(planning.source(), Some(CourseSource::Gps));
    planning.guide(GuidanceTouch::Source);
    assert_eq!(planning.bench.suite.nav.source, NavSource::Vloc(0));
    assert_eq!(planning.source(), Some(CourseSource::Receiver));
    planning.guide(GuidanceTouch::Source);
    assert_eq!(planning.bench.suite.nav.source, NavSource::Gps);
    // The crew does it at the display.
    let receiver = |nth| Command::Nav(NavCommand::Source(NavSource::Vloc(nth)));
    planning.follow(receiver(0));
    assert_eq!(planning.source(), Some(CourseSource::Receiver));
    planning.follow(receiver(1));
    assert_eq!(planning.source(), None, "the other radio");
    assert_eq!(planning.guidance().source_key, Some(false));
}

#[test]
fn a_needle_that_follows_the_displays_own_plan_is_left_alone() {
    let mut planning = guided();
    planning.guide(GuidanceTouch::Source);
    planning.follow(Command::Nav(NavCommand::Source(NavSource::Gps)));
    planning.follow(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
    assert_eq!(planning.source(), None);
    assert_eq!(planning.guidance().source_key, Some(false));

    // In the same moment both hands choose: that at the display was first.
    let mut planning = guided();
    let unit = planning.bench.stack.navigator_mut().unwrap();
    unit.act(Work::Touch(Touch::Guidance(GuidanceTouch::Source)))
        .unwrap();
    planning
        .bench
        .suite
        .command_with(
            Command::Plan(PlanCommand::Source(PlanSource::Internal)),
            &planning.world,
            &mut planning.bench.stack,
        )
        .unwrap();
    planning.step();
    assert_eq!(planning.bench.suite.nav.source, NavSource::Gps);
    assert_eq!(planning.view().notice, Some(Notice::NotPossible));
}

/// Sec. 8.5. The display counts from magnetic north.
#[test]
fn a_course_that_is_held_there_is_held_on_both() {
    let mut planning = guided();
    let along = planning.flown().guidance.unwrap().shown_deg;
    let variation_deg = planning.bench.suite.flight.variation_deg;
    planning.guide(GuidanceTouch::Hold);
    let held = planning.flown().obs_deg().unwrap();
    assert!(wrap_180(held + variation_deg - along).abs() < 1e-6);
    for digit in [2, 7, 4] {
        planning.touch(Touch::Digit(digit));
    }
    planning.touch(Touch::Enter);
    assert!((planning.flown().obs_deg().unwrap() - 274.0).abs() < 1e-6);
    assert_eq!(planning.sequence(), "OBS");
    let BeginView::Held(Some(course)) = planning.guidance().leg.unwrap().begin else {
        panic!("{:?}", planning.guidance());
    };
    assert!((course.direction.get() - 274.0).abs() < 1e-6);
    planning.guide(GuidanceTouch::Hold);
    assert_eq!(planning.flown().obs_deg(), None);
    assert_eq!(planning.sequence(), "");
}

/// Sec. 8.5: in a hold the key is another one.
#[test]
fn a_plan_that_waits_is_told_to_go_on() {
    let mut planning = guided();
    planning.display(PlanCommand::Suspend).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.sequence(), "SUSP");
    assert_eq!(planning.guidance().hold_key, ("SUSP", true));
    planning.guide(GuidanceTouch::Hold);
    assert!(!planning.flown().is_suspended());
    assert_eq!(planning.guidance().hold_key, ("OBS", true));
}

/// The key in the window of the display for this unit is dead then too.
#[test]
fn no_course_is_held_on_vectors_to_an_approach() {
    let mut planning = guided();
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.display(PlanCommand::VectorsToFinal).unwrap();
    planning.step();
    planning.step();
    assert!(planning.flown().on_vectors() && planning.flown().takes_a_course());
    assert_eq!(planning.guidance().hold_key, ("OBS", false));
}

/// Where the plan ends is as far as the display says, which has it in a field of its own.
#[test]
fn the_end_of_the_plan_is_as_far_as_its_legs_are_long() {
    let planning = guided();
    let suite = &planning.bench.suite;
    let flown = planning.flown();
    let end = planning.bench.stack.leg(suite).unwrap();
    let end = end.guidance.unwrap().destination.unwrap();
    let ground_kt = suite.sensed.navigator.fix.as_ref().unwrap().ground_speed_kt;
    let ends = flown.cumulative(ground_kt, &[]);
    let (nm, ete_s) = ends.last().copied().flatten().unwrap();
    assert!((end.distance.get() - nm).abs() < 1e-9);
    assert!((end.enroute.unwrap().get() - ete_s.unwrap()).abs() < 1e-9);
    assert!(nm > flown.guidance.unwrap().distance_nm.unwrap());
}

impl Planning {
    /// A copy whose readings `change` has changed.
    pub(super) fn clone_with(&self, change: impl FnOnce(&mut Bench)) -> Self {
        let mut copy = Self {
            bench: self.bench.clone(),
            stations: self.stations.clone(),
            world: World::default(),
        };
        change(&mut copy.bench);
        copy.step();
        copy.step();
        copy
    }
}
