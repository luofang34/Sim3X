//! The navigation source, the course deviation, the vertical deviation and the bearing
//! pointers.

mod named;

use alloc::borrow::ToOwned;
use alloc::string::String;
use libm::sin;
use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_180, wrap_360};
use crate::navdata::{ApproachGuidance, NavDb, NavPoint, PointKind};
use crate::sensed::{NavGuidance, NavSignal, Sensed};

use super::fms::Fms;
use super::selections::Selections;

/// Full-scale deviation of an omnidirectional range, degrees.
const VOR_FULL_DEG: f64 = 10.0;
/// Full-scale deviation of a localizer, degrees.
pub const LOCALIZER_FULL_DEG: f64 = 2.5;
/// Full-scale deviation of a glide slope, degrees.
pub const GLIDESLOPE_FULL_DEG: f64 = 0.7;
/// Distance assumed to a station when neither distance measuring nor the database tells how
/// far it is, nautical miles. Near such a station a few metres look like half a mile.
const ASSUMED_DISTANCE_NM: f64 = 10.0;

/// A localizer the database has farther away than this is another one of the same name than
/// the one that is heard, nautical miles.
const LOCALIZER_HEARD_NM: f64 = 100.0;

/// What the course needle follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NavSource {
    /// The satellite navigator's plan.
    #[default]
    Gps,
    /// The navigation receiver at the index.
    Vloc(u8),
}

impl NavSource {
    /// The next source of the panel: satellite, then each receiver.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Gps => Self::Vloc(0),
            Self::Vloc(0) => Self::Vloc(1),
            Self::Vloc(_) => Self::Gps,
        }
    }
}

/// The change of the source from the satellite course to the localizer of an approach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LocalizerSwitch {
    /// It happens by itself once the localizer leads along the final course.
    #[default]
    Due,
    /// It has happened by itself.
    Automatic,
    /// The crew chose the source while the localizer led already. The choice stays until the
    /// approach is no longer flown.
    ByHand,
}

/// What kind of signal the course needle shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SourceKind {
    /// Satellite navigation.
    #[default]
    Gps,
    /// An omnidirectional range.
    Vor,
    /// A localizer.
    Localizer,
}

/// The sense of the to/from flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToFrom {
    /// The course leads to the station or point.
    To,
    /// The course leads away from it.
    From,
}

/// The course deviation indicator.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Cdi {
    /// The signal's kind.
    pub kind: SourceKind,
    /// The course, degrees magnetic.
    pub course_deg: f64,
    /// Where the course lies, as a fraction of full scale, right positive and not
    /// limited; none while the signal is not received.
    pub right: Option<f64>,
    /// The to/from flag.
    pub flag: Option<ToFrom>,
    /// Distance off the course, nautical miles, right positive.
    pub across_nm: Option<f64>,
    /// Distance to the station of a receiver's course, nautical miles, where it is known.
    pub station_nm: Option<f64>,
    /// The plan has no line here to be on one side of: the course is a heading to fly.
    pub on_heading: bool,
}

impl Cdi {
    /// There is something to follow: a line, or a heading.
    #[must_use]
    pub const fn is_guided(&self) -> bool {
        self.right.is_some() || self.on_heading
    }

    /// The course there is to show, degrees magnetic: a receiver's is the pilot's own, that
    /// of a plan is known only while the plan is being followed.
    #[must_use]
    pub fn course(&self) -> Option<f64> {
        (self.kind != SourceKind::Gps || self.is_guided()).then_some(self.course_deg)
    }
}

/// Which signal the vertical deviation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalKind {
    /// An instrument landing system's glide slope.
    Glideslope,
    /// A satellite approach's glidepath.
    Glidepath,
}

/// The vertical deviation indicator.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vdi {
    /// The signal.
    pub kind: VerticalKind,
    /// Where the path lies as a fraction of full scale, up positive; none while the
    /// signal should be there and is not.
    pub up: Option<f64>,
    /// The signal is not the selected source yet.
    pub preview: bool,
}

/// What a bearing pointer points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BearingSource {
    /// Nothing.
    #[default]
    Off,
    /// The active waypoint.
    Gps,
    /// The station of the navigation receiver at the index.
    Vloc(u8),
    /// The nearest airport.
    NearestAirport,
    /// The best airport within gliding distance.
    BestAirport,
}

/// The airports a bearing pointer can point at.
#[derive(Debug, Clone, Copy)]
pub(super) struct Airports<'a> {
    pub(super) nearest: Option<&'a NavPoint>,
    pub(super) best: Option<&'a NavPoint>,
}

/// What the needles are given beside the sensors and the plan.
#[derive(Debug, Clone, Copy)]
pub(super) struct Around<'a> {
    pub(super) airports: Airports<'a>,
    /// What the receivers are tuned to.
    pub(super) tuned: [SourceKind; 2],
}

/// A bearing pointer's reading.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Bearing {
    /// Magnetic bearing, degrees, when there is one to show.
    pub bearing_deg: Option<f64>,
    /// Identifier or frequency of what it points at.
    pub ident: String,
    /// Distance, nautical miles.
    pub distance_nm: Option<f64>,
}

/// The navigation source and what it shows.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Nav {
    /// The selected source.
    pub source: NavSource,
    /// What the two bearing pointers point at.
    pub bearing_sources: [BearingSource; 2],
    /// The course deviation.
    pub cdi: Cdi,
    /// The course the first receiver receives while the plan is still followed.
    pub ahead: Option<Cdi>,
    /// The vertical deviation.
    pub vdi: Option<Vdi>,
    /// The bearing pointers.
    pub bearings: [Bearing; 2],
    /// The change of the source to the localizer of the approach being flown.
    pub localizer_switch: LocalizerSwitch,
    /// How far the station of each receiver is, nautical miles, where that is known.
    ranges_nm: [Option<f64>; 2],
}

impl Nav {
    /// The crew chooses `source`. A choice made before the localizer leads does not keep the
    /// source from changing itself later; one made after that stays.
    pub(super) fn choose(
        &mut self,
        source: NavSource,
        sensed: &Sensed,
        fms: &Fms,
        db: Option<&dyn NavDb>,
    ) {
        if source == self.source {
            return;
        }
        let changed = self.localizer_switch == LocalizerSwitch::Automatic;
        if changed || db.is_some_and(|db| localizer_leads(sensed, fms, db)) {
            self.localizer_switch = LocalizerSwitch::ByHand;
        }
        self.source = source;
    }

    pub(super) fn step(
        &mut self,
        sensed: &Sensed,
        fms: &Fms,
        selections: &mut Selections,
        variation: f64,
        around: Around<'_>,
    ) {
        let Around { airports, tuned } = around;
        let ranges_nm = self.ranges_nm;
        let mut received = |receiver: usize| {
            let signal = sensed.nav.get(receiver).and_then(Option::as_ref);
            // A localizer has one course; its needle is slewed to it.
            if let Some(NavGuidance::Localizer { course_deg, .. }) = signal.map(|s| s.guidance) {
                selections.set_course(receiver, course_deg);
            }
            let course = selections.course_deg.get(receiver).copied();
            let station_nm = ranges_nm.get(receiver).copied().flatten();
            Cdi {
                kind: tuned.get(receiver).copied().unwrap_or(SourceKind::Vor),
                ..receiver_cdi(signal, course.unwrap_or(360.0), station_nm)
            }
        };
        (self.cdi, self.ahead) = match self.source {
            NavSource::Gps => {
                let ahead = received(0);
                let ahead = ahead.right.is_some().then_some(ahead);
                (gps_cdi(fms, variation), ahead)
            }
            NavSource::Vloc(receiver) => (received(usize::from(receiver)), None),
        };
        self.vdi = self.vertical(sensed, fms);
        let here = sensed.gps.map(|fix| fix.at);
        self.bearings = self.bearing_sources.map(|source| match source {
            BearingSource::Off => Bearing::default(),
            BearingSource::Gps => toward_waypoint(fms, variation),
            BearingSource::Vloc(receiver) => {
                let signal = sensed.nav.get(usize::from(receiver));
                toward_station(signal.and_then(Option::as_ref))
            }
            BearingSource::NearestAirport => toward_airport(airports.nearest, here, variation),
            BearingSource::BestAirport => toward_airport(airports.best, here, variation),
        });
    }

    /// Finds how far the stations of the receivers are.
    pub(super) fn range(&mut self, sensed: &Sensed, db: &dyn NavDb) {
        for (range_nm, signal) in self.ranges_nm.iter_mut().zip(&sensed.nav) {
            *range_nm = signal
                .as_ref()
                .and_then(|signal| station_nm(signal, sensed, db));
        }
    }

    /// Tells how far the stations are that the pointers point at: as for everything else they
    /// point at, from where the satellite receiver has the aircraft.
    pub(super) fn measure(&mut self, sensed: &Sensed, db: &dyn NavDb) {
        for (bearing, source) in self.bearings.iter_mut().zip(self.bearing_sources) {
            if let BearingSource::Vloc(receiver) = source {
                let signal = sensed.nav.get(usize::from(receiver));
                let here = sensed.gps.map(|fix| fix.at);
                let heard = signal.and_then(Option::as_ref).zip(here);
                bearing.distance_nm = heard.and_then(|(signal, here)| {
                    let station = station(signal, here, db)?;
                    Some(here.distance_nm(station.at))
                });
            }
        }
    }

    /// On an approach with a localizer the needle changes to it once the final course is
    /// being flown and the localizer is received, unless the crew wanted it otherwise.
    pub(super) fn switch_to_localizer(&mut self, sensed: &Sensed, fms: &Fms, db: &dyn NavDb) {
        if !flies_by_localizer(fms) {
            self.localizer_switch = LocalizerSwitch::Due;
            return;
        }
        let due = self.localizer_switch == LocalizerSwitch::Due;
        if due && self.source == NavSource::Gps && localizer_leads(sensed, fms, db) {
            self.source = NavSource::Vloc(0);
            self.localizer_switch = LocalizerSwitch::Automatic;
        }
    }

    fn vertical(&self, sensed: &Sensed, fms: &Fms) -> Option<Vdi> {
        let slope = |receiver: usize| match sensed.nav.get(receiver)?.as_ref()?.guidance {
            NavGuidance::Localizer { up_deg, .. } => Some(up_deg),
            NavGuidance::Vor { .. } => None,
        };
        match self.source {
            NavSource::Gps => {
                if fms.glidepath.is_some() || fms.glidepath_lost() {
                    return Some(Vdi {
                        kind: VerticalKind::Glidepath,
                        up: fms.glidepath.map(|path| path.up),
                        preview: false,
                    });
                }
                // The path not yet flown is shown ahead of time: that of the plan's
                // approach, or the glide slope waiting on the tuned localizer.
                if let Some(path) = sensed.gps.and_then(|fix| fms.vertical_ahead(&fix)) {
                    return Some(Vdi {
                        kind: VerticalKind::Glidepath,
                        up: Some(path.up),
                        preview: true,
                    });
                }
                slope(0)?.map(|up| Vdi {
                    kind: VerticalKind::Glideslope,
                    up: Some(up / GLIDESLOPE_FULL_DEG),
                    preview: true,
                })
            }
            // On the frequency of a localizer a glide slope is expected, heard or not.
            NavSource::Vloc(receiver) => (self.cdi.kind == SourceKind::Localizer).then(|| Vdi {
                kind: VerticalKind::Glideslope,
                up: slope(usize::from(receiver))
                    .flatten()
                    .map(|deg| deg / GLIDESLOPE_FULL_DEG),
                preview: false,
            }),
        }
    }
}

/// The final course of an approach with a localizer is being flown.
fn flies_by_localizer(fms: &Fms) -> bool {
    matches!(
        fms.approach_guidance(),
        Some(ApproachGuidance::Ils | ApproachGuidance::Localizer)
    )
}

/// The first receiver has the localizer of the final course being flown, in scale.
fn localizer_leads(sensed: &Sensed, fms: &Fms, db: &dyn NavDb) -> bool {
    let signal = sensed.nav.first().and_then(Option::as_ref);
    let in_scale = signal.is_some_and(|signal| match signal.guidance {
        NavGuidance::Localizer { right_deg, .. } => right_deg.abs() < LOCALIZER_FULL_DEG,
        NavGuidance::Vor { .. } => false,
    });
    in_scale
        && flies_by_localizer(fms)
        && signal.is_some_and(|received| {
            fms.approach().and_then(|loaded| loaded.localizer_khz(db)) == Some(received.khz)
        })
}

fn gps_cdi(fms: &Fms, variation: f64) -> Cdi {
    let Some(guidance) = fms.guidance else {
        return Cdi::default();
    };
    let scale = guidance.full_scale_nm;
    Cdi {
        kind: SourceKind::Gps,
        course_deg: wrap_360(guidance.shown_deg - variation),
        right: guidance.across_nm.map(|right_nm| -right_nm / scale),
        // On a heading there is no line to be on one side of, and no point to come to.
        flag: guidance.across_nm.map(|_| {
            if guidance.to {
                ToFrom::To
            } else {
                ToFrom::From
            }
        }),
        across_nm: guidance.across_nm,
        station_nm: None,
        on_heading: guidance.heading.is_some(),
    }
}

/// How far the station of `signal` is: as distance measuring has it, or by satellite from the
/// place the database has for the antenna of a localizer.
fn station_nm(signal: &NavSignal, sensed: &Sensed, db: &dyn NavDb) -> Option<f64> {
    let by_satellite = || {
        let here = sensed.gps?.at;
        let antenna = match signal.guidance {
            NavGuidance::Localizer { .. } => db.localizer(&signal.ident, here)?,
            NavGuidance::Vor { .. } => return None,
        };
        Some(here.distance_nm(antenna)).filter(|nm| *nm < LOCALIZER_HEARD_NM)
    };
    signal.dme_nm.or_else(by_satellite)
}

fn receiver_cdi(signal: Option<&NavSignal>, course_deg: f64, station_nm: Option<f64>) -> Cdi {
    let Some(signal) = signal else {
        return Cdi {
            kind: SourceKind::Vor,
            course_deg,
            ..Cdi::default()
        };
    };
    let distance = station_nm.unwrap_or(ASSUMED_DISTANCE_NM);
    let across = |right_deg: f64| Some(-sin(right_deg.to_radians()) * distance);
    match signal.guidance {
        NavGuidance::Vor { radial_deg } => {
            let outbound = wrap_180(radial_deg - course_deg);
            let (flag, right_deg) = if outbound.abs() > 90.0 {
                (ToFrom::To, wrap_180(outbound + 180.0))
            } else {
                (ToFrom::From, -outbound)
            };
            Cdi {
                kind: SourceKind::Vor,
                course_deg,
                right: Some(right_deg / VOR_FULL_DEG),
                flag: Some(flag),
                across_nm: across(right_deg),
                station_nm,
                ..Cdi::default()
            }
        }
        NavGuidance::Localizer { right_deg, .. } => Cdi {
            kind: SourceKind::Localizer,
            course_deg,
            right: Some(right_deg / LOCALIZER_FULL_DEG),
            flag: Some(ToFrom::To),
            across_nm: across(right_deg),
            station_nm,
            ..Cdi::default()
        },
    }
}

fn toward_waypoint(fms: &Fms, variation: f64) -> Bearing {
    let (Some(leg), Some(guidance)) = (&fms.leg, fms.guidance) else {
        return Bearing::default();
    };
    Bearing {
        bearing_deg: guidance.bearing_deg.map(|deg| wrap_360(deg - variation)),
        ident: leg.to.ident().to_owned(),
        distance_nm: guidance.distance_nm,
    }
}

fn toward_station(signal: Option<&NavSignal>) -> Bearing {
    match signal.map(|signal| (signal, signal.guidance)) {
        Some((signal, NavGuidance::Vor { radial_deg })) => Bearing {
            bearing_deg: Some(wrap_360(radial_deg + 180.0)),
            ident: signal.ident.clone(),
            distance_nm: None,
        },
        Some((_, NavGuidance::Localizer { .. })) => Bearing {
            ident: "ILS".to_owned(),
            ..Bearing::default()
        },
        None => Bearing::default(),
    }
}

/// The range that is heard, as the database has it.
fn station(signal: &NavSignal, here: LatLon, db: &dyn NavDb) -> Option<NavPoint> {
    if !matches!(signal.guidance, NavGuidance::Vor { .. }) {
        return None;
    }
    let mut called = db.named(&signal.ident, here).into_iter();
    called.find(|p| p.kind == PointKind::Vor && p.khz == Some(signal.khz))
}

fn toward_airport(airport: Option<&NavPoint>, here: Option<LatLon>, variation: f64) -> Bearing {
    let (Some(airport), Some(here)) = (airport, here) else {
        return Bearing::default();
    };
    Bearing {
        bearing_deg: Some(wrap_360(here.course_deg(airport.at) - variation)),
        ident: airport.ident.clone(),
        distance_nm: Some(here.distance_nm(airport.at)),
    }
}
