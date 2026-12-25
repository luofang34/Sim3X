//! The link to the devices of the crew.

use std::string::{String, ToString};
use std::vec::Vec;

use crate::command::{Command, RadioCommand};
use crate::demo::Flier;
use crate::refusal::{LinkRefusal, Refusal};
use crate::suite::Suite;
use crate::suite::radios::{DEVICE_NAME, DeviceLink, LinkCommand, LinkStage, Wireless};

const TABLET: &str = "Tablet";

fn link(flier: &Flier) -> &Wireless {
    &flier.suite.radios.wireless
}

fn ask(flier: &mut Flier, command: LinkCommand) -> Result<(), Refusal> {
    flier.ask(Command::Radio(RadioCommand::Link(command)))
}

fn found(flier: &Flier) -> Vec<&str> {
    link(flier).found.iter().map(String::as_str).collect()
}

/// Every paired device and how it stands.
fn paired(flier: &Flier) -> Vec<(&str, DeviceLink)> {
    let paired = link(flier).paired.iter();
    paired.map(|one| (one.name.as_str(), one.link)).collect()
}

/// An aircraft with a tablet and a telephone aboard, their links on.
fn aboard() -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| sensed.devices = [TABLET, "Telephone"].map(String::from).to_vec();
    flier.fly(0.1);
    flier
}

/// The same with the tablet paired.
fn with_tablet() -> Flier {
    let mut flier = aboard();
    ask(&mut flier, LinkCommand::Switch(true)).unwrap();
    flier.fly(0.1);
    ask(&mut flier, LinkCommand::Pair(TABLET.into())).unwrap();
    ask(&mut flier, LinkCommand::Confirm(true)).unwrap();
    flier
}

#[test]
fn a_device_is_found_and_paired_when_the_crew_confirms_its_key() {
    let mut flier = aboard();
    assert!(!link(&flier).on && found(&flier).is_empty());
    let refused = ask(&mut flier, LinkCommand::Search);
    assert_eq!(refused, Err(Refusal::Link(LinkRefusal::Off)));
    ask(&mut flier, LinkCommand::Switch(true)).unwrap();
    assert!(matches!(link(&flier).stage, LinkStage::Searching { .. }));
    flier.fly(0.1);
    assert_eq!(found(&flier), [TABLET, "Telephone"]);
    flier.fly(12.0);
    assert_eq!(link(&flier).stage, LinkStage::Idle);

    let mut keys = Vec::new();
    for answer in [false, true] {
        ask(&mut flier, LinkCommand::Pair(TABLET.into())).unwrap();
        let LinkStage::Asking { device, passkey } = link(&flier).stage.clone() else {
            panic!("the key has to be confirmed");
        };
        assert!(device == TABLET && passkey < 1_000_000);
        keys.push(passkey);
        assert!(paired(&flier).is_empty());
        ask(&mut flier, LinkCommand::Confirm(answer)).unwrap();
        flier.fly(1.0);
    }
    assert_ne!(keys[0], keys[1], "every key is new");
    assert_eq!(paired(&flier), [(TABLET, DeviceLink::Connected)]);
    assert!(link(&flier).is_connected(TABLET));
    assert_eq!(found(&flier), ["Telephone"]);
    let nothing = ask(&mut flier, LinkCommand::Confirm(true));
    assert_eq!(nothing, Err(Refusal::NoSuchItem));
}

#[test]
fn the_question_goes_when_the_device_does() {
    let mut flier = aboard();
    ask(&mut flier, LinkCommand::Switch(true)).unwrap();
    ask(&mut flier, LinkCommand::Pair(TABLET.into())).unwrap();
    flier.fault = |_| {};
    flier.fly(0.1);
    assert_eq!(link(&flier).stage, LinkStage::Idle);
    let gone = ask(&mut flier, LinkCommand::Pair(TABLET.into()));
    assert_eq!(gone, Err(Refusal::Link(LinkRefusal::NotNear)));
}

#[test]
fn a_paired_device_connects_by_itself_unless_it_is_not_to() {
    let near = aboard().fault;
    let mut flier = with_tablet();
    let now = |flier: &Flier| paired(flier)[0].1;
    for (reconnects, after) in [(true, DeviceLink::Connected), (false, DeviceLink::Apart)] {
        ask(&mut flier, LinkCommand::Connect(TABLET.into())).unwrap();
        let name = TABLET.to_string();
        ask(&mut flier, LinkCommand::Reconnect(name, reconnects)).unwrap();
        flier.fault = |_| {};
        flier.fly(0.1);
        assert_eq!(now(&flier), DeviceLink::Apart, "it is out of reach");
        flier.fault = near;
        flier.fly(0.1);
        assert_eq!(now(&flier), after);
    }
    // What the crew disconnects stays so while it is near.
    let name = TABLET.to_string();
    ask(&mut flier, LinkCommand::Reconnect(name, true)).unwrap();
    flier.fly(0.1);
    ask(&mut flier, LinkCommand::Disconnect(TABLET.into())).unwrap();
    flier.fly(5.0);
    assert_eq!(now(&flier), DeviceLink::Released);
    ask(&mut flier, LinkCommand::Connect(TABLET.into())).unwrap();
    assert_eq!(now(&flier), DeviceLink::Connected);
    ask(&mut flier, LinkCommand::Switch(false)).unwrap();
    flier.fly(1.0);
    assert_eq!(now(&flier), DeviceLink::Apart);
    ask(&mut flier, LinkCommand::Forget(TABLET.into())).unwrap();
    assert!(paired(&flier).is_empty());
}

#[test]
fn two_devices_are_connected_at_a_time() {
    let mut flier = with_tablet();
    flier.fault = |sensed| {
        sensed.devices = [TABLET, "Telephone", "Watch"].map(String::from).to_vec();
    };
    flier.fly(0.1);
    for device in ["Telephone", "Watch"] {
        ask(&mut flier, LinkCommand::Pair(device.into())).unwrap();
        ask(&mut flier, LinkCommand::Confirm(true)).unwrap();
        flier.fly(0.1);
    }
    let stand: Vec<DeviceLink> = paired(&flier).iter().map(|(_, link)| *link).collect();
    let [connected, apart] = [DeviceLink::Connected, DeviceLink::Apart];
    assert_eq!(stand, [connected, connected, apart]);
    let third = ask(&mut flier, LinkCommand::Connect("Watch".into()));
    assert_eq!(third, Err(Refusal::Link(LinkRefusal::Full)));
    ask(&mut flier, LinkCommand::Disconnect(TABLET.into())).unwrap();
    ask(&mut flier, LinkCommand::Connect("Watch".into())).unwrap();
    assert!(link(&flier).is_connected("Watch"));
}

#[test]
fn the_display_has_a_name_and_goes_back_to_its_first() {
    let mut flier = with_tablet();
    for wrong in ["", "  ", "a\nb", &"n".repeat(DEVICE_NAME + 1)] {
        let refused = ask(&mut flier, LinkCommand::Rename(wrong.into()));
        assert_eq!(refused, Err(Refusal::ValueOutOfRange), "{wrong:?}");
    }
    ask(&mut flier, LinkCommand::Rename("Left Seat".into())).unwrap();
    assert_eq!(link(&flier).name, "Left Seat");

    // It knows its name and its devices when power is applied again, and finds them.
    let memory = flier.suite.memory();
    flier.suite = Suite::remembering(flier.suite.aircraft.clone(), memory);
    assert_eq!(paired(&flier), [(TABLET, DeviceLink::Apart)]);
    flier.fly(0.1);
    assert!(link(&flier).name == "Left Seat" && link(&flier).is_connected(TABLET));

    ask(&mut flier, LinkCommand::RestoreDefault).unwrap();
    flier.fly(0.1);
    assert!(!link(&flier).on && paired(&flier).is_empty());
    assert_eq!(link(&flier).name, "PFD1");
}
