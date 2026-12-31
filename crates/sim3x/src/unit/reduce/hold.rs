//! Handling Hold editor actions in the display unit reducer.

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::legs::Side;
use sim3x_avionics::navdata::{Ident, NavPoint, PointKind};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};

use super::super::act::{Entry, HoldAct, NumberFor, Pad, PlanWindow, Popup};
use super::super::state::{HoldDraft, HoldLegs, HoldTarget, HoldWay};
use super::DisplayUnit;

impl DisplayUnit {
    /// Applies `act` to the hold editor draft or emits a hold command into `out`.
    pub(super) fn hold_act(&mut self, act: HoldAct, suite: &Suite, out: &mut Vec<Command>) {
        match act {
            HoldAct::Open(target) => self.open_hold(target, suite),
            HoldAct::Edit(number) => self.edit_hold_number(number, suite),
            HoldAct::ToggleWay => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.way = match draft.way {
                        HoldWay::Inbound => HoldWay::Outbound,
                        HoldWay::Outbound => HoldWay::Inbound,
                    };
                }
            }
            HoldAct::ToggleTurn => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.turn = match draft.turn {
                        Side::Right => Side::Left,
                        Side::Left => Side::Right,
                    };
                }
            }
            HoldAct::ToggleLegs => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.legs = match draft.legs {
                        HoldLegs::Time => HoldLegs::Distance,
                        HoldLegs::Distance => HoldLegs::Time,
                    };
                }
            }
            HoldAct::SetCourse(deg) => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.course_deg = sim3x_avionics::earth::wrap_360(deg);
                }
                self.state.close();
            }
            HoldAct::SetTime(leg_s) => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.leg_s = leg_s;
                }
                self.state.close();
            }
            HoldAct::SetDistance(leg_nm) => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.leg_nm = leg_nm;
                }
                self.state.close();
            }
            HoldAct::SetEfc(efc_min) => {
                if let Some(draft) = self.state.hold.as_mut() {
                    draft.efc_min = efc_min;
                }
                self.state.close();
            }
            HoldAct::Load => self.load_hold(suite, out),
        }
    }

    fn open_hold(&mut self, target: HoldTarget, suite: &Suite) {
        let worked = self.state.worked_on();
        let draft = match target {
            HoldTarget::PlanLeg(index) => HoldDraft::for_plan_leg(suite, worked, index),
            HoldTarget::Direct(point) => Some(HoldDraft::for_direct(suite, *point)),
            HoldTarget::PresentPosition => Some(HoldDraft::for_present_position(suite)),
        };
        let Some(draft) = draft else {
            self.state.refused = Some("No such waypoint");
            return;
        };
        self.state.hold = Some(draft);
        self.state.open(Popup::Plan(PlanWindow::Hold));
    }

    fn edit_hold_number(&mut self, number: NumberFor, suite: &Suite) {
        let Some(draft) = self.state.hold.as_ref() else {
            return;
        };
        let typed = match number {
            NumberFor::HoldCourse => format!("{:03.0}", draft.course_deg.round() % 360.0),
            NumberFor::HoldTime => draft.prefill_time(),
            NumberFor::HoldDistance => format!("{:.1}", draft.leg_nm),
            NumberFor::HoldEfc => draft.prefill_efc(),
            _ => String::new(),
        };
        let worked = self.state.worked_on();
        let mut pad = Pad::new(Entry::Number(number), suite, worked);
        pad.cursor = typed.chars().count();
        pad.typed = typed;
        pad.fresh = true;
        self.state.open(Popup::Pad(pad));
    }

    fn load_hold(&mut self, suite: &Suite, out: &mut Vec<Command>) {
        let Some(draft) = self.state.hold.clone() else {
            return;
        };
        let hold = match draft.to_crew_hold(suite.sensed.utc_s) {
            Ok(hold) => hold,
            Err(why) => {
                self.state.refused = Some(why);
                return;
            }
        };
        let worked = self.state.worked_on();
        let command = match draft.target {
            HoldTarget::PlanLeg(index) => worked.edit(PlanEdit::Hold(index, hold)),
            HoldTarget::Direct(point) => {
                worked.command(PlanCommand::DirectToHold(point, None, hold))
            }
            HoldTarget::PresentPosition => {
                let Some(fix) = suite.sensed.gps else {
                    self.state.refused = Some("No position");
                    return;
                };
                let Ok(ident) = Ident::new("P.POS") else {
                    self.state.refused = Some("Invalid waypoint");
                    return;
                };
                let point = NavPoint::new(ident, PointKind::User, fix.at);
                worked.command(PlanCommand::DirectToHold(Box::new(point), None, hold))
            }
        };
        out.push(command);
        self.state.hold = None;
        self.state.back_to_plan();
    }
}
