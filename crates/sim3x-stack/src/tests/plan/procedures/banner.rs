//! The rows over the legs of the procedures (190-01004-03 Rev. P, fig. 6-7, 6-14 and 6-22).

use sim3x_navigator::{Head, HeadLine, Key};

use super::routes::along;
use super::*;

impl Planning {
    fn load(&mut self, kind: ProcedureKind) {
        self.overview_again();
        self.procedure(ProcedureTouch::Kind(kind));
        if kind != ProcedureKind::Departure {
            self.select(SelectionKey::Procedure);
        }
        self.procedure(ProcedureTouch::Choose(0));
        if kind == ProcedureKind::Departure {
            self.procedure(ProcedureTouch::Choose(0));
        }
        self.select(SelectionKey::Load);
    }

    /// Opens the options of the procedure of `kind` in the list of the plan.
    fn open_banner(&mut self, kind: ProcedureKind) {
        let is_it = |line: &Option<PlanLine>| {
            matches!(line, Some(PlanLine::Head(HeadLine { head: Head::Procedure(of, _), .. }))
                if *of == kind)
        };
        for _ in 0..3 {
            self.touch(Touch::Drag(-20));
        }
        while !self.list().lines.iter().any(is_it) {
            self.touch(Touch::Down);
        }
        let nth = self.list().lines.iter().position(is_it);
        self.plan(PlanTouch::Point(nth.unwrap()));
    }
}

/// From field to field with all three kinds of procedures.
fn there_and_back() -> Planning {
    let mut planning = along(&["KTST", "BRAVO", "KTST"]);
    for kind in ProcedureKind::ALL {
        planning.load(kind);
    }
    planning
}

#[test]
fn every_procedure_has_a_row_before_its_first_leg() {
    let mut planning = there_and_back();
    let rows = [
        "KTST",
        "Departure",
        "EAST",
        "COAST",
        "BRAVO",
        "Arrival",
        "COAST",
        "NEAR",
        "Approach",
        "INTER",
    ];
    assert_eq!(planning.whole()[..rows.len()], rows);
    let told = planning.bench.told.navigator.plan.unwrap();
    let line = |row: usize| told.rows[row].unwrap().place;
    assert_eq!([1, 5, 8].map(line), [2, 6, 9].map(line));
    // The page for a direct course has the points alone.
    let unit = planning.bench.stack.navigator_mut().unwrap();
    unit.act(Work::Down(Key::DirectTo)).unwrap();
    unit.act(Work::Up(Key::DirectTo)).unwrap();
    planning.step();
    planning.step();
    let told = planning.bench.told.navigator.plan.unwrap();
    assert_eq!(told.lines, told.count);
}

#[test]
fn a_procedure_is_taken_out_from_its_row() {
    for kind in ProcedureKind::ALL {
        let mut planning = there_and_back();
        planning.open_banner(kind);
        planning.procedure(ProcedureTouch::Option(OptionKey::Remove));
        planning.procedure(ProcedureTouch::Accept);
        let rows = planning.whole();
        for other in ProcedureKind::ALL {
            let is_there = rows.iter().any(|row| row == other.as_str());
            assert_eq!(is_there, other != kind, "{rows:?}");
        }
    }
}

/// Of an approach that is left a missed approach that is flown stays before the next one, and
/// belongs to none.
#[test]
fn the_row_of_another_approach_stands_behind_the_missed_approach_that_is_flown() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(None);
    planning.select(SelectionKey::LoadAndActivate);
    planning.open_banner(ProcedureKind::Approach);
    planning.procedure(ProcedureTouch::Option(OptionKey::Fly(FlyKey::Missed)));
    planning.fly_until(|planning| planning.flies_to() == "MISSD");
    planning.open_banner(ProcedureKind::Approach);
    planning.procedure(ProcedureTouch::Option(OptionKey::Select));
    planning.select(SelectionKey::Procedure);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Load);
    let rows = planning.whole();
    let at = |name: &str| rows.iter().position(|row| row == name).unwrap();
    assert!(at("MISSD") < at("Approach"), "{rows:?}");
    assert!(at("Approach") < at("FINAL"), "{rows:?}");
}

#[test]
fn a_point_along_the_way_to_a_procedure_and_along_it_stands_below_its_row() {
    let mut planning = there_and_back();
    for edit in [PlanEdit::AlongTrack(5, -3), PlanEdit::AlongTrack(4, -2)] {
        planning.display(PlanCommand::Edit(edit)).unwrap();
    }
    planning.step();
    let rows = planning.whole();
    let begin = rows.iter().position(|row| row == "Arrival").unwrap();
    let arrival = [
        "Arrival", "COAST -2", "COAST", "NEAR -3", "NEAR", "Approach",
    ];
    assert_eq!(rows[begin..begin + arrival.len()], arrival);
}
