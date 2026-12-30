//! A key that is refused changes nothing but what the unit says of it.

use sim3x_navigator::{Action, FlyKey, HomeKey, ProcedureTouch, Screen, Touch};

use super::bench::Bench;
use super::planning::press;
use super::procedures::loaded;
use super::walk::{pages, pages_from, touches};

/// One that has asked for something which nobody has taken yet, so that it can ask for nothing
/// else.
fn asking_in_vain() -> Bench {
    let mut bench = loaded();
    bench.is_heard = false;
    let approach = ProcedureTouch::Fly(FlyKey::Approach);
    press(&mut bench, Touch::Procedures(approach));
    press(&mut bench, Touch::Back);
    bench
}

#[test]
fn a_touch_that_is_refused_leaves_its_page() {
    let mut in_vain = asking_in_vain();
    let again = Touch::Home(HomeKey::Procedures);
    press(&mut in_vain, again);
    let approach = Touch::Procedures(ProcedureTouch::Fly(FlyKey::Approach));
    let done = in_vain.clone().unit.act(Action::Touch(approach));
    assert!(done.is_err(), "the test asks nothing in vain");

    let mut faults = Vec::new();
    let mut refused = 0;
    let walked = pages_from([in_vain]);
    assert!(walked.len() > 75, "only {} pages", walked.len());
    for (name, bench) in pages().into_iter().chain(walked) {
        let Some(Screen::Page(before)) = bench.unit.screen() else {
            continue;
        };
        for (touch, _) in touches(&bench) {
            let mut after = bench.clone();
            if after.unit.act(Action::Touch(touch)).is_ok() {
                continue;
            }
            refused += 1;
            if after.page() != before.page {
                faults.push(format!("{name}: {touch:?}"));
            }
        }
    }
    assert!(refused > 10, "only {refused} were refused");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
