//! The watch over an altitude that is to be kept (190-01499-00 Rev. H, sec. 3.3).

/// How the watch stands. The altitudes are pressure altitudes, feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Monitor {
    /// It is off.
    Off,
    /// The aircraft is within the limit of `kept_ft`.
    Keeping { kept_ft: f64 },
    /// It has just gone beyond, and the screen has said so for `for_s`.
    Leaving { kept_ft: f64, for_s: f64 },
    /// It is beyond, and the page of the watch is shown; until that `is_seen` it flashes.
    Left { kept_ft: f64, is_seen: bool },
}

impl Monitor {
    /// How far the aircraft at `altitude_ft` is from the altitude it is to keep, if the watch is
    /// on and the altitude is known.
    pub(crate) fn deviation_ft(self, altitude_ft: Option<f64>) -> Option<f64> {
        Some(altitude_ft? - self.kept_ft()?)
    }

    const fn kept_ft(self) -> Option<f64> {
        match self {
            Self::Off => None,
            Self::Keeping { kept_ft }
            | Self::Leaving { kept_ft, .. }
            | Self::Left { kept_ft, .. } => Some(kept_ft),
        }
    }

    /// Whether it says that the altitude is being left, over whatever page there is.
    pub(crate) const fn is_leaving(self) -> bool {
        matches!(self, Self::Leaving { .. })
    }

    /// Whether what it says flashes.
    pub(crate) const fn flashes(self) -> bool {
        matches!(
            self,
            Self::Leaving { .. } | Self::Left { is_seen: false, .. }
        )
    }

    /// Ends the flashing.
    pub(crate) const fn see(&mut self) {
        if let Self::Leaving { kept_ft, .. } | Self::Left { kept_ft, .. } = *self {
            *self = Self::Left {
                kept_ft,
                is_seen: true,
            };
        }
    }

    /// Goes on by `dt_s` at `altitude_ft`, and says whether its page is to be shown now. Without
    /// an altitude it neither finds the aircraft gone nor back.
    pub(crate) fn pass(
        &mut self,
        altitude_ft: Option<f64>,
        dt_s: f64,
        limits: &MonitorLimits,
    ) -> bool {
        let away_ft = self.deviation_ft(altitude_ft).map(f64::abs);
        match *self {
            Self::Keeping { kept_ft } if away_ft.is_some_and(|away| away >= limits.away_ft) => {
                *self = Self::Leaving {
                    kept_ft,
                    for_s: 0.0,
                };
                false
            }
            Self::Leaving { kept_ft, for_s } => {
                let for_s = for_s + dt_s;
                let is_said = for_s >= limits.said_s;
                *self = if is_said {
                    Self::Left {
                        kept_ft,
                        is_seen: false,
                    }
                } else {
                    Self::Leaving { kept_ft, for_s }
                };
                is_said
            }
            Self::Left { kept_ft, .. } if away_ft.is_some_and(|away| away < limits.away_ft) => {
                *self = Self::Keeping { kept_ft };
                false
            }
            _ => false,
        }
    }
}

/// The limits of the watch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorLimits {
    /// How far the aircraft may be from the altitude that it keeps, feet. The installer can set
    /// it.
    pub away_ft: f64,
    /// How long the screen says that the altitude is being left before it shows the page,
    /// seconds.
    pub said_s: f64,
}

/// Those of the guide.
impl Default for MonitorLimits {
    fn default() -> Self {
        Self {
            away_ft: 250.0,
            said_s: 2.0,
        }
    }
}
