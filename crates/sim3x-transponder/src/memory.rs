//! What the unit keeps without its supply.

use serde::{Deserialize, Serialize};
use sim3x_lines::{Code, FlightId, TransponderMode};

use crate::Setup;

/// What the unit keeps while it has no power, beside its settings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// The code (XMM-001, assumed).
    pub code: Code,
    /// The code that the one for visual rules replaced last (XMM-001, assumed).
    pub before_visual: Code,
    /// The mode (XPW-007, assumed).
    pub mode: TransponderMode,
    /// The flight identification (XMM-002).
    pub flight_id: FlightId,
    /// The crew lets positions be broadcast (assumed).
    pub broadcasts: bool,
    /// It was switched off last by its own key, and stays off when its supply comes (assumed).
    pub is_off_by_key: bool,
    /// What was set on its pages.
    #[serde(default)]
    pub pages: PageMemory,
}

/// What the unit keeps of its pages. That each of these outlasts the supply is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageMemory {
    /// The flight identifications that were entered last, the newest one first.
    pub flight_ids: [Option<FlightId>; 4],
    /// Where the trip timer stands, seconds.
    pub trip_s: f64,
    /// By how much the light of the screen is above or below the one for the cockpit, percent.
    pub light_offset: i8,
    /// The same for its contrast.
    pub contrast_offset: i8,
    /// The menu group shown last (0..4).
    #[serde(default)]
    pub group: u8,
    /// The page shown last inside each menu group.
    #[serde(default)]
    pub pages: [u8; 4],
}

impl Default for PageMemory {
    fn default() -> Self {
        Self::NEW
    }
}

impl PageMemory {
    /// Those of a unit that nobody has worked.
    pub const NEW: Self = Self {
        flight_ids: [None; 4],
        trip_s: 0.0,
        light_offset: 0,
        contrast_offset: 0,
        group: 0,
        pages: [0; 4],
    };

    /// `id` has been entered.
    pub(crate) fn enter(&mut self, id: FlightId) {
        let mut next = Some(id);
        for place in &mut self.flight_ids {
            next = core::mem::replace(place, next).filter(|before| *before != id);
            if next.is_none() {
                break;
            }
        }
    }
}

impl Memory {
    /// The memory of a unit with this `setup` that nobody has worked yet, in an aircraft with
    /// this `flight_id`. With no mode known it replies with altitude (XPW-007, assumed).
    pub const fn new(setup: &Setup, flight_id: FlightId) -> Self {
        Self {
            code: setup.visual_code,
            before_visual: setup.visual_code,
            mode: TransponderMode::Altitude,
            flight_id,
            broadcasts: true,
            is_off_by_key: false,
            pages: PageMemory::NEW,
        }
    }
}
