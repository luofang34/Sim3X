//! The kinds of leg a navigation database has, each called by the two letters it is
//! published with.

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;

use super::{About, By, End, Fix, Leg, Length, Path, Side};

/// The two letters of a leg: how it is flown, and what ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Code {
    /// Initial fix.
    If,
    /// Track to a fix.
    Tf,
    /// Direct to a fix.
    Df,
    /// Course to a fix.
    Cf,
    /// Course to an altitude.
    Ca,
    /// Course to a distance.
    Cd,
    /// Course to an intercept.
    Ci,
    /// Course to a radial.
    Cr,
    /// Course from a fix to an altitude.
    Fa,
    /// Course from a fix for a distance.
    Fc,
    /// Course from a fix to a distance from a station.
    Fd,
    /// Course from a fix until the crew ends it.
    Fm,
    /// Heading to an altitude.
    Va,
    /// Heading to a distance.
    Vd,
    /// Heading to an intercept.
    Vi,
    /// Heading until the crew ends it.
    Vm,
    /// Heading to a radial.
    Vr,
    /// Arc about a station to a fix.
    Af,
    /// Arc of a given radius to a fix.
    Rf,
    /// Hold to an altitude.
    Ha,
    /// Hold once round to the fix.
    Hf,
    /// Hold until the crew ends it.
    Hm,
    /// Procedure turn.
    Pi,
}

impl Code {
    /// All of them.
    pub const ALL: [Self; 23] = [
        Self::If,
        Self::Tf,
        Self::Df,
        Self::Cf,
        Self::Ca,
        Self::Cd,
        Self::Ci,
        Self::Cr,
        Self::Fa,
        Self::Fc,
        Self::Fd,
        Self::Fm,
        Self::Va,
        Self::Vd,
        Self::Vi,
        Self::Vm,
        Self::Vr,
        Self::Af,
        Self::Rf,
        Self::Ha,
        Self::Hf,
        Self::Hm,
        Self::Pi,
    ];

    /// Its two letters.
    #[must_use]
    pub const fn letters(self) -> &'static str {
        match self {
            Self::If => "IF",
            Self::Tf => "TF",
            Self::Df => "DF",
            Self::Cf => "CF",
            Self::Ca => "CA",
            Self::Cd => "CD",
            Self::Ci => "CI",
            Self::Cr => "CR",
            Self::Fa => "FA",
            Self::Fc => "FC",
            Self::Fd => "FD",
            Self::Fm => "FM",
            Self::Va => "VA",
            Self::Vd => "VD",
            Self::Vi => "VI",
            Self::Vm => "VM",
            Self::Vr => "VR",
            Self::Af => "AF",
            Self::Rf => "RF",
            Self::Ha => "HA",
            Self::Hf => "HF",
            Self::Hm => "HM",
            Self::Pi => "PI",
        }
    }

    /// The one published as `letters`.
    #[must_use]
    pub fn of(letters: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|code| code.letters() == letters)
    }
}

/// What a database gives for a leg, all directions true.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Given {
    /// The fix.
    pub fix: Option<Fix>,
    /// Course or heading, degrees.
    pub course_deg: Option<f64>,
    /// The way it turns.
    pub turn: Option<Side>,
    /// Its length, that of a hold's straight parts, or the distance from the station that
    /// ends it.
    pub length: Option<Length>,
    /// The station it is measured from.
    pub station: Option<LatLon>,
    /// Whether that station stands on the airport the leg leaves, so that its distance counts
    /// on the way out only.
    pub outbound: bool,
    /// Bearing from the station, degrees.
    pub bearing_deg: Option<f64>,
    /// The centre of its arc.
    pub centre: Option<LatLon>,
    /// The altitude that ends it, feet.
    pub altitude_ft: Option<f64>,
}

/// What a leg of a kind cannot be made without, and what was not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LegFault {
    /// Its fix.
    Fix,
    /// Its course or heading.
    Course,
    /// The way it turns.
    Turn,
    /// Its length.
    Length,
    /// The station it is measured from.
    Station,
    /// The bearing from that station.
    Bearing,
    /// The centre of its arc.
    Centre,
    /// The altitude that ends it.
    Altitude,
}

impl Given {
    fn fix(&self) -> Result<Fix, LegFault> {
        self.fix.clone().ok_or(LegFault::Fix)
    }

    fn course(&self) -> Result<f64, LegFault> {
        self.course_deg.ok_or(LegFault::Course)
    }

    fn turn(&self) -> Result<Side, LegFault> {
        self.turn.ok_or(LegFault::Turn)
    }

    fn altitude(&self) -> Result<End, LegFault> {
        let ft = self.altitude_ft.ok_or(LegFault::Altitude)?;
        Ok(End::Altitude(ft))
    }

    fn length(&self) -> Result<Length, LegFault> {
        self.length.ok_or(LegFault::Length)
    }

    fn length_nm(&self) -> Result<f64, LegFault> {
        match self.length()? {
            Length::Distance(nm) => Ok(nm),
            Length::Time(_) => Err(LegFault::Length),
        }
    }

    fn distance(&self) -> Result<End, LegFault> {
        Ok(End::Distance {
            station: self.station.ok_or(LegFault::Station)?,
            nm: self.length_nm()?,
            outbound: self.outbound,
        })
    }

    fn radial(&self) -> Result<End, LegFault> {
        Ok(End::Radial {
            station: self.station.ok_or(LegFault::Station)?,
            deg: self.bearing_deg.ok_or(LegFault::Bearing)?,
        })
    }

    fn hold(&self) -> Result<Path, LegFault> {
        Ok(Path::Hold {
            inbound_deg: self.course()?,
            turn: self.turn()?,
            length: self.length()?,
        })
    }

    /// How a leg of the kind `code` is flown.
    fn path(&self, code: Code) -> Result<Path, LegFault> {
        let course = |by| {
            Ok(Path::Course {
                deg: self.course()?,
                by,
            })
        };
        match code {
            Code::If => Ok(Path::Start),
            Code::Tf => Ok(Path::Track),
            Code::Df => Ok(Path::Direct),
            Code::Cf => course(By::To),
            Code::Ca | Code::Cd | Code::Ci | Code::Cr => course(By::Here),
            Code::Fa | Code::Fc | Code::Fd | Code::Fm => course(By::From),
            Code::Va | Code::Vd | Code::Vi | Code::Vm | Code::Vr => Ok(Path::Heading {
                deg: self.course()?,
            }),
            Code::Af => Ok(Path::Arc {
                about: About::Station,
                centre: self.station.ok_or(LegFault::Station)?,
                turn: self.turn()?,
            }),
            Code::Rf => Ok(Path::Arc {
                about: About::Point,
                centre: self.centre.ok_or(LegFault::Centre)?,
                turn: self.turn()?,
            }),
            Code::Ha | Code::Hf | Code::Hm => self.hold(),
            Code::Pi => Ok(Path::Reversal {
                barb_deg: self.course()?,
                turn: self.turn()?,
                within_nm: self.length_nm()?,
            }),
        }
    }

    /// What ends a leg of the kind `code`.
    fn end(&self, code: Code) -> Result<End, LegFault> {
        match code {
            Code::If | Code::Tf | Code::Df | Code::Cf | Code::Af | Code::Rf | Code::Hf => {
                Ok(End::Fix)
            }
            Code::Ca | Code::Fa | Code::Va | Code::Ha => self.altitude(),
            Code::Cd | Code::Fd | Code::Vd => self.distance(),
            Code::Cr | Code::Vr => self.radial(),
            Code::Ci | Code::Vi | Code::Pi => Ok(End::NextLeg),
            Code::Fc => Ok(End::Length(self.length_nm()?)),
            Code::Fm | Code::Vm | Code::Hm => Ok(End::Crew),
        }
    }
}

impl Leg {
    /// The leg published as `code` with what the database gives for it.
    ///
    /// # Errors
    ///
    /// What such a leg needs and was not given.
    pub fn coded(code: Code, given: &Given) -> Result<Self, LegFault> {
        let mut leg = Self::new(given.path(code)?, given.end(code)?, None);
        leg.fix = match code {
            // A fix published with a leg that has no use for one is where it begins, which
            // the leg before says already.
            Code::Ca | Code::Cd | Code::Ci | Code::Cr => None,
            Code::Va | Code::Vd | Code::Vi | Code::Vm | Code::Vr => given.fix.clone(),
            _ => Some(given.fix()?),
        };
        // The turn of an arc, a hold and a procedure turn is that of the pattern.
        let pattern = matches!(
            leg.path,
            Path::Arc { .. } | Path::Hold { .. } | Path::Reversal { .. }
        );
        leg.turn = given.turn.filter(|_| !pattern);
        Ok(leg)
    }

    /// The two letters it would be published with.
    #[must_use]
    pub const fn code(&self) -> Code {
        match (&self.path, &self.end) {
            (Path::Start, _) => Code::If,
            (Path::Track, _) => Code::Tf,
            (Path::Direct, _) => Code::Df,
            (
                Path::Arc {
                    about: About::Station,
                    ..
                },
                _,
            ) => Code::Af,
            (Path::Arc { .. }, _) => Code::Rf,
            (Path::Hold { .. }, End::Altitude(_)) => Code::Ha,
            (Path::Hold { .. }, End::Fix) => Code::Hf,
            (Path::Hold { .. }, _) => Code::Hm,
            (Path::Reversal { .. }, _) => Code::Pi,
            (Path::Course { by: By::To, .. }, _) => Code::Cf,
            (Path::Course { by: By::From, .. }, end) => match end {
                End::Altitude(_) => Code::Fa,
                End::Length(_) => Code::Fc,
                End::Distance { .. } => Code::Fd,
                _ => Code::Fm,
            },
            (Path::Course { .. }, end) => match end {
                End::Altitude(_) => Code::Ca,
                End::Distance { .. } => Code::Cd,
                End::Radial { .. } => Code::Cr,
                _ => Code::Ci,
            },
            (Path::Heading { .. }, end) => match end {
                End::Altitude(_) => Code::Va,
                End::Distance { .. } => Code::Vd,
                End::Radial { .. } => Code::Vr,
                End::NextLeg => Code::Vi,
                _ => Code::Vm,
            },
        }
    }
}
