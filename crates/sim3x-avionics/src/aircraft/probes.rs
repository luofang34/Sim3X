//! The temperature probes of an engine.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::sensed::{CYLINDERS, EngineSensors};

/// Where the temperature of the exhaust is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExhaustProbes {
    /// Behind each of the first so many cylinders.
    Cylinders(u8),
    /// At the inlet of the turbine, for all cylinders together.
    TurbineInlet,
}

/// The temperature probes of an engine, of no more cylinders than the display can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Described")]
pub struct EngineProbes {
    heads: u8,
    exhaust: ExhaustProbes,
}

/// The probes as an aircraft's description has them, before anybody has counted them.
#[derive(Deserialize)]
#[serde(rename = "EngineProbes")]
struct Described {
    heads: u8,
    exhaust: ExhaustProbes,
}

impl TryFrom<Described> for EngineProbes {
    type Error = TooManyCylinders;

    fn try_from(described: Described) -> Result<Self, Self::Error> {
        Self::new(described.heads, described.exhaust)
    }
}

/// An engine has probes on this many cylinders, which are more than the display can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyCylinders(pub u8);

impl fmt::Display for TooManyCylinders {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let measured = self.0;
        write!(
            f,
            "the engine has temperature probes on {measured} cylinders, and the display can show \
             {CYLINDERS}"
        )
    }
}

impl core::error::Error for TooManyCylinders {}

impl EngineProbes {
    /// Both on each of four cylinders.
    pub const FOUR_CYLINDERS: Self = Self {
        heads: 4,
        exhaust: ExhaustProbes::Cylinders(4),
    };

    /// Probes on the first `heads` cylinder heads and those in the `exhaust`.
    ///
    /// # Errors
    ///
    /// [`TooManyCylinders`] if the display cannot show all of them. It would have to leave
    /// some out without a word, and the hottest may be among them.
    pub fn new(heads: u8, exhaust: ExhaustProbes) -> Result<Self, TooManyCylinders> {
        let probes = Self { heads, exhaust };
        let most = heads.max(probes.exhausts());
        if usize::from(most) > CYLINDERS {
            return Err(TooManyCylinders(most));
        }
        Ok(probes)
    }

    /// How many cylinder heads have one, the first ones.
    #[must_use]
    pub const fn heads(&self) -> u8 {
        self.heads
    }

    /// Those in the exhaust.
    #[must_use]
    pub const fn exhaust(&self) -> ExhaustProbes {
        self.exhaust
    }

    /// How many temperatures of the exhaust there are.
    #[must_use]
    pub const fn exhausts(&self) -> u8 {
        match self.exhaust {
            ExhaustProbes::Cylinders(count) => count,
            ExhaustProbes::TurbineInlet => 1,
        }
    }

    /// Whether any temperature is measured.
    #[must_use]
    pub const fn any(&self) -> bool {
        self.heads > 0 || self.exhausts() > 0
    }

    /// What the temperature of the exhaust is called.
    #[must_use]
    pub const fn exhaust_name(&self) -> &'static str {
        match self.exhaust {
            ExhaustProbes::Cylinders(_) => "EGT",
            ExhaustProbes::TurbineInlet => "TIT",
        }
    }

    /// Leaves of `engine` only the temperatures that are measured.
    pub(crate) fn keep_fitted(&self, engine: &mut EngineSensors) {
        let heads = engine.cht_f.iter_mut().skip(self.heads.into());
        let exhausts = engine.egt_f.iter_mut().skip(self.exhausts().into());
        heads.chain(exhausts).for_each(|reading| *reading = None);
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;

    use super::*;

    #[test]
    fn an_engine_with_more_cylinders_than_can_be_shown_is_refused() {
        let six = ExhaustProbes::Cylinders(6);
        assert_eq!(EngineProbes::new(6, six), Err(TooManyCylinders(6)));
        assert_eq!(EngineProbes::new(4, six), Err(TooManyCylinders(6)));
        let turbine = ExhaustProbes::TurbineInlet;
        let refused = EngineProbes::new(6, turbine).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "the engine has temperature probes on 6 cylinders, and the display can show 4"
        );
        assert!(EngineProbes::new(4, turbine).is_ok());
    }

    #[test]
    fn a_description_that_is_read_is_refused_as_well() {
        let four = postcard::to_allocvec(&EngineProbes::FOUR_CYLINDERS).unwrap();
        let read = postcard::from_bytes::<EngineProbes>(&four);
        assert_eq!(read, Ok(EngineProbes::FOUR_CYLINDERS));
        let mut six = four;
        six[0] = 6;
        assert!(postcard::from_bytes::<EngineProbes>(&six).is_err());
    }
}
