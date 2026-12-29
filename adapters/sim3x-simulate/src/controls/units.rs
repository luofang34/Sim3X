//! The knobs and keys of the units beside the display. They are wired to their units and past the
//! display: what a hand does there is done while the display is dark.

use sim_avionics_bay::{PanelControl, Signal, StepsTurned, Wanted};
use sim3x_lines::{Refused, TransponderMode};
use sim3x_navigator::{Action as NavigatorAction, Key as NavigatorKey, Knob as NavigatorKnob};
use sim3x_second_radio::{Action, Key as RadioKey};
use sim3x_stack::{Fitting, Stack};
use sim3x_transponder::{Key as TransponderKey, Order};
use tracing::debug;

/// What an aircraft calls the navigator with the first radio.
pub(crate) const NAVIGATOR: &str = "navigator";
/// What it calls the second radio.
pub(crate) const SECOND_RADIO: &str = "second_radio";
/// What it calls the transponder.
pub(crate) const TRANSPONDER: &str = "transponder";
/// What it calls the standby display.
pub(crate) const STANDBY_DISPLAY: &str = "standby_display";

/// A knob of the second radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Knob {
    Small,
    Outer,
    Inner,
}

/// What one of them is on its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A key of the navigator, or the push of one of its knobs.
    Navigator(NavigatorKey),
    /// A knob of the navigator.
    NavigatorKnob(NavigatorKnob),
    /// A key of the second radio.
    Radio(RadioKey),
    /// A knob of the second radio.
    RadioKnob(Knob),
    /// A key of the transponder.
    Transponder(TransponderKey),
    /// The knob of the standby display, turned.
    StandbySetting,
    /// The knob of the standby display, pressed. The unit asks whether it is held, as it does of
    /// the key.
    StandbyKnob,
    /// The key of the standby display.
    StandbyPower,
}

impl Part {
    /// Whether it is turned. All others are pressed.
    const fn is_knob(self) -> bool {
        match self {
            Self::NavigatorKnob(_) | Self::RadioKnob(_) | Self::StandbySetting => true,
            Self::Navigator(_)
            | Self::Radio(_)
            | Self::Transponder(_)
            | Self::StandbyKnob
            | Self::StandbyPower => false,
        }
    }
}

/// Its name, what a person calls it, and what it is.
type Line = (&'static str, &'static str, Part);

const ON_NAVIGATOR: [Line; 7] = [
    (
        "volume",
        "Volume knob",
        Part::NavigatorKnob(NavigatorKnob::Volume),
    ),
    (
        "volume_push",
        "Volume knob, push",
        Part::Navigator(NavigatorKey::VolumeKnob),
    ),
    (
        "tuning_large",
        "Dual knob, outer",
        Part::NavigatorKnob(NavigatorKnob::Large),
    ),
    (
        "tuning_small",
        "Dual knob, inner",
        Part::NavigatorKnob(NavigatorKnob::Small),
    ),
    (
        "tuning_push",
        "Dual knob, push",
        Part::Navigator(NavigatorKey::SmallKnob),
    ),
    ("home", "HOME key", Part::Navigator(NavigatorKey::Home)),
    (
        "direct_to",
        "Direct-to key",
        Part::Navigator(NavigatorKey::DirectTo),
    ),
];

const ON_SECOND_RADIO: [Line; 10] = [
    ("volume", "Small knob", Part::RadioKnob(Knob::Small)),
    (
        "volume_push",
        "Small knob, push",
        Part::Radio(RadioKey::SmallKnob),
    ),
    (
        "tuning_large",
        "Dual knob, outer",
        Part::RadioKnob(Knob::Outer),
    ),
    (
        "tuning_small",
        "Dual knob, inner",
        Part::RadioKnob(Knob::Inner),
    ),
    (
        "tuning_push",
        "Dual knob, push",
        Part::Radio(RadioKey::DoubleKnob),
    ),
    (
        "upper_soft",
        "Upper softkey",
        Part::Radio(RadioKey::UpperSoft),
    ),
    (
        "lower_soft",
        "Lower softkey",
        Part::Radio(RadioKey::LowerSoft),
    ),
    ("transfer", "Transfer key", Part::Radio(RadioKey::Transfer)),
    ("menu", "MENU key", Part::Radio(RadioKey::Menu)),
    ("monitor", "MON key", Part::Radio(RadioKey::Monitor)),
];

const fn mode(mode: TransponderMode) -> Part {
    Part::Transponder(TransponderKey::Mode(mode))
}

const fn digit(digit: u8) -> Part {
    Part::Transponder(TransponderKey::Digit(digit))
}

const ON_TRANSPONDER: [Line; 20] = [
    ("on", "ON key", mode(TransponderMode::On)),
    ("standby", "STBY key", mode(TransponderMode::Standby)),
    ("altitude", "ALT key", mode(TransponderMode::Altitude)),
    (
        "ident",
        "IDENT key",
        Part::Transponder(TransponderKey::Ident),
    ),
    ("off", "OFF key", Part::Transponder(TransponderKey::Off)),
    ("vfr", "VFR key", Part::Transponder(TransponderKey::Visual)),
    (
        "function",
        "FUNC key",
        Part::Transponder(TransponderKey::Function),
    ),
    ("enter", "ENT key", Part::Transponder(TransponderKey::Enter)),
    (
        "cursor",
        "CRSR key",
        Part::Transponder(TransponderKey::Cursor),
    ),
    ("clear", "CLR key", CLEAR),
    ("digit_0", "Key 0", digit(0)),
    ("digit_1", "Key 1", digit(1)),
    ("digit_2", "Key 2", digit(2)),
    ("digit_3", "Key 3", digit(3)),
    ("digit_4", "Key 4", digit(4)),
    ("digit_5", "Key 5", digit(5)),
    ("digit_6", "Key 6", digit(6)),
    ("digit_7", "Key 7", digit(7)),
    ("digit_8", "Key 8", digit(8)),
    ("digit_9", "Key 9", digit(9)),
];

/// The transponder asks whether this one is held.
const CLEAR: Part = Part::Transponder(TransponderKey::Clear);

const ON_STANDBY_DISPLAY: [Line; 3] = [
    ("setting", "Knob", Part::StandbySetting),
    ("setting_push", "Knob, push", Part::StandbyKnob),
    ("power", "Power key", Part::StandbyPower),
];

/// Those of the units in `fitting`, with the names of their units.
fn lines(fitting: &Fitting) -> impl Iterator<Item = (&'static str, Line)> {
    let navigator = fitting.navigator.is_some().then_some(ON_NAVIGATOR);
    let radio = fitting.second_radio.is_some().then_some(ON_SECOND_RADIO);
    let transponder = fitting.transponder.is_some().then_some(ON_TRANSPONDER);
    let navigator = navigator.into_iter().flatten().map(|it| (NAVIGATOR, it));
    let radio = radio.into_iter().flatten().map(|it| (SECOND_RADIO, it));
    let transponder = transponder.into_iter().flatten();
    let transponder = transponder.map(|it| (TRANSPONDER, it));
    let standby = fitting.standby.is_some().then_some(ON_STANDBY_DISPLAY);
    let standby = standby.into_iter().flatten();
    let standby = standby.map(|it| (STANDBY_DISPLAY, it));
    navigator.chain(radio).chain(transponder).chain(standby)
}

/// What Sim3X names to the simulator of an aircraft that has the units of `fitting`.
pub(crate) fn named(fitting: &Fitting) -> impl Iterator<Item = PanelControl> {
    lines(fitting).map(|(unit, (name, label, part))| {
        if part.is_knob() {
            PanelControl::knob(unit, name, label)
        } else {
            PanelControl::key(unit, name, label)
        }
    })
}

/// How one stood at the last step.
#[derive(Debug, Clone, PartialEq)]
enum Stood {
    Key { is_in: bool },
    Knob(StepsTurned),
}

/// How one was moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moved {
    Pressed,
    LetGo,
    Turned(i32),
}

impl Stood {
    fn at_rest(part: Part) -> Self {
        if !part.is_knob() {
            return Self::Key { is_in: false };
        }
        let mut turned = StepsTurned::default();
        // The count begins here, so that what is turned before the first step is not lost.
        turned.since_last(Some(0.0));
        Self::Knob(turned)
    }

    /// How it was moved when it is `told` to stand so now. A key that is not told of counts as
    /// standing where it did.
    fn moved(&mut self, told: Option<f64>) -> Option<Moved> {
        match self {
            Self::Knob(turned) => match turned.since_last(told) {
                0 => None,
                clicks => Some(Moved::Turned(clicks)),
            },
            Self::Key { is_in } => {
                let is_in_now = told? > 0.5;
                let was_in = std::mem::replace(is_in, is_in_now);
                (was_in != is_in_now).then_some(if is_in_now {
                    Moved::Pressed
                } else {
                    Moved::LetGo
                })
            }
        }
    }
}

/// Those that an aircraft has built in, with how they stand: a part of the flight, which goes back
/// with it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnUnits {
    parts: Vec<(Part, Stood)>,
    wanted: Wanted,
}

impl OnUnits {
    /// All at rest, for an aircraft with the units of `fitting` that tells of `signals`.
    pub(crate) fn told(fitting: &Fitting, signals: &[Signal]) -> Self {
        let parts = lines(fitting).map(|(_, (_, _, part))| (part, Stood::at_rest(part)));
        let wanted = named(fitting).map(|control| control.signal()).collect();
        Self {
            parts: parts.collect(),
            wanted: Wanted::among(signals, wanted),
        }
    }

    /// Does on the units of `stack` what was done since the step before, by the `values` of the
    /// signals at this one: in the order of the parts, since nobody knows which hand came first.
    pub(crate) fn step(&mut self, values: &[Option<f64>], stack: &mut Stack) {
        for (nth, (part, stood)) in self.parts.iter_mut().enumerate() {
            let Some(moved) = stood.moved(self.wanted.read(values, nth)) else {
                continue;
            };
            if let Err(refused) = work(stack, *part, moved) {
                debug!(?part, ?refused, "a key or a knob did nothing");
            }
        }
    }

    /// Whether the key of the transponder that takes figures back is held.
    pub(crate) fn clear_is_held(&self) -> bool {
        self.is_held(CLEAR)
    }

    /// Whether the key of the standby display is held.
    pub(crate) fn standby_power_is_held(&self) -> bool {
        self.is_held(Part::StandbyPower)
    }

    /// Whether the knob of the standby display is held in.
    pub(crate) fn standby_knob_is_held(&self) -> bool {
        self.is_held(Part::StandbyKnob)
    }

    fn is_held(&self, key: Part) -> bool {
        let held = (key, Stood::Key { is_in: true });
        self.parts.contains(&held)
    }
}

/// Does on its unit what comes of `part` that was `moved` so.
fn work(stack: &mut Stack, part: Part, moved: Moved) -> Result<(), Refused> {
    match part {
        Part::Navigator(_) | Part::NavigatorKnob(_) => {
            let unit = stack.navigator_mut().zip(on_navigator(part, moved));
            unit.map_or(Ok(()), |(unit, action)| unit.act(action))
        }
        Part::Radio(_) | Part::RadioKnob(_) => {
            let unit = stack.second_radio_mut().zip(on_radio(part, moved));
            unit.map_or(Ok(()), |(unit, action)| unit.act(action))
        }
        Part::Transponder(key) => {
            let unit = stack.transponder_mut();
            let unit = unit.filter(|_| moved == Moved::Pressed);
            unit.map_or(Ok(()), |unit| unit.work(Order::Key(key)))
        }
        Part::StandbySetting => {
            if let (Some(unit), Moved::Turned(clicks)) = (stack.standby_mut(), moved) {
                unit.turn(clicks);
            }
            Ok(())
        }
        Part::StandbyKnob | Part::StandbyPower => Ok(()),
    }
}

/// What a part of the navigator that was `moved` so is to the unit.
const fn on_navigator(part: Part, moved: Moved) -> Option<NavigatorAction> {
    match (part, moved) {
        (Part::Navigator(key), Moved::Pressed) => Some(NavigatorAction::Down(key)),
        (Part::Navigator(key), Moved::LetGo) => Some(NavigatorAction::Up(key)),
        (Part::NavigatorKnob(knob), Moved::Turned(by)) => Some(NavigatorAction::Turn(knob, by)),
        _ => None,
    }
}

/// What a part of the second radio that was `moved` so is to the unit.
const fn on_radio(part: Part, moved: Moved) -> Option<Action> {
    match (part, moved) {
        (Part::Radio(key), Moved::Pressed) => Some(Action::Down(key)),
        (Part::Radio(key), Moved::LetGo) => Some(Action::Up(key)),
        (Part::RadioKnob(Knob::Small), Moved::Turned(clicks)) => Some(Action::Small(clicks)),
        (Part::RadioKnob(Knob::Outer), Moved::Turned(clicks)) => Some(Action::Outer(clicks)),
        (Part::RadioKnob(Knob::Inner), Moved::Turned(clicks)) => Some(Action::Inner(clicks)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
