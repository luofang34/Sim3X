//! What the unit tells the crew.

mod cause;

use core::fmt;

use crate::home::REMINDERS;

/// How many lines the list can have.
const COUNT: usize = Message::ALL.len() + REMINDERS;

/// A message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Message {
    /// The talk key is stuck (NMS-072).
    TalkKeyStuck,
    /// An output for a main flag of the course indicator is off (NMS-017).
    Flag,
    /// The radio for speech is too hot or its supply too low (NMS-019).
    ComWeak,
    /// The radio for speech does not answer (NMS-020).
    ComInoperative,
    /// The radio for speech asks for service (NMS-021).
    ComService,
    /// The module with the configuration cannot be reached (NMS-023).
    ConfigurationModule,
    /// The display is too hot (NMS-024).
    Hot,
    /// The fan does not turn as it should (NMS-025).
    Fan,
    /// The card in the slot cannot be read (NMS-032).
    CardError,
    /// The card was taken out (NMS-033).
    CardRemoved,
    /// What the crew had set is lost (NMS-034).
    DataLost,
    /// No heading arrives (NMS-035).
    Heading,
    /// No pressure altitude arrives (NMS-036).
    PressureAltitude,
    /// The receiver for the glide slope does not answer (NMS-045).
    GlideslopeFailed,
    /// The receiver for the glide slope asks for service (NMS-046).
    GlideslopeService,
    /// The position is wrong (NMS-047).
    ErroneousPosition,
    /// There are not enough satellites (NMS-048).
    TooFewSatellites,
    /// The receiver for satellites does not answer (NMS-049).
    ReceiverFailed,
    /// The receiver for satellites asks for service (NMS-050).
    ReceiverService,
    /// The battery of the receiver's clock is low (NMS-051).
    ClockBattery,
    /// The first position takes longer than usual (NMS-052).
    SearchingSky,
    /// The calibration of the unit is lost (NMS-053).
    Calibration,
    /// The card inside the unit has an error (NMS-055).
    InnerCardError,
    /// The card inside the unit has failed or is gone (NMS-056).
    InnerCardRemoved,
    /// The key for a direct course is stuck (NMS-057).
    DirectToStuck,
    /// The HOME key is stuck (NMS-058).
    HomeStuck,
    /// The press of the small knob is stuck (NMS-059).
    SmallKnobStuck,
    /// The press of the volume knob is stuck (NMS-060).
    VolumeKnobStuck,
    /// The integrity of the position is not sure (NMS-062).
    LossOfIntegrity,
    /// The variation is not to be relied on here (NMS-064).
    Variation,
    /// Angles are counted from the variation of the crew (NMS-065).
    AngleUser,
    /// Angles are counted from true north (NMS-066).
    AngleTrue,
    /// The receiver for navigation does not answer (NMS-085).
    NavFailed,
    /// The receiver for navigation asks for service (NMS-086).
    NavService,
    /// The course beside the plan ends (190-01004-03 Rev. P, sec. 4.3.5).
    ParallelEnds,
    /// It ends because the next leg is of a type that has none (190-01004-03 Rev. P, sec. 17).
    ParallelLeg,
    /// It ends because the plan turns by more than 120 degrees (190-01004-03 Rev. P, sec. 17).
    ParallelTurn,
    /// It ends because the approach begins (190-01004-03 Rev. P, sec. 17).
    ParallelApproach,
    /// The crew expected to be cleared on from its hold by now (190-01004-03 Rev. P, sec. 5.8).
    HoldExpired,
    /// The timer has counted down (190-01004-03 Rev. P, sec. 17).
    TimerExpired,
    /// The descent that the crew plans has to begin soon (sec. 16, "VCALC").
    DescentNear,
    /// The aircraft is near the altitude at which that ends (sec. 14.1.7).
    TargetAltitude,
    /// The aircraft is in an airspace whose alerts are on (190-01004-03 Rev. P, sec. 12.8).
    AirspaceInside,
    /// It enters one within ten minutes and is near it (190-01004-03 Rev. P, sec. 12.8).
    AirspaceAheadAndNear,
    /// It enters one within ten minutes (190-01004-03 Rev. P, sec. 12.8).
    AirspaceAhead,
    /// It is near one (190-01004-03 Rev. P, sec. 12.8).
    AirspaceNear,
    /// The display has shared a plan, and the crew does not let the unit fly those
    /// (190-01004-03 Rev. P, sec. 16).
    PlansOff,
    /// The display that shares its plans is gone (190-01004-03 Rev. P, sec. 16).
    PlansLost,
}

/// Words with a place for the short name of the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    words: &'static str,
    name: &'static str,
}

/// Where the name stands.
const NAME: &str = "{}";

impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.words.split_once(NAME) {
            Some((before, after)) => write!(f, "{before}{}{after}", self.name),
            None => f.write_str(self.words),
        }
    }
}

impl Message {
    /// Every message.
    pub const ALL: [Self; 48] = [
        Self::TalkKeyStuck,
        Self::Flag,
        Self::ComWeak,
        Self::ComInoperative,
        Self::ComService,
        Self::ConfigurationModule,
        Self::Hot,
        Self::Fan,
        Self::CardError,
        Self::CardRemoved,
        Self::DataLost,
        Self::Heading,
        Self::PressureAltitude,
        Self::GlideslopeFailed,
        Self::GlideslopeService,
        Self::ErroneousPosition,
        Self::TooFewSatellites,
        Self::ReceiverFailed,
        Self::ReceiverService,
        Self::ClockBattery,
        Self::SearchingSky,
        Self::Calibration,
        Self::InnerCardError,
        Self::InnerCardRemoved,
        Self::DirectToStuck,
        Self::HomeStuck,
        Self::SmallKnobStuck,
        Self::VolumeKnobStuck,
        Self::LossOfIntegrity,
        Self::Variation,
        Self::AngleUser,
        Self::AngleTrue,
        Self::NavFailed,
        Self::NavService,
        Self::ParallelEnds,
        Self::ParallelLeg,
        Self::ParallelTurn,
        Self::ParallelApproach,
        Self::HoldExpired,
        Self::TimerExpired,
        Self::DescentNear,
        Self::TargetAltitude,
        Self::AirspaceInside,
        Self::AirspaceAheadAndNear,
        Self::AirspaceAhead,
        Self::AirspaceNear,
        Self::PlansOff,
        Self::PlansLost,
    ];

    /// Its title, for a unit that is called `name` (NMS-005).
    pub const fn title(self, name: &'static str) -> Named {
        let words = match self {
            Self::AngleUser | Self::AngleTrue => "NAV ANGLE",
            Self::TalkKeyStuck => "REMOTE KEY STUCK",
            Self::Flag => "CDI/HSI FLAG",
            Self::ComWeak | Self::ComInoperative | Self::ComService => "COM RADIO",
            Self::ConfigurationModule => "CONFIGURATION MODULE",
            Self::Hot => "COOLING",
            Self::Fan => "COOLING FAN",
            Self::CardError => "DATACARD ERROR",
            Self::CardRemoved => "DATACARD REMOVED",
            Self::DataLost => "DATA LOST",
            Self::Heading | Self::PressureAltitude => "DATA SOURCE",
            Self::GlideslopeFailed | Self::GlideslopeService => "GLIDESLOPE",
            Self::ErroneousPosition | Self::TooFewSatellites => "GPS NAVIGATION LOST",
            Self::ReceiverFailed | Self::ReceiverService | Self::ClockBattery => "GPS RECEIVER",
            Self::SearchingSky => "GPS SEARCHING SKY",
            Self::Calibration => "{}",
            Self::InnerCardError => "INTERNAL SD CARD ERROR",
            Self::InnerCardRemoved => "INTERNAL SD CARD REMOVED",
            Self::DirectToStuck | Self::HomeStuck => "KEY STUCK",
            Self::SmallKnobStuck | Self::VolumeKnobStuck => "KNOB STUCK",
            Self::LossOfIntegrity => "LOSS OF INTEGRITY (LOI)",
            Self::Variation => "MAGNETIC VARIATION",
            Self::NavFailed | Self::NavService => "VLOC RECEIVER",
            Self::ParallelEnds
            | Self::ParallelLeg
            | Self::ParallelTurn
            | Self::ParallelApproach => "PARALLEL TRACK",
            Self::HoldExpired => "HOLD EXPIRED",
            Self::TimerExpired => "TIMER",
            Self::DescentNear | Self::TargetAltitude => "VERTICAL CALCULATOR",
            Self::AirspaceInside
            | Self::AirspaceAheadAndNear
            | Self::AirspaceAhead
            | Self::AirspaceNear => "AIRSPACE ALERT",
            Self::PlansOff | Self::PlansLost => "FLIGHT PLAN IMPORT",
        };
        Named { words, name }
    }

    /// The text under the title. The words are ours; what they say and ask of the crew is sourced
    /// (NMS-005).
    pub const fn text(self, name: &'static str) -> Named {
        let words = match self {
            Self::AngleUser => "Courses and bearings use your own variation (U).",
            Self::AngleTrue => "Courses and bearings count from true north (T).",
            Self::TalkKeyStuck => "The talk key stays pressed. It is ignored until let go.",
            Self::Flag => "A main flag of the CDI/HSI does not work.",
            Self::ComWeak => "Com too hot or its supply too low. It sends with less power.",
            Self::ComInoperative => "The com radio does not answer and may not work.",
            Self::ComService => "Have the com radio serviced.",
            Self::ConfigurationModule => "Have the {} configuration module serviced.",
            Self::Hot => "{} too hot. The display is dimmed.",
            Self::Fan => "The fan does not turn as it should.",
            Self::CardError => "The SD card cannot be read.",
            Self::CardRemoved => "Put the SD card back in.",
            Self::DataLost => "Your stored data are gone. Check every setting.",
            Self::Heading => "{} receives no heading. Check its source and the connection.",
            Self::PressureAltitude => {
                "{} receives no pressure altitude. Check its source and the connection."
            }
            Self::GlideslopeFailed => "The glideslope receiver does not work.",
            Self::GlideslopeService => "Have the glideslope receiver serviced.",
            Self::ErroneousPosition => "The position is wrong. Navigate by other means.",
            Self::TooFewSatellites => "Satellites too few. Navigate by other means.",
            Self::ReceiverFailed => {
                "The GPS receiver does not work. Have its antenna cable checked for a short."
            }
            Self::ReceiverService => "Have the GPS receiver serviced.",
            Self::ClockBattery => "The battery of the clock is nearly empty.",
            Self::SearchingSky => "No position yet. The GPS antenna needs a clear view of the sky.",
            Self::Calibration | Self::InnerCardError | Self::InnerCardRemoved => {
                "Have {} serviced."
            }
            Self::DirectToStuck => "The Direct-To key stays pressed.",
            Self::HomeStuck => "The HOME key stays pressed.",
            Self::SmallKnobStuck => "The small knob stays pressed.",
            Self::VolumeKnobStuck => "The volume knob stays pressed.",
            Self::LossOfIntegrity => {
                "The GPS position is not assured. Compare it with other means."
            }
            Self::Variation => "The variation is unsure here. Check every course.",
            Self::NavFailed => "The navigation receiver does not work.",
            Self::NavService => "Have the navigation receiver serviced.",
            Self::ParallelEnds => "Parallel offset terminating.",
            Self::ParallelLeg => "No parallel track along this type of leg.",
            Self::ParallelTurn => "No parallel track round a turn of more than 120 degrees.",
            Self::ParallelApproach => "No parallel track on an approach.",
            Self::HoldExpired => "Holding EFC time has expired.",
            Self::TimerExpired => "The generic timer has counted down.",
            Self::DescentNear => "The descent has to begin within a minute.",
            Self::TargetAltitude => "The target altitude is near.",
            Self::AirspaceInside => "The aircraft is in an airspace.",
            Self::AirspaceAheadAndNear => {
                "An airspace is less than 2 NM away and entered within 10 minutes."
            }
            Self::AirspaceAhead => "An airspace is entered within 10 minutes.",
            Self::AirspaceNear => "An airspace is less than 2 NM away.",
            Self::PlansOff => {
                "The display shares a plan. Turn External FPL XFILL on in the System Setup."
            }
            Self::PlansLost => "The display does not answer. No plan comes from there.",
        };
        Named { words, name }
    }
}

/// What the crew is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Told {
    /// The unit tells it.
    Unit(Message),
    /// The crew has written it for itself. The unit keeps it in this place.
    Crew(u8),
}

impl Told {
    /// All that there can be. Those that come in the same moment stand in the list in this order;
    /// that is assumed.
    fn all() -> impl Iterator<Item = Self> {
        let of_the_crew = (0..).take(REMINDERS).map(Self::Crew);
        Message::ALL.into_iter().map(Self::Unit).chain(of_the_crew)
    }
}

/// A message in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Listed {
    told: Told,
    is_read: bool,
}

/// The messages that hold, the newest first (NMS-008, assumed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Messages {
    places: [Option<Listed>; COUNT],
}

impl Messages {
    pub(crate) const NONE: Self = Self {
        places: [None; COUNT],
    };

    /// Those that `hold` now: new ones come to the top, unread, and those whose cause is over
    /// go (NMS-007, assumed).
    pub(crate) fn follow(&mut self, holds: impl Fn(Told) -> bool) {
        let before = self.places;
        let was_there = |told: Told| before.iter().flatten().any(|old| old.told == told);
        let new = Told::all()
            .filter(|told| !was_there(*told))
            .map(|told| Listed {
                told,
                is_read: false,
            });
        let all = new.chain(before.iter().flatten().copied());
        let mut holding = all.filter(|listed| holds(listed.told));
        for place in &mut self.places {
            *place = holding.next();
        }
    }

    /// The list is shown (NMS-006).
    pub(crate) fn read(&mut self) {
        for listed in self.places.iter_mut().flatten() {
            listed.is_read = true;
        }
    }

    pub(crate) fn has_unread(&self) -> bool {
        self.iter().any(|listed| !listed.is_read)
    }

    pub(crate) fn count(&self) -> usize {
        self.iter().count()
    }

    pub(crate) fn from(&self, first: usize) -> impl Iterator<Item = Told> {
        self.iter().skip(first).map(|listed| listed.told)
    }

    /// The places of those messages of the crew that it has read.
    pub(crate) fn read_by_crew(&self) -> impl Iterator<Item = usize> {
        self.iter().filter_map(|listed| match listed.told {
            Told::Crew(place) if listed.is_read => Some(usize::from(place)),
            Told::Crew(_) | Told::Unit(_) => None,
        })
    }

    fn iter(&self) -> impl Iterator<Item = &Listed> {
        self.places.iter().flatten()
    }
}
