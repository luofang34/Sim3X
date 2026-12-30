//! The version of the types on the link.

use avionics_base::readings::{Axis, TrimWay, UnitKind};
use serde_reflection::{ContainerFormat, Registry, Samples, Tracer, TracerConfig};
use sim3x_avionics::Command;
use sim3x_avionics::aircraft::{
    AudioPanelKind, BandKind, EngineValue, ExhaustProbes, GlideControl, OwnProcedures, SpeedUnit,
    StartupExtent, StationKind, StripPart, TotalTime, c172s,
};
use sim3x_avionics::checklists::{CheckItem, ChecklistFault, Placing, Tone};
use sim3x_avionics::command::{
    AlertCommand, AudioSwitch, CheckCommand, NavCommand, RadioCommand, Select, Setting, TunerId,
    VnavCommand,
};
use sim3x_avionics::legs::{About, By, End, Entry, Flown, Length, Path, Segment, SpeedKind};
use sim3x_avionics::navdata::{
    AltitudeLimit, ApproachGuidance, Database, FixRole, Holds, PointKind, ProcedureKind,
};
use sim3x_avionics::navdata::{UserSymbol, WantedSurface};
use sim3x_avionics::sensed::units::{ComFault, NavFault, TransponderFault};
use sim3x_avionics::sensed::{
    AdvisoryKind, AirmetKind, FaultKind, Intensity, NavGuidance, NavigatorLink, ReceiverState,
    Reception, Reported, Saying, SkyCover, TrafficService, Unit, Word,
};
use sim3x_avionics::suite::afcs::installation::{
    AirspeedOnGround, CourseCapture, Installation, SlowEnd, SlowPush, SlowSign, TrimRate, TurnBank,
};
use sim3x_avionics::suite::afcs::{
    AfcsKey, Autopilot, Lateral, SetBack, SpeedLimit, TrimDemand, Vertical,
};
use sim3x_avionics::suite::alerts::{AlertLevel, Away, MinimumsStage, Sound};
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_avionics::suite::emergency_glide::{GlideCommand, GlideFailure};
use sim3x_avionics::suite::engine::EngineCommand;
use sim3x_avionics::suite::fms::{
    Answer, CardCommand, CardFile, CardJob, CardOutcome, CdiScale, FileFault, FlightPhase, Health,
    LegKind, NavigatorCommand, NavigatorMessage, ParallelLimit, PlanCommand, PlanEdit, PlanSource,
    PointOrigin, Sequence, ServiceLevel, ServiceMessage, Steering, StoredCommand, Transition,
    UserCommand, WidestScale,
};
use sim3x_avionics::suite::hazards::{HazardKind, Nearness, Threat};
use sim3x_avionics::suite::load::LoadCommand;
use sim3x_avionics::suite::logs::LogCommand;
use sim3x_avionics::suite::logs::track::{TrackCommand, TrackPart};
use sim3x_avionics::suite::messages::Notice;
use sim3x_avionics::suite::nav::{
    BearingSource, LocalizerSwitch, NavSource, SourceKind, ToFrom, VerticalKind,
};
use sim3x_avionics::suite::proximity::ProximityCommand;
use sim3x_avionics::suite::radios::{
    AudioKey, AudioKnob, Band, DeviceLink, Isolation, LinkCommand, LinkStage, Seat,
    TransponderMode, UserFrequencyCommand,
};
use sim3x_avionics::suite::receiver::{GpsCommand, GpsState};
use sim3x_avionics::suite::settings::{
    Airways, AltitudeMode, BacklightControl, CautionElevation, ColourMode, DataField, DetailLevel,
    FlightField, FuelField, FuelUsedReset, GMeterView, Inset, KnobAction, LocationFormat,
    LookAhead, MapDatum, MapOrientation, MapType, NextWaypointAlarm, PlaceField, PlanField,
    PressureUnit, RecordMode, Sensitivity, Shown, Side, StartupPage, TextSize, TimeFormat,
    TrackColour, TrackInterval, TrackVector, WindView,
};
use sim3x_avionics::suite::{AhrsInput, DisplayPower, Reversion};

use sim3x_avionics::suite::timers::TimerCommand;
use sim3x_avionics::suite::updates::{DatabaseCommand, DatabaseSlot, UpdateOutcome};
use sim3x_avionics::suite::vnav::VnavLimit;

use crate::{CrewAction, PROTOCOL, Received};

/// An autopilot for each way to wait for a descent. It keeps them to itself, and most of the time it
/// waits in none, so the tracer has to be shown them.
fn waiting_for_descents(installation: Installation) -> [Autopilot; 3] {
    let autopilot = Autopilot::tested(installation.checked().unwrap());
    let mut kept = serde_json::to_value(autopilot).unwrap();
    ["InScale", "Interrupted", "Crossing"].map(|way| {
        kept["descent_armed"] = way.into();
        serde_json::from_value(kept.clone()).unwrap()
    })
}

/// Every type on the link, with all its fields and variants. The tracer refuses to finish
/// while it has not seen all of an enumeration, so one missing below is noticed.
fn types_on_the_link() -> Registry {
    let mut samples = Samples::new();
    let config = TracerConfig::default().record_samples_for_structs(true);
    let mut tracer = Tracer::new(config);
    // An autopilot's installation is checked where it is read, so that only a whole one passes. That
    // does not show what its parts are that the aircraft has not.
    tracer.trace_type_once::<Installation>(&samples).unwrap();
    let installation = c172s("N1").autopilot;
    tracer.trace_value(&mut samples, &installation).unwrap();
    for autopilot in waiting_for_descents(installation) {
        tracer.trace_value(&mut Samples::new(), &autopilot).unwrap();
    }
    macro_rules! trace {
        ($($kind:ty),* $(,)?) => {
            $(tracer.trace_type::<$kind>(&samples).unwrap();)*
        };
    }
    trace! {
        About, AdvisoryKind, AfcsKey, AhrsInput, AirmetKind, AirspeedOnGround, Airways, AlertCommand, AlertLevel, AltitudeLimit, AltitudeMode, Answer, ApproachGuidance, AudioKey, AudioKnob, AudioPanelKind, AudioSwitch, Away, Axis, BacklightControl, Band, BandKind, BearingSource, By, CardCommand, CardFile, CardJob, CardOutcome, CautionElevation, CdiScale, CheckCommand, CheckItem, ChecklistFault, ColourMode, ComFault, Command, ConfigurationCommand, CourseCapture, CrewAction, DataField, Database, DatabaseCommand, DatabaseSlot, DetailLevel, DeviceLink, DisplayPower, End, EngineCommand, EngineValue, Entry, ExhaustProbes, FaultKind, FileFault, FixRole, FlightField, FlightPhase, FuelField, FuelUsedReset, GMeterView, GlideCommand, GlideControl, GlideFailure, GpsCommand, GpsState, HazardKind, Health, Holds, Inset, Intensity, Isolation, KnobAction, Lateral, LegKind, Length, LinkCommand, LinkStage, LoadCommand, LocalizerSwitch, LocationFormat, LogCommand, LookAhead, MapDatum, MapOrientation, MapType, MinimumsStage, NavCommand, NavFault, NavGuidance, NavSource, NavigatorCommand, NavigatorLink, NavigatorMessage, Nearness, NextWaypointAlarm, Notice, OwnProcedures, ParallelLimit, Path, PlaceField, Placing, PlanCommand, PlanEdit, PlanField, PlanSource, PointKind, PointOrigin, PressureUnit, ProcedureKind, ProximityCommand, RadioCommand, Received, ReceiverState, Reception, RecordMode, Reported, Reversion, Saying, Seat, Segment, Select, Sensitivity, Sequence, ServiceLevel, ServiceMessage, SetBack, Setting, Shown, Side, SkyCover, SlowEnd, SlowPush, SlowSign, Sound, SourceKind, SpeedKind, SpeedLimit, SpeedUnit, StartupExtent, StartupPage, StationKind, Steering, StoredCommand, StripPart, TextSize, Threat, TimeFormat, TimerCommand, ToFrom, Tone, TotalTime, TrackColour, TrackCommand, TrackInterval, TrackPart, TrackVector, TrafficService, Transition, TransponderFault, TransponderMode, TrimDemand, TrimRate, TrimWay, TunerId, TurnBank, Unit, UnitKind, UpdateOutcome, UserCommand, UserFrequencyCommand, UserSymbol, Vertical, VerticalKind, VnavCommand, VnavLimit, WantedSurface, WidestScale, WindView, Word,
    }
    // The altitude alerter, the altimeters and the flight plans keep these to themselves, and are
    // in every state.
    for name in ["Stands", "Exchange", "Apart"] {
        while tracer.check_incomplete_enum(name).is_some() {
            tracer.trace_type_once::<Received>(&samples).unwrap();
        }
    }
    // The leg that is flown and the autopilot are not in every state, and the tracer looks but
    // once into what can be missing.
    while tracer.check_incomplete_enum("Test").is_some() {
        tracer.trace_type_once::<Autopilot>(&samples).unwrap();
    }
    while tracer.check_incomplete_enum("Wish").is_some() {
        tracer.trace_type_once::<Flown>(&samples).unwrap();
    }
    let types = tracer.registry().unwrap();
    // A variant that was seen by its name alone still has a number from the far end.
    for (name, kind) in &types {
        if let ContainerFormat::Enum(variants) = kind {
            let last = variants.keys().next_back().copied();
            assert_eq!(last, Some(variants.len() as u32 - 1), "{name}");
        }
    }
    types
}

/// Both ends must read the same types from the same bytes, down to the last command. When
/// this fails, one of them has changed: raise the version of [`PROTOCOL`], and write the new
/// pair here.
#[test]
fn the_version_goes_up_with_every_change_to_what_is_sent() {
    let types = format!("{:?}", types_on_the_link());
    // FNV-1a.
    let number = types.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(
        (PROTOCOL.version(), number),
        (38, 10_204_474_963_689_272_985)
    );
}
