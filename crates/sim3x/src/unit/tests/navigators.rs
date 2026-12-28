//! The external navigator at its own controls, and what passes between it and the display.

use sim3x_avionics::command::{Command, NavCommand};
use sim3x_avionics::demo::World;
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::sensed::NavigatorLink;
use sim3x_avionics::suite::fms::{
    Answer, CdiScale, FlightPhase, FlightPlan, Navigation, NavigatorCommand, PlanCommand, PlanEdit,
    PlanSource, Sequence, StoredCommand, WidestScale,
};
use sim3x_avionics::suite::nav::NavSource;

use super::crew::Crew;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, Page, PlanWindow, PointFor, Popup, Setup, Tool};
use crate::unit::planning::Worked;

const NAVIGATOR: Popup = Popup::Plan(PlanWindow::Navigator);

fn theirs(command: PlanCommand) -> Act {
    Act::Send(Worked::Navigator.command(command))
}

fn own(command: PlanCommand) -> Act {
    Act::Send(Command::Plan(command))
}

fn idents(plan: &FlightPlan) -> String {
    let idents: Vec<_> = plan.legs.iter().map(|p| p.ident()).collect();
    idents.join(" ")
}

fn flown(crew: &Crew) -> &Navigation {
    &crew.flier.suite.fms.navigator.flown
}

/// The points of the navigator's plan.
fn planned(crew: &Crew) -> String {
    idents(&flown(crew).plan)
}

fn adds(act: &Act) -> bool {
    matches!(act, Act::Enter(Entry::Point(PointFor::Insert(_))))
}

/// A plan of two stored points, as a tablet sends it.
fn sent() -> PlanCommand {
    let mut plan = Crew::aboard().flier.suite.fms.plan.clone();
    plan.legs.reverse();
    plan.name = Some("TABLET".to_owned());
    PlanCommand::Receive(Box::new(plan))
}

/// With the approach from the west loaded at the navigator, whose window is open.
fn loaded() -> Crew {
    let mut crew = Crew::aboard();
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate: false,
    };
    crew.flier.send(Worked::Navigator.command(load));
    crew.at_navigator();
    crew
}

/// Touches the row `wanted` of the navigator's menu.
fn from_menu(crew: &mut Crew, wanted: PlanCommand) {
    crew.key(Key::Menu);
    let command = Worked::Navigator.command(wanted);
    let does = |act: &Act| match act {
        Act::Send(sent) | Act::SendClose(sent) => *sent == command,
        _ => false,
    };
    crew.tap_on(does);
    while crew.top() != Some(&NAVIGATOR) {
        crew.key(Key::Back);
    }
}

#[test]
fn the_plan_of_the_navigator_is_changed_at_its_own_controls_only() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Plan);
    crew.look();
    assert_eq!(crew.lettered("External"), 1);
    assert!(!crew.offers(adds));
    crew.key(Key::Menu);
    let edits = |act: &Act| {
        let text = format!("{act:?}");
        ["Invert", "Clear", "Draft", "Send)", "Procedures"]
            .iter()
            .any(|word| text.contains(word))
    };
    assert!(!crew.offers(edits));
    // The window of a waypoint shows it and changes nothing.
    crew.unit.state.popups.clear();
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    assert!(!crew.offers(adds));
    let before = planned(&crew);
    crew.at_navigator();
    assert_eq!(crew.lettered("GPS NAVIGATOR"), 1);
    crew.tap_on(adds);
    crew.enter("KIVY");
    assert_eq!(crew.top(), Some(&NAVIGATOR));
    assert_eq!(planned(&crew), format!("{before} KIVY"));
    // It is one plan, wherever it is looked at.
    assert_eq!(idents(&crew.flier.suite.fms.plan), format!("{before} KIVY"));
}

/// The crew leaves the plan where it waits when it is asked about the missed approach.
fn crew_stays(act: &Act) -> bool {
    *act == Act::Send(Command::Navigator(NavigatorCommand::RemainSuspended))
}

#[test]
fn an_approach_is_flown_from_its_loading_to_the_missed_approach() {
    let mut crew = loaded();
    assert!(flown(&crew).approach().is_some() && !flown(&crew).approach_active());
    crew.key(Key::Menu);
    crew.tap(&Act::Instead(Popup::Plan(PlanWindow::Approach)));
    let vectors = theirs(PlanCommand::VectorsToFinal);
    crew.tap_on(|act| matches!(act, Act::All(acts) if acts.first() == Some(&vectors)));
    assert!(flown(&crew).on_vectors());
    from_menu(&mut crew, PlanCommand::ActivateApproach);
    assert!(flown(&crew).approach_active() && !flown(&crew).on_vectors());

    // Down to the runway without a word of the crew, where the plan waits.
    let roles = |crew: &Crew| flown(crew).leg.as_ref().unwrap().to.role();
    let end = flown(&crew).plan.legs.iter();
    let missed = end
        .clone()
        .position(|p| p.role() == FixRole::MissedApproachPoint);
    let runway = flown(&crew).plan.legs[missed.unwrap()].place().unwrap();
    let leg = PlanCommand::ActivateLeg(missed.unwrap());
    crew.flier.send(Worked::Navigator.command(leg));
    crew.flier.at = runway.moved(270.0, 0.3);
    crew.flier.heading_true = 90.0;
    crew.flier.altitude_ft = 400.0;
    crew.pass(20.0);
    assert_eq!(flown(&crew).sequence, Sequence::Suspended);
    assert_eq!(roles(&crew), FixRole::MissedApproachPoint);
    assert!(crew.lettered("SUSP") >= 2, "the word and the lamp");
    assert!(crew.offers(|act| *act == theirs(PlanCommand::MissedApproach)));
    crew.tap_on(crew_stays);
    assert!(!crew.offers(crew_stays));
    assert_eq!(flown(&crew).sequence, Sequence::Suspended);
    crew.tap(&theirs(PlanCommand::Resume));
    assert_eq!(flown(&crew).sequence, Sequence::Running);
    assert_eq!(roles(&crew), FixRole::Missed);
    // The display follows all of it, and the crew takes the approach out again.
    assert_eq!(crew.flier.suite.fms.leg, flown(&crew).leg);
    let kind = sim3x_avionics::navdata::ProcedureKind::Approach;
    from_menu(
        &mut crew,
        PlanCommand::Edit(PlanEdit::RemoveProcedure(kind)),
    );
    assert!(flown(&crew).approach().is_none());
}

/// The navigator asks about a hold on the way in once the approach is flown, and no longer when
/// the crew has answered.
#[test]
fn the_navigator_offers_to_leave_out_a_hold_on_the_way_in() {
    let mut crew = Crew::aboard();
    crew.flier.world.procedures = World::coded().procedures;
    let skip = theirs(PlanCommand::SkipHold);
    let skips = |act: &Act| *act == skip;
    let load = |activate| PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "I09X".to_owned(),
        transition: Some("ASIDE".to_owned()),
        activate,
    };
    crew.flier.send(Worked::Navigator.command(load(false)));
    crew.at_navigator();
    assert!(!crew.offers(skips));
    crew.flier.send(Worked::Navigator.command(load(true)));
    crew.look();
    assert!(crew.is_called(skips, "Skip Hold FINAL"));
    let before = flown(&crew).plan.legs.len();
    crew.tap(&skip);
    assert_eq!(flown(&crew).plan.legs.len(), before - 1);
    assert!(!crew.offers(skips));
}

#[test]
fn a_course_is_held_and_let_go_at_the_navigator() {
    let mut crew = Crew::aboard();
    crew.at_navigator();
    let course = Worked::Navigator.course(&crew.flier.suite).unwrap();
    let holds = |act: &Act| {
        let Act::Send(Command::Navigator(NavigatorCommand::Plan(command))) = act else {
            return false;
        };
        matches!(command, PlanCommand::Obs(Some(_)))
    };
    crew.tap_on(holds);
    let held = flown(&crew).obs_deg().unwrap();
    assert!((held - course).abs() < 0.5, "{held} {course}");
    // The display's page may now change that course, and nothing else.
    crew.unit.state.popups.clear();
    crew.unit.state.show(Page::Plan);
    crew.key(Key::Menu);
    let change = Act::All(vec![Act::Close, Act::Enter(Entry::Obs(Worked::Active))]);
    assert!(crew.offers(|act| *act == change));
    crew.tap(&Act::SendClose(Command::Plan(PlanCommand::Obs(None))));
    assert_eq!(flown(&crew).obs_deg(), None);
    crew.key(Key::Menu);
    assert!(!crew.offers(|act| *act == change));
    crew.at_navigator();
    crew.tap_on(holds);
    crew.tap(&theirs(PlanCommand::Obs(None)));
    assert_eq!(flown(&crew).obs_deg(), None);
}

#[test]
fn the_needle_changes_between_the_plan_and_the_receiver_at_the_navigator() {
    let mut crew = Crew::aboard();
    crew.at_navigator();
    let to = |source| Act::Send(Command::Nav(NavCommand::Source(source)));
    let needle = |crew: &Crew| crew.flier.suite.nav.source;
    let (plan, receiver) = (NavSource::Gps, NavSource::Vloc(0));
    let changes = |act: &Act| matches!(act, Act::Send(Command::Nav(NavCommand::Source(_))));
    assert_eq!(needle(&crew), plan);
    crew.tap(&to(receiver));
    crew.pass(0.5);
    assert_eq!(needle(&crew), receiver);
    assert_eq!(crew.lettered("VLOC   "), 1);
    crew.tap(&to(plan));
    crew.pass(0.5);
    assert_eq!(needle(&crew), plan);
    assert_eq!(crew.flier.suite.fms.source, PlanSource::Navigator);
    assert_eq!(crew.lettered("VLOC   "), 0);
    // It has no say over a needle that follows another unit.
    crew.flier
        .send(Command::Nav(NavCommand::Source(NavSource::Vloc(1))));
    crew.pass(0.5);
    assert!(!crew.offers(changes));
    crew.flier.send(Command::Nav(NavCommand::Source(plan)));
    crew.flier
        .send(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
    crew.pass(0.5);
    assert!(!crew.offers(changes));
}

#[test]
fn a_navigator_without_power_says_so_and_offers_nothing() {
    let mut crew = Crew::aboard();
    crew.flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
    crew.pass(0.2);
    crew.at_navigator();
    assert_eq!(crew.lettered("The GPS navigator is not working"), 1);
    assert!(!crew.offers(adds));
    crew.key(Key::Menu);
    assert!(!crew.offers(|act| matches!(act, Act::SendClose(Command::Navigator(_)))));
}

#[test]
fn a_plan_that_comes_in_asks_on_the_display_that_steers() {
    let table = [
        (Answer::Ignore, 0, "VPBRG KTST"),
        (Answer::Store, 1, "VPBRG KTST"),
        (Answer::Activate, 0, "KTST VPBRG"),
    ];
    for (answer, stored, active) in table {
        let mut crew = Crew::aboard();
        crew.on_own_plan();
        crew.flier.send(Command::Plan(sent()));
        crew.look();
        let window = Popup::Plan(PlanWindow::Received(Worked::Active));
        assert_eq!(crew.top(), Some(&window));
        assert_eq!(crew.lettered("Flight Plan Received"), 1);
        assert_eq!(crew.lettered("TABLET"), 1);
        // It cannot be put away without an answer.
        crew.key(Key::Back);
        assert_eq!(crew.top(), Some(&window));
        let act = own(PlanCommand::Answer(answer));
        crew.tap_on(|other| matches!(other, Act::All(acts) if acts.contains(&act)));
        assert_eq!(crew.top(), None);
        let fms = &crew.flier.suite.fms;
        assert_eq!(
            (fms.stored.len(), idents(&fms.plan)),
            (stored, active.to_owned())
        );
    }
}

#[test]
fn a_plan_for_the_navigator_waits_in_its_messages() {
    let mut crew = Crew::aboard();
    crew.flier.send(Command::Plan(sent()));
    crew.pass(0.2);
    // The display is not in the way: the navigator has a message.
    assert_eq!(crew.top(), None);
    crew.at_navigator();
    let window = Popup::Plan(PlanWindow::Received(Worked::Navigator));
    crew.tap_on(|act| matches!(act, Act::All(acts) if acts.contains(&Act::Open(window.clone()))));
    assert!(!crew.flier.suite.fms.navigator.unread);
    let act = theirs(PlanCommand::Answer(Answer::Activate));
    crew.tap_on(|other| matches!(other, Act::All(acts) if acts.contains(&act)));
    assert_eq!(planned(&crew), "KTST VPBRG");
    assert_eq!(crew.top(), Some(&NAVIGATOR));
    assert_eq!(crew.lettered("Flight Plan Received"), 0);
}

#[test]
fn plans_are_shared_when_the_switch_says_so_and_sent_when_the_pilot_does() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    crew.open(Popup::Setup(Setup::Navigation));
    assert_eq!(crew.lettered("External FPL Crossfill"), 1);
    crew.tap(&own(PlanCommand::Crossfill(false)));
    crew.unit.state.popups.clear();
    crew.unit.state.show(Page::Plan);
    crew.look();
    let add = |crew: &mut Crew, ident: &str| {
        crew.reach(adds);
        crew.tap_on(adds);
        crew.enter(ident);
    };
    add(&mut crew, "KIVY");
    assert_eq!(planned(&crew), "VPBRG KTST");
    crew.key(Key::Menu);
    crew.tap(&Act::SendClose(Command::Plan(PlanCommand::Send)));
    assert_eq!(planned(&crew), "VPBRG KTST KIVY");
    crew.open(Popup::Setup(Setup::Navigation));
    crew.tap(&own(PlanCommand::Crossfill(true)));
    crew.unit.state.popups.clear();
    crew.look();
    add(&mut crew, "KELM");
    assert_eq!(planned(&crew), "VPBRG KTST KIVY KELM");
}

#[test]
fn the_scale_is_the_pilots_with_the_displays_own_receiver_only() {
    let mut crew = Crew::aboard();
    let picks = |act: &Act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "CDI Scale");
    crew.open(Popup::Setup(Setup::Pfd));
    assert_eq!(crew.lettered("CDI Scale"), 1);
    assert!(!crew.offers(picks));
    crew.unit.state.popups.clear();
    crew.on_own_plan();
    crew.open(Popup::Setup(Setup::Pfd));
    crew.tap_on(picks);
    crew.choose("5.00nm");
    let fms = &crew.flier.suite.fms;
    assert_eq!(fms.scale, CdiScale::Fixed(FlightPhase::Enroute));
    assert_eq!(fms.guidance.unwrap().full_scale_nm, 5.0);
}

#[test]
fn the_navigators_crew_sets_its_widest_scale_in_the_menu_of_the_unit() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Plan(PlanWindow::Navigator));
    assert_eq!(crew.lettered("1.0 NM"), 0);
    crew.open(Popup::WindowMenu);
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "CDI Scale"));
    crew.choose("1.0 NM");
    let fms = &crew.flier.suite.fms;
    assert_eq!(fms.navigator.widest, WidestScale::Terminal);
    assert!(fms.guidance.unwrap().full_scale_nm <= 1.0);
    // The scale of the display's own receiver is another.
    assert_eq!(fms.scale, CdiScale::Auto);
    crew.unit.state.popups.clear();
    crew.open(Popup::Plan(PlanWindow::Navigator));
    assert_eq!(crew.lettered("1.0 NM"), 1);
}

#[test]
fn a_stored_plan_is_activated_for_the_display_alone() {
    let mut crew = Crew::aboard();
    let save = PlanCommand::Stored(StoredCommand::Save(None));
    crew.flier.send(Command::Plan(save));
    let activates = |act: &Act| format!("{act:?}").contains("Activate(0)");
    let open = |crew: &mut Crew| {
        crew.unit.state.popups.clear();
        crew.open(Popup::Tool(Tool::StoredPlans));
        crew.tap(&Act::Open(Popup::Plan(PlanWindow::Options(0))));
    };
    open(&mut crew);
    assert_eq!(crew.lettered("Set FPL Source to Internal"), 1);
    assert!(!crew.offers(activates));
    let source = PlanCommand::Source(PlanSource::Internal);
    crew.flier.send(Command::Plan(source));
    open(&mut crew);
    assert!(crew.offers(activates));
}

#[test]
fn a_point_of_an_approach_says_what_it_is() {
    let mut crew = loaded();
    let named = |crew: &Crew| {
        let words = super::ink::Ink::of(crew.frame()).words;
        ["IA", "FA", "MA", "MH"].map(|role| {
            let own = |word: &&super::ink::Word| word.text.trim() == role;
            words.iter().filter(own).count()
        })
    };
    let shown = named(&crew);
    assert_eq!(shown, [1, 1, 1, 1]);
    // The page beside it says the same.
    crew.unit.state.popups.clear();
    crew.unit.state.show(Page::Plan);
    crew.look();
    let mut seen = [0; 4];
    for row in 0..crew.flier.suite.fms.navigator.flown.plan.legs.len() {
        crew.reach(|act| *act == Act::Open(Popup::Plan(PlanWindow::Point(row))));
        let shown = named(&crew);
        seen = std::array::from_fn(|role| seen[role].max(shown[role]));
    }
    assert_eq!(seen, [1, 1, 1, 1]);
}

#[test]
fn what_stood_open_for_the_displays_plan_does_not_reach_the_navigators() {
    let why = "Set FPL Source to Internal";
    let mut crew = Crew::aboard();
    crew.flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
    crew.pass(0.2);
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap_on(adds);
    // The navigator is back, and leads again, while the pilot looks for the name.
    crew.flier.navigator = |_| {};
    crew.pass(8.0);
    assert_eq!(crew.flier.suite.fms.source, PlanSource::Navigator);
    crew.enter("KIVY");
    assert_eq!(crew.unit.state.refused, Some(why));
    assert_eq!(crew.lettered(why), 1);
    assert_eq!(planned(&crew), "VPBRG KTST");
    // The entry waits, and is taken once the display steers itself.
    crew.flier
        .send(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
    crew.look();
    crew.tap(&Act::Key(crate::unit::act::KeyCap::Enter));
    assert_eq!(idents(&crew.flier.suite.fms.plan), "VPBRG KTST KIVY");
}
