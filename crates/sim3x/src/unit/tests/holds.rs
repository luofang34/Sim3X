//! User-defined holding-pattern editor UI on the touchscreen display.

use sim3x_avionics::aircraft::OwnProcedures;
use sim3x_avionics::command::Command;
use sim3x_avionics::legs::{Length, Path, Side};
use sim3x_avionics::suite::fms::{LegKind, PlanCommand, PlanEdit};

use super::crew::Crew;
use crate::unit::Key;
use crate::unit::act::{Act, HoldAct, NumberFor, Page, PlanWindow, Popup};
use crate::unit::state::{HoldLegs, HoldTarget, HoldWay, parse_hhmm, parse_mmss};

/// A crew whose display owns procedures so holds can be created on the internal flight plan.
fn own_hold_crew() -> Crew {
    let mut crew = super::fitted::aboard(|aircraft| {
        aircraft.navigators.own_procedures = OwnProcedures::All;
    });
    crew.flier.suite.sensed.utc_s = Some(1_766_566_860.0);
    crew.on_own_plan();
    crew
}

#[test]
fn hold_from_fpl_leg_configures_and_loads() {
    let mut crew = own_hold_crew();
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    crew.tap(&Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(1))));
    assert_eq!(crew.top(), Some(&Popup::Plan(PlanWindow::Hold)));
    assert_eq!(crew.lettered("Hold at KTST"), 1);

    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldCourse)));
    crew.enter("270");
    crew.tap(&Act::Hold(HoldAct::ToggleWay));
    crew.tap(&Act::Hold(HoldAct::ToggleTurn));
    crew.tap(&Act::Hold(HoldAct::ToggleLegs));
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldDistance)));
    crew.enter("4.5");
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldEfc)));
    crew.enter("1430");
    crew.look();

    let draft = crew.unit.state.hold.as_ref().unwrap();
    assert_eq!(draft.way, HoldWay::Outbound);
    assert_eq!(draft.turn, Side::Left);
    assert_eq!(draft.legs, HoldLegs::Distance);
    assert!((draft.leg_nm - 4.5).abs() < 1e-6);
    assert_eq!(draft.format_efc(), "14:30 UTC");
    assert!((draft.inbound_deg() - 90.0).abs() < 1e-6);
    assert_eq!(draft.side(), "W");
    assert_eq!(crew.lettered("Hold W of KTST"), 1);

    crew.tap(&Act::Hold(HoldAct::Load));
    assert_eq!(crew.top(), None);
    let hold_leg = crew
        .flier
        .suite
        .fms
        .plan
        .legs
        .iter()
        .find(|leg| leg.is_crew_hold())
        .unwrap();
    assert_eq!(hold_leg.ident(), "KTST");
    assert!(hold_leg.cleared_s().is_some());
    assert!(matches!(
        hold_leg.leg().path(),
        Path::Hold {
            turn: Side::Left,
            length: Length::Distance(nm),
            ..
        } if (*nm - 4.5).abs() < 1e-6
    ));
}

#[test]
fn existing_crew_hold_prefills_reloads_and_removes() {
    let mut crew = own_hold_crew();
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    crew.tap(&Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(1))));
    crew.tap(&Act::Hold(HoldAct::ToggleTurn));
    crew.tap(&Act::Hold(HoldAct::ToggleLegs));
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldDistance)));
    crew.enter("4.5");
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldEfc)));
    crew.enter("1430");
    crew.tap(&Act::Hold(HoldAct::Load));

    let legs = &crew.flier.suite.fms.plan.legs;
    let hold_idx = legs.iter().position(|leg| leg.is_crew_hold()).unwrap();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(hold_idx))));
    assert!(crew.offers(|act| matches!(act, Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(_))))));
    crew.tap(&Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(hold_idx))));
    let reloaded = crew.unit.state.hold.as_ref().unwrap();
    assert_eq!(reloaded.turn, Side::Left);
    assert_eq!(reloaded.legs, HoldLegs::Distance);
    assert!((reloaded.leg_nm - 4.5).abs() < 1e-6);
    assert_eq!(reloaded.efc_min, Some(14 * 60 + 30));

    crew.tap(&Act::Hold(HoldAct::ToggleLegs));
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldTime)));
    crew.enter("130");
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldEfc)));
    crew.tap(&Act::Hold(HoldAct::SetEfc(None)));
    crew.tap(&Act::Hold(HoldAct::Load));
    let hold_leg = crew
        .flier
        .suite
        .fms
        .plan
        .legs
        .iter()
        .find(|leg| leg.is_crew_hold())
        .unwrap();
    assert!(hold_leg.cleared_s().is_none());
    assert!(matches!(
        hold_leg.leg().path(),
        Path::Hold {
            length: Length::Time(s),
            ..
        } if (*s - 90.0).abs() < 1e-6
    ));

    let hold_idx = crew
        .flier
        .suite
        .fms
        .plan
        .legs
        .iter()
        .position(|leg| leg.is_crew_hold())
        .unwrap();
    crew.flier
        .send(Command::Plan(PlanCommand::Edit(PlanEdit::Remove(hold_idx))));
    assert!(
        crew.flier
            .suite
            .fms
            .plan
            .legs
            .iter()
            .all(|leg| !leg.is_crew_hold())
    );
}

#[test]
fn hold_at_ppos_opens_from_plan_menu_and_exits_with_cancel_direct() {
    let mut crew = own_hold_crew();
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.key(Key::Menu);
    assert_eq!(crew.lettered("Hold at PPOS"), 1);
    crew.tap_on(|act| {
        matches!(
            act,
            Act::All(acts)
                if acts.last() == Some(&Act::Hold(HoldAct::Open(HoldTarget::PresentPosition)))
        )
    });
    assert_eq!(crew.top(), Some(&Popup::Plan(PlanWindow::Hold)));
    assert_eq!(crew.lettered("Hold at PPOS"), 1);
    crew.tap(&Act::Hold(HoldAct::Load));
    assert_eq!(crew.top(), None);

    let leg = crew.flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.kind, LegKind::DirectTo);
    assert_eq!(leg.to.ident(), "P.POS");
    assert!(
        crew.flier.suite.fms.has_pending_hold()
            || crew.flier.suite.fms.is_holding()
            || leg.to.is_hold()
    );

    // Plan menu offers Exit Hold and returns to the active flight plan.
    crew.key(Key::Menu);
    assert_eq!(crew.lettered("Exit Hold"), 1);
    crew.tap_on(|act| *act == Act::SendClose(Command::Plan(PlanCommand::CancelDirect)));
    assert_ne!(
        crew.flier.suite.fms.leg.as_ref().map(|leg| leg.kind),
        Some(LegKind::DirectTo)
    );
}

#[test]
fn direct_to_hold_opens_from_direct_popup_and_activates() {
    let mut crew = own_hold_crew();
    let ktst = crew.flier.suite.fms.plan.legs[1].point().unwrap().clone();
    crew.unit.state.direct = Some(ktst.clone());
    crew.open(Popup::Direct);
    assert!(crew.offers(|act| matches!(act, Act::Hold(HoldAct::Open(HoldTarget::Direct(_))))));
    crew.tap(&Act::Hold(HoldAct::Open(HoldTarget::Direct(Box::new(
        ktst,
    )))));
    assert_eq!(crew.top(), Some(&Popup::Plan(PlanWindow::Hold)));
    crew.tap(&Act::Hold(HoldAct::ToggleTurn));
    crew.tap(&Act::Hold(HoldAct::Load));
    let hold_leg = crew
        .flier
        .suite
        .fms
        .plan
        .legs
        .iter()
        .find(|leg| leg.is_crew_hold())
        .unwrap();
    assert!(matches!(
        hold_leg.leg().path(),
        Path::Hold {
            turn: Side::Left,
            ..
        }
    ));
}

#[test]
fn hold_editor_validates_inputs_and_respects_navigator_ownership() {
    assert_eq!(parse_mmss("130"), Ok(90));
    assert!(parse_mmss("0").is_err());
    assert!(parse_mmss("0000").is_err());
    assert!(parse_mmss("160").is_err());
    assert_eq!(parse_hhmm(""), Ok(None));
    assert_eq!(parse_hhmm("1430"), Ok(Some(14 * 60 + 30)));
    assert!(parse_hhmm("2400").is_err());
    assert!(parse_hhmm("1260").is_err());

    let mut crew = own_hold_crew();
    crew.flier.suite.sensed.utc_s = None;
    crew.unit.state.show(Page::Plan);
    crew.look();
    crew.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    crew.tap(&Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(1))));
    crew.tap(&Act::Hold(HoldAct::Edit(NumberFor::HoldEfc)));
    crew.enter("1430");
    let mut no_utc = crew.flier.suite.clone();
    no_utc.sensed.utc_s = None;
    let mut out = Vec::new();
    crew.unit.act(
        Act::Hold(HoldAct::Load),
        &no_utc,
        &crew.flier.world,
        &mut out,
    );
    assert!(out.is_empty());
    assert_eq!(crew.unit.state.refused, Some("No GPS time for EFC"));

    // External navigator owns the plan: active plan popup refuses, navigator popup allows.
    let mut external = Crew::aboard();
    external.unit.state.show(Page::Plan);
    external.look();
    external.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    assert!(
        !external.offers(|act| matches!(act, Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(_)))))
    );
    external.at_navigator();
    external.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    assert!(external.offers(|act| matches!(act, Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(_))))));

    // Internal GPS without OwnProcedures::All disables Hold cleanly.
    let mut internal_no_proc = Crew::aboard();
    internal_no_proc.on_own_plan();
    internal_no_proc.unit.state.show(Page::Plan);
    internal_no_proc.look();
    internal_no_proc.tap(&Act::Open(Popup::Plan(PlanWindow::Point(1))));
    assert!(
        !internal_no_proc
            .offers(|act| matches!(act, Act::Hold(HoldAct::Open(HoldTarget::PlanLeg(_)))))
    );
}
