//! What a pilot can ask the avionics to do. A display sends these; the suite does them.

use alloc::boxed::Box;
use alloc::string::String;

use serde::{Deserialize, Serialize};

use crate::checklists::{CardLists, ListAt};
use crate::suite::afcs::AfcsKey;
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::engine::EngineCommand;
use crate::suite::fms::{NavigatorCommand, PlanCommand};
use crate::suite::load::LoadCommand;
use crate::suite::logs::LogCommand;
use crate::suite::nav::{BearingSource, NavSource};
use crate::suite::proximity::ProximityCommand;
use crate::suite::radios::{Isolation, LinkCommand, TransponderMode, UserFrequencyCommand};
use crate::suite::receiver::GpsCommand;
use crate::suite::settings::{
    AlarmSetup, DataBarSetup, DisplaySetup, EngineSetup, HazardSetup, InfoFields, MapSetup,
    NearestSetup, PfdSetup, PositionSetup, SoundSetup, TimeSetup, TrackSetup, Units,
};
use crate::suite::timers::TimerCommand;
use crate::suite::updates::DatabaseCommand;
use crate::suite::vnav::VnavProfile;

/// Changes a selection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Select {
    /// The heading, magnetic degrees.
    Heading(f64),
    /// Turns the heading, in clicks.
    TurnHeading(i32),
    /// The heading to the present heading.
    HeadingToCurrent,
    /// The altitude, feet.
    Altitude(f64),
    /// Turns the altitude, in clicks.
    TurnAltitude(i32),
    /// The altitude to the present altitude.
    AltitudeToCurrent,
    /// The altimeter setting, inches of mercury.
    Baro(f64),
    /// Turns the altimeter setting, in clicks.
    TurnBaro(i32),
    /// The altimeter setting that shows the elevation of the field the aircraft is on.
    BaroForField,
    /// The course, magnetic degrees.
    Course(f64),
    /// Turns the course, in clicks.
    TurnCourse(i32),
    /// The course that centres the needle.
    CentreCourse,
    /// The minimums, feet.
    Minimums(Option<f64>),
    /// Forgets the recorded accelerations.
    ResetG,
    /// Whether an autopilot of another maker is turned along the plan in place of onto the
    /// selected heading.
    GpsSteering(bool),
}

/// Changes the navigation source or a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavCommand {
    /// The next source.
    NextSource,
    /// A source.
    Source(NavSource),
    /// What a bearing pointer points at.
    Bearing(u8, BearingSource),
}

/// Which tuner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunerId {
    /// A communication radio.
    Com(u8),
    /// A navigation receiver.
    Nav(u8),
}

/// Works a radio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RadioCommand {
    /// Exchanges the active and the standby frequency.
    Swap(TunerId),
    /// Tunes the standby, kilohertz.
    Standby(TunerId, u32),
    /// Tunes the active frequency, kilohertz.
    Active(TunerId, u32),
    /// Listens to the standby as well.
    Monitor(TunerId, bool),
    /// Sets the volume, zero to one.
    Volume(TunerId, f32),
    /// Opens the squelch.
    Squelch(TunerId, bool),
    /// Listens to a radio on the audio panel.
    Hear(TunerId, bool),
    /// Transmits on a communication radio.
    Microphone(u8),
    /// Turns a switch of the audio panel over.
    Audio(AudioSwitch),
    /// Plays what was last received on the radio that is talked on once more; while that
    /// plays, what was received before it.
    PlayBack,
    /// Sets an intercom volume: pilot, copilot, passengers; zero to one.
    Intercom(u8, f32),
    /// Dials a transponder code.
    Code(u16),
    /// Dials the visual code, or the one before it.
    VisualCode,
    /// Changes the transponder's mode.
    Transponder(TransponderMode),
    /// Identifies.
    Ident,
    /// Sets the flight identification.
    FlightId(String),
    /// Broadcasts position.
    Broadcast(bool),
    /// Keeps somebody off the common intercom.
    Isolate(Isolation),
    /// Changes the crew's own frequencies.
    User(UserFrequencyCommand),
    /// Works the link to the crew's own devices.
    Link(LinkCommand),
}

impl RadioCommand {
    /// The radio it is for. A split is for the second one, without which there is none.
    pub(crate) const fn radio(&self) -> Option<TunerId> {
        match self {
            Self::Swap(id)
            | Self::Standby(id, _)
            | Self::Active(id, _)
            | Self::Monitor(id, _)
            | Self::Volume(id, _)
            | Self::Squelch(id, _)
            | Self::Hear(id, _) => Some(*id),
            Self::Microphone(n) => Some(TunerId::Com(*n)),
            Self::Audio(AudioSwitch::Split) => Some(TunerId::Com(1)),
            _ => None,
        }
    }
}

/// A switch of the audio panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioSwitch {
    /// The first radio for the pilot and the second for the copilot.
    Split,
    /// The cabin speaker.
    Speaker,
    /// The marker beacon's audio.
    Marker,
    /// The marker beacon receiver's high sensitivity.
    MarkerHigh,
    /// Silence for the radio only listened to while the other is received.
    MonitorMute,
    /// Silence for the passengers while the radio in use is received.
    RadioMutesIntercom,
    /// A direction for each radio.
    Radio3d,
    /// A direction for each seat.
    Intercom3d,
}

/// Works vertical navigation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VnavCommand {
    /// Asks for a descent, or for none.
    Set(Option<VnavProfile>),
    /// Centres the path on the aircraft.
    Capture,
    /// Gives messages.
    Messages(bool),
}

/// Answers the alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCommand {
    /// Acknowledges the crew alerts.
    Acknowledge,
    /// The messages have been looked at.
    SeeMessages,
    /// Puts away the voice and the window of the terrain alert.
    SilenceTerrain,
    /// Puts away the window of the traffic alerts.
    SilenceTraffic,
}

/// Replaces a group of settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Setting {
    /// Units.
    Units(Units),
    /// The flight display.
    Pfd(PfdSetup),
    /// The displays.
    Display(DisplaySetup),
    /// Sounds.
    Sound(SoundSetup),
    /// The clock.
    Time(TimeSetup),
    /// How positions are written.
    Position(PositionSetup),
    /// The alarms.
    Alarms(AlarmSetup),
    /// The engine monitor.
    Engine(EngineSetup),
    /// The bar along the top.
    DataBar(DataBarSetup),
    /// The map.
    Map(MapSetup),
    /// Terrain and traffic alerts.
    Hazards(HazardSetup),
    /// The fields of the information page.
    Info(InfoFields),
    /// The track log and the track vector.
    Track(TrackSetup),
    /// The nearest airports.
    Nearest(NearestSetup),
}

/// Works the checklists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckCommand {
    /// Turns to a list.
    Turn(ListAt),
    /// Ticks the item of a list, or clears it.
    Item(ListAt, usize, bool),
    /// Clears a list.
    Clear(ListAt),
    /// Clears every list.
    ClearAll,
    /// The host: the file of checklists on the card, or none.
    Card(Option<Box<CardLists>>),
}

/// Something the pilot asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Changes a selection.
    Select(Select),
    /// Changes the navigation source or a pointer.
    Nav(NavCommand),
    /// Works a radio.
    Radio(RadioCommand),
    /// Changes or flies the plan.
    Plan(PlanCommand),
    /// Something done at the external navigator's own controls.
    Navigator(NavigatorCommand),
    /// Works vertical navigation.
    Vnav(VnavCommand),
    /// Presses a key of the mode controller.
    Afcs(AfcsKey),
    /// Works the glide without the engine.
    EmergencyGlide(GlideCommand),
    /// Answers the alerts.
    Alert(AlertCommand),
    /// Works a timer.
    Timer(TimerCommand),
    /// Works the logs.
    Log(LogCommand),
    /// Works the proximity waypoints.
    Proximity(ProximityCommand),
    /// Works the satellite receiver.
    Gps(GpsCommand),
    /// Replaces settings.
    Set(Setting),
    /// Works the engine monitor.
    Engine(EngineCommand),
    /// Works the checklists.
    Check(CheckCommand),
    /// Enters the load.
    Load(LoadCommand),
    /// Whether what the unit remembers cannot be saved: the host that keeps it says so.
    MemoryFull(bool),
    /// Installs databases from the memory card.
    Databases(DatabaseCommand),
    /// Starts the display again: three of its keys pressed together.
    RestartDisplay,
}
