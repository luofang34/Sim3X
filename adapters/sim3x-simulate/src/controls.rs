//! The knobs and keys of the display and of the mode controller, as an aircraft has them built
//! into its instrument panel, those of the audio panel and of the units beside the display, and the
//! buttons of its yoke.
//!
//! Sim3X names all it has. The model of the aircraft says which of them it has and where, and
//! the simulator works them. An aircraft without any is worked by the panel in the window.

mod audio;
pub(crate) mod lamps;
mod units;

use avionics_simulate::{Fitted, Hands, OnYoke};
use cockpit_link::Way::{Press, Turn};
use cockpit_link::{
    Control, Hand, Key as Part, Movement, Place, Ring, TwoRings, Way, YokeChange, YokeInput,
};
use sim_avionics_bay::{PanelControl, PanelUse, Signal};
use sim_glass::{Knob, KnobRing};
use sim3x::face::{Handle, Move};
use sim3x::unit::Key;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_stack::Fitting;

pub(crate) use audio::OnAudioPanel;
pub(crate) use units::{NAVIGATOR, OnUnits, SECOND_RADIO, STANDBY_DISPLAY, TRANSPONDER};

/// What an aircraft calls the display, its screen and its bezel.
pub(crate) const MAIN_DISPLAY: &str = "main_display";
/// What it calls the controller of the autopilot's modes.
const MODE_CONTROLLER: &str = "mode_controller";

/// One of them: where it is, how it is moved, what a person calls it, and what it is on the
/// panel. What is on no panel moves in the cockpit and does nothing.
type Line = (Place, Control, Way, &'static str, Option<Handle>);

const DISPLAY: Place = Place::LEFT;
const MODES: Place = Place::MODES;

const fn ring(knob: TwoRings, ring: Ring) -> Control {
    Control::Knob(knob, ring)
}

const fn inner(knob: Knob) -> Option<Handle> {
    Some(Handle::Ring(knob, KnobRing::Inner))
}

const fn outer(knob: Knob) -> Option<Handle> {
    Some(Handle::Ring(knob, KnobRing::Outer))
}

const fn key(key: Key) -> Option<Handle> {
    Some(Handle::Key(key))
}

const fn mode(key: AfcsKey) -> Option<Handle> {
    Some(Handle::Mode(key))
}

const LINES: [Line; 27] = [
    (
        DISPLAY,
        ring(TwoRings::Left, Ring::Large),
        Turn,
        "Left knob, outer",
        outer(Knob::Left),
    ),
    (
        DISPLAY,
        ring(TwoRings::Left, Ring::Small),
        Turn,
        "Left knob, inner",
        inner(Knob::Left),
    ),
    (
        DISPLAY,
        ring(TwoRings::Left, Ring::Small),
        Press,
        "Left knob, push",
        inner(Knob::Left),
    ),
    (
        DISPLAY,
        ring(TwoRings::Pages, Ring::Large),
        Turn,
        "Right knob, outer",
        outer(Knob::Right),
    ),
    (
        DISPLAY,
        ring(TwoRings::Pages, Ring::Small),
        Turn,
        "Right knob, inner",
        inner(Knob::Right),
    ),
    (
        DISPLAY,
        ring(TwoRings::Pages, Ring::Small),
        Press,
        "Right knob, push",
        inner(Knob::Right),
    ),
    (
        DISPLAY,
        Control::Key(Part::Nearest),
        Press,
        "NRST key",
        key(Key::Nearest),
    ),
    (
        DISPLAY,
        Control::Key(Part::DirectTo),
        Press,
        "Direct-to key",
        key(Key::DirectTo),
    ),
    (
        DISPLAY,
        Control::Key(Part::Menu),
        Press,
        "MENU key",
        key(Key::Menu),
    ),
    (
        DISPLAY,
        Control::Key(Part::Back),
        Press,
        "BACK key",
        key(Key::Back),
    ),
    (
        MODES,
        Control::Key(Part::Heading),
        Turn,
        "HDG / TRK knob",
        Some(Handle::Heading),
    ),
    (
        MODES,
        Control::Key(Part::Heading),
        Press,
        "HDG / TRK knob, push",
        Some(Handle::Heading),
    ),
    (
        MODES,
        Control::Key(Part::SelectedAltitude),
        Turn,
        "ALT SEL knob",
        Some(Handle::Altitude),
    ),
    (
        MODES,
        Control::Key(Part::SelectedAltitude),
        Press,
        "ALT SEL knob, push",
        Some(Handle::Altitude),
    ),
    (
        MODES,
        Control::Key(Part::NoseWheel),
        Turn,
        "Nose up and down wheel",
        Some(Handle::Wheel),
    ),
    (
        MODES,
        Control::Key(Part::Autopilot),
        Press,
        "AP key",
        mode(AfcsKey::Autopilot),
    ),
    (
        MODES,
        Control::Key(Part::Director),
        Press,
        "FD key",
        mode(AfcsKey::Director),
    ),
    (
        MODES,
        Control::Key(Part::Level),
        Press,
        "LVL key",
        mode(AfcsKey::Level),
    ),
    (
        MODES,
        Control::Key(Part::HeadingMode),
        Press,
        "HDG key",
        mode(AfcsKey::Heading),
    ),
    (
        MODES,
        Control::Key(Part::TrackMode),
        Press,
        "TRK key",
        mode(AfcsKey::Track),
    ),
    (
        MODES,
        Control::Key(Part::NavMode),
        Press,
        "NAV key",
        mode(AfcsKey::Navigation),
    ),
    (
        MODES,
        Control::Key(Part::ApproachMode),
        Press,
        "APR key",
        mode(AfcsKey::Approach),
    ),
    (
        MODES,
        Control::Key(Part::AltitudeMode),
        Press,
        "ALT key",
        mode(AfcsKey::Altitude),
    ),
    (
        MODES,
        Control::Key(Part::VerticalSpeedMode),
        Press,
        "VS key",
        mode(AfcsKey::VerticalSpeed),
    ),
    (
        MODES,
        Control::Key(Part::VerticalNavMode),
        Press,
        "VNAV key",
        mode(AfcsKey::Descent),
    ),
    (
        MODES,
        Control::Key(Part::AirspeedMode),
        Press,
        "IAS key",
        mode(AfcsKey::Airspeed),
    ),
    // No aircraft of Sim3X has a yaw servo so far.
    (MODES, Control::Key(Part::YawDamper), Press, "YD key", None),
];

/// What the keyboard of the simulator finds one by, by what it is on the panel. Its keys for the
/// selected heading work no knob: one turns the heading by several clicks at once.
const fn used_as(way: Way, handle: Option<Handle>) -> Option<PanelUse> {
    let Some(handle) = handle else { return None };
    Some(match (handle, way) {
        (Handle::Heading, Press) => PanelUse::HeadingSync,
        (Handle::Altitude, Turn) => PanelUse::Altitude,
        (Handle::Key(Key::Nearest), Press) => PanelUse::Nearest,
        (Handle::Key(Key::DirectTo), Press) => PanelUse::DirectTo,
        (Handle::Key(Key::Menu), Press) => PanelUse::Menu,
        (Handle::Key(Key::Back), Press) => PanelUse::Back,
        (Handle::Mode(AfcsKey::Autopilot), Press) => PanelUse::Autopilot,
        (Handle::Mode(AfcsKey::Level), Press) => PanelUse::Level,
        (Handle::Mode(AfcsKey::Heading), Press) => PanelUse::HeadingMode,
        (Handle::Mode(AfcsKey::Navigation), Press) => PanelUse::NavigationMode,
        (Handle::Mode(AfcsKey::Approach), Press) => PanelUse::ApproachMode,
        (Handle::Mode(AfcsKey::Altitude), Press) => PanelUse::AltitudeMode,
        (Handle::Mode(AfcsKey::VerticalSpeed), Press) => PanelUse::VerticalSpeedMode,
        (Handle::Mode(AfcsKey::Airspeed), Press) => PanelUse::AirspeedMode,
        _ => return None,
    })
}

/// Those of the panel itself.
fn fitted() -> Vec<Fitted> {
    let fitted = |(place, control, way, label, handle): Line| {
        let unit = if place == DISPLAY {
            MAIN_DISPLAY
        } else {
            MODE_CONTROLLER
        };
        let part = Fitted::new(place, unit, cockpit_link::Part { control, way }, label);
        match used_as(way, handle) {
            Some(used_as) => part.used_as(used_as),
            None => part,
        }
    };
    LINES.into_iter().map(fitted).collect()
}

/// All that Sim3X names to the simulator of an aircraft with the units of `beside`: those of the
/// panel, those of the audio panel, those of the yoke and those of the units.
pub(crate) fn named(beside: &Fitting) -> Vec<PanelControl> {
    let fitted = fitted();
    let panel = fitted.iter().map(|it| it.control().clone());
    let beside = audio::named().into_iter().chain(units::named(beside));
    panel.chain(OnYoke::controls()).chain(beside).collect()
}

/// What the crew did with those built in, until the panel takes it.
#[derive(Debug)]
pub(crate) struct BuiltIn {
    hands: Hands,
    on_yoke: OnYoke,
    done: Vec<Hand>,
}

impl BuiltIn {
    /// All at rest, for an aircraft that tells of `signals`.
    pub(crate) fn told(signals: &[Signal]) -> Self {
        Self {
            hands: Hands::new(&fitted(), signals),
            on_yoke: OnYoke::new(signals),
            done: Vec::new(),
        }
    }

    /// Notes what was done since the step before, by the `values` of the signals at this one.
    /// Returns whether the go-around button was pressed: it and the rest of the yoke are wired
    /// past the panel, and work without it.
    pub(crate) fn step(&mut self, values: &[Option<f64>]) -> bool {
        self.done.extend(self.hands.since_last(values));
        let pressed = |yoke: &cockpit_link::Yoke| {
            (yoke.input, yoke.change) == (YokeInput::GoAround, YokeChange::Pressed)
        };
        self.on_yoke.since_last(values).iter().any(pressed)
    }

    /// What was done since this was last called.
    pub(crate) fn take(&mut self) -> Vec<(Handle, Move)> {
        self.done.drain(..).filter_map(on_the_panel).collect()
    }

    /// What is held on the yoke. The trim switch held both ways is held neither way.
    pub(crate) fn yoke(&self) -> Yoke {
        let trim = |input| i8::from(self.on_yoke.holds(input));
        Yoke {
            disconnect: self.on_yoke.holds(YokeInput::Disconnect),
            trim: trim(YokeInput::TrimUp) - trim(YokeInput::TrimDown),
        }
    }
}

/// How they stand is a part of the flight, which goes back to it. What the crew has done is not:
/// the panel is not taken back, so in a flight that is, it would be done twice.
impl Clone for BuiltIn {
    fn clone(&self) -> Self {
        Self {
            hands: self.hands.clone(),
            on_yoke: self.on_yoke.clone(),
            done: Vec::new(),
        }
    }
}

/// What a hand comes to on the panel.
fn on_the_panel(hand: Hand) -> Option<(Handle, Move)> {
    let is_it = |(place, control, ..): &&Line| (*place, *control) == (hand.place, hand.control);
    let handle = LINES.iter().find(is_it)?.4?;
    let how = match hand.movement {
        Movement::Press => Move::Press,
        Movement::Release => Move::Release,
        Movement::Turn(clicks) => Move::Turn(i32::from(clicks)),
        // The simulator tells of neither, and there is no stick.
        Movement::Tilt(_) | Movement::Held => return None,
    };
    Some((handle, how))
}

#[cfg(test)]
mod tests;
