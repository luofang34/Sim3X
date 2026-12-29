//! The pages that are lines, each with a name and what holds there.

use sim3x_lines::Refused;

use crate::place::moved;
use crate::radio::SecondRadio;

/// A page of lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// What the soft keys do (190-02766-02, "Assign Soft Key Shortcuts").
    SoftKeys,
    /// What numbers are given in ("Customize Unit Settings").
    Units,
    /// How light the screen is ("Adjust Display Brightness").
    Backlight,
    /// The database in use ("View Database Information").
    Database,
    /// What the unit is ("View System Information").
    SystemInfo,
    /// How the radio for speech does ("View COM Status").
    ComStatus,
}

/// A line of such a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// What the upper soft key does.
    TopKey,
    /// What the lower one does.
    BottomKey,
    /// What distances are given in.
    Distance,
    /// What the light of the screen goes by.
    LightSource,
    /// How light it is.
    LightLevel,
    /// How far the crew has moved that.
    LightOffset,
    /// The cycle of the database.
    Cycle,
    /// What it covers.
    Region,
    /// The day from which on it is good.
    Effective,
    /// The day on which it ends.
    Expires,
    /// The number of the unit.
    SerialNumber,
    /// The name of its system.
    SystemId,
    /// Its software.
    Version,
    /// The noise of the receiver.
    ReceiverNoise,
    /// The power of the transmitter.
    TransmitPower,
}

impl Sheet {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SoftKeys => "Softkey Settings",
            Self::Units => "Units",
            Self::Backlight => "Backlight",
            Self::Database => "Database",
            Self::SystemInfo => "System Info",
            Self::ComStatus => "COM Status",
        }
    }

    /// Its lines, from above.
    pub const fn lines(self) -> &'static [Line] {
        match self {
            Self::SoftKeys => &[Line::TopKey, Line::BottomKey],
            Self::Units => &[Line::Distance],
            Self::Backlight => &[Line::LightSource, Line::LightLevel, Line::LightOffset],
            Self::Database => &[Line::Cycle, Line::Region, Line::Effective, Line::Expires],
            Self::SystemInfo => &[Line::SerialNumber, Line::SystemId, Line::Version],
            Self::ComStatus => &[Line::ReceiverNoise, Line::TransmitPower],
        }
    }

    /// Those that the knob can change.
    pub(crate) fn changeable(self) -> impl Iterator<Item = Line> {
        self.lines()
            .iter()
            .copied()
            .filter(|line| line.can_change())
    }
}

impl Line {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TopKey => "Top Key",
            Self::BottomKey => "Bottom Key",
            Self::Distance => "Distance",
            Self::LightSource => "Source",
            Self::LightLevel => "Level",
            Self::LightOffset => "Offset",
            Self::Cycle => "Cycle",
            Self::Region => "Region",
            Self::Effective => "Eff Date",
            Self::Expires => "Exp Date",
            Self::SerialNumber => "Serial Number",
            Self::SystemId => "System ID",
            Self::Version => "SW Version",
            Self::ReceiverNoise => "RX Noise",
            Self::TransmitPower => "TX Power",
        }
    }

    /// Whether the crew can change what holds there.
    pub const fn can_change(self) -> bool {
        matches!(
            self,
            Self::TopKey | Self::BottomKey | Self::Distance | Self::LightOffset
        )
    }
}

impl SecondRadio {
    /// The outer part of the knob goes through the lines that can be changed, and the inner one
    /// changes the marked one.
    pub(crate) fn turn_sheet(
        &mut self,
        (sheet, place): (Sheet, usize),
        clicks: i32,
        is_outer: bool,
    ) -> Result<(), Refused> {
        let line = sheet.changeable().nth(place);
        let line = line.ok_or(Refused::KeyInhibited)?;
        if is_outer {
            let to = moved(place, clicks, sheet.changeable().count());
            self.session
                .pages
                .open(crate::place::Opened::Sheet(sheet, to));
            return Ok(());
        }
        let choices = &mut self.memory.choices;
        match line {
            Line::Distance => choices.turn_distance(clicks),
            Line::TopKey => choices.turn_key(true, clicks),
            Line::BottomKey => choices.turn_key(false, clicks),
            Line::LightOffset => choices.turn_light(clicks),
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// Whether the page is open that says which database is in use.
    pub fn wants_edition(&self) -> bool {
        self.is_working()
            && matches!(
                self.session.pages.top(),
                crate::place::Page::Sheet {
                    sheet: Sheet::Database,
                    ..
                }
            )
    }
}
