//! The windows of the receiver for navigation.

use sim3x_lines::NavChannel;

use super::{CourseView, Ink, Lit, Standby, TimerView, VolumeView, green, waiting};
use crate::choices::Distance;
use crate::memory::{Function, VorInfo};
use crate::navigation::is_range;
use crate::place::Focus;
use crate::radio::SecondRadio;
use crate::settings::Percent;
use crate::text::{LABEL, Text, label};

/// The windows of the receiver for navigation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavView {
    /// A cross lies over the windows: the receiver has failed (RSC-017).
    pub cross: Option<Ink>,
    /// The active channel.
    pub active: Lit<NavChannel>,
    /// The sign that the Morse code is heard, or cannot be.
    pub ident_sign: Option<IdentSign>,
    /// The name of the active station, beneath its frequency at the right (RNV-016).
    pub name: Option<Lit<Text<LABEL>>>,
    /// The bearing to the active station or its radial, if one was chosen.
    pub bearing: Option<Bearing>,
    /// The distance to it, which stands with the bearing.
    pub distance: Option<Lit<Distance>>,
    /// The needle between the two channels, while the standby is listened to.
    pub between: Option<CourseView>,
    /// What stands below the active channel.
    pub lower: Lower,
}

/// The letters of the sign for the Morse code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentSign {
    /// They are 'ID'.
    pub letters: &'static str,
    /// Their colour.
    pub ink: Ink,
    /// They are struck through: the Morse code of the active station is not to be had.
    pub is_struck: bool,
}

/// A direction from the receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bearing {
    /// Its degrees, from 1 to 360. Without a signal that can be used there are none, and three
    /// dashes stand in their place (RNV-028).
    pub degrees: Option<u16>,
    /// Its colour.
    pub ink: Ink,
    /// 'TO' for a bearing to the station, 'FR' for a radial from it.
    pub mark: &'static str,
}

/// What stands below the active frequency for navigation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lower {
    /// The standby.
    Standby {
        /// Its window.
        window: Standby<NavChannel>,
        /// Its radial, while it is listened to.
        radial: Option<Bearing>,
    },
    /// The volume.
    Volume(VolumeView),
    /// The needle of the course.
    Cdi(CourseView),
    /// The timer.
    Timer(TimerView),
}

impl Bearing {
    const fn new(degrees: Option<u16>, mark: &'static str) -> Self {
        Self {
            degrees,
            ink: if degrees.is_some() {
                Ink::Green
            } else {
                Ink::Grey
            },
            mark,
        }
    }
}

impl SecondRadio {
    pub(super) fn nav_view(&self) -> NavView {
        NavView {
            cross: self.inputs.nav_failed.then_some(Ink::Red),
            active: green(self.memory.nav.channels.active),
            ident_sign: self.ident_sign(),
            name: self.station_name(),
            bearing: self.bearing(),
            distance: self.station_distance(),
            between: self.course_between(),
            lower: self.lower(),
        }
    }

    const fn ident_sign(&self) -> Option<IdentSign> {
        let (ink, is_struck) = match (self.session.nav_monitoring, self.session.ident_on) {
            (true, _) => (Ink::Grey, true),
            (false, true) => (Ink::Green, false),
            (false, false) => return None,
        };
        Some(IdentSign {
            letters: "ID",
            ink,
            is_struck,
        })
    }

    /// The name that was decoded goes before the one from the database (RNV-014, RNV-015).
    fn station_name(&self) -> Option<Lit<Text<LABEL>>> {
        if let Some(decoded) = self.decoded() {
            return Some(green(label(decoded, Text::EMPTY, false)));
        }
        self.nav_label(self.memory.nav.channels.active)
            .map(|value| Lit {
                value,
                ink: Ink::White,
            })
    }

    /// With a localizer dashes stand there too, as it gives no bearing; that is assumed.
    fn bearing(&self) -> Option<Bearing> {
        let info = self.memory.vor_info;
        let mark = match info {
            VorInfo::Off => return None,
            VorInfo::To => "TO",
            VorInfo::From => "FR",
        };
        Some(Bearing::new(self.shown_degrees(info), mark))
    }

    /// The distance is that of the database and the position, and only for a range (RNV-026,
    /// RNV-027).
    fn station_distance(&self) -> Option<Lit<Distance>> {
        if self.memory.vor_info == VorInfo::Off || !is_range(self.memory.nav.channels.active) {
            return None;
        }
        let miles = self.known_station()?.distance;
        Some(Lit {
            value: self.memory.choices.distance.of(miles),
            ink: Ink::Magenta,
        })
    }

    /// While the standby is listened to it needs its own place, so the needle stands above it
    /// (190-02766-02, "CDI").
    fn course_between(&self) -> Option<CourseView> {
        let is_shown = self.memory.function == Function::Cdi && self.session.nav_monitoring;
        is_shown.then(|| self.course_view())
    }

    /// The standby stands there too while it has the knob, since it could not be tuned
    /// otherwise, and while it is listened to.
    fn lower(&self) -> Lower {
        let is_monitoring = self.session.nav_monitoring;
        match (self.session.focus, self.memory.function) {
            (Focus::NavVolume, _) => Lower::Volume(VolumeView {
                name: "NAV VOL",
                percent: Percent::of(self.memory.nav.volume),
            }),
            (_, Function::Cdi) if self.session.focus != Focus::Nav && !is_monitoring => {
                Lower::Cdi(self.course_view())
            }
            (_, Function::Timer) if self.session.focus != Focus::Nav && !is_monitoring => {
                Lower::Timer(self.timer_view())
            }
            _ => Lower::Standby {
                window: waiting(
                    self.memory.nav.channels.standby,
                    self.nav_label(self.memory.nav.channels.standby),
                    self.has_knob(Focus::Nav),
                    self.session.nav_turned,
                ),
                radial: is_monitoring.then(|| Bearing::new(self.standby_radial(), "FR")),
            },
        }
    }
}
