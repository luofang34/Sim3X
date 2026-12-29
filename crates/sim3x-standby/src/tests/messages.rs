//! What it has to say: sec. 1.6.

use std::vec::Vec;

use super::*;
use crate::Message::{ExternalPowerLost, LowBattery, NoNavigator};
use crate::{MenuItem, Message, Window};

/// One with a line from the navigator, which is alive.
fn wired() -> Bench {
    let mut bench = Bench::on(true);
    bench.unit.setup.hears_navigator = true;
    bench.inputs.hears_navigator = true;
    bench.wait(1.0);
    bench
}

fn messages(bench: &Bench) -> Vec<Message> {
    bench.view().messages.into_iter().flatten().collect()
}

/// Whether the sign is seen, and whether it is seen all the time.
fn sign(bench: &mut Bench) -> [bool; 2] {
    let seen: Vec<bool> = (0..20)
        .map(|_| {
            bench.wait(STEP_S);
            bench.view().message_is_lit
        })
        .collect();
    [seen.contains(&true), !seen.contains(&false)]
}

/// Table 1-2.
#[test]
fn each_message_stands_for_as_long_as_its_cause() {
    let mut bench = wired();
    assert_eq!(messages(&bench), []);
    assert_eq!(sign(&mut bench), [false; 2]);
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    assert_eq!(messages(&bench), [ExternalPowerLost]);
    bench.inputs.hears_navigator = false;
    bench.unit.step(&bench.inputs, 0.9 * limits().lasts_s);
    assert_eq!(
        messages(&bench),
        [ExternalPowerLost, LowBattery, NoNavigator]
    );
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
    assert_eq!(messages(&bench), [LowBattery, NoNavigator]);
    bench.unit.setup.hears_navigator = false;
    bench.wait(STEP_S);
    assert_eq!(messages(&bench), [LowBattery], "it has no such line");
}

/// The sign flashes until the crew has seen the list, and stays while there is a message.
#[test]
fn the_menu_leads_to_the_list_which_stills_the_sign() {
    let mut bench = wired();
    bench.push();
    bench.turn(1);
    assert_eq!(bench.view().window, Some(Window::Menu(MenuItem::Heading)));
    bench.turn(-1);
    bench.push();
    bench.inputs.is_fed = false;
    assert_eq!(sign(&mut bench), [true, false]);
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Menu(MenuItem::Message)));
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Messages));
    assert_eq!(sign(&mut bench), [true; 2]);
    bench.push();
    assert_eq!(bench.view().window, None);
    assert_eq!(sign(&mut bench), [true; 2]);
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Menu(MenuItem::Back)));
    bench.turn(1);
    assert_eq!(bench.view().window, Some(Window::Menu(MenuItem::Message)));
    // One more flashes again.
    bench.inputs.hears_navigator = false;
    assert_eq!(sign(&mut bench), [true, false]);
}

#[test]
fn with_the_last_message_its_list_and_its_place_in_the_menu_go() {
    let mut bench = wired();
    bench.inputs.hears_navigator = false;
    bench.wait(STEP_S);
    bench.push();
    let mut listed = bench;
    listed.push();
    for bench in [&mut bench, &mut listed] {
        bench.inputs.hears_navigator = true;
        bench.wait(STEP_S);
    }
    assert_eq!(bench.view().window, Some(Window::Menu(MenuItem::Back)));
    assert_eq!(listed.view().window, None);
}
