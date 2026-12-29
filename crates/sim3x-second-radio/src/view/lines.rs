//! The pages of lines on the screen.

use crate::choices::{LightOffset, Shortcut};
use crate::lines::{Line, Sheet};
use crate::radio::SecondRadio;
use crate::settings::Percent;
use crate::text::Text;

/// How many lines a page has at most.
pub const LINES: usize = 4;

/// A page of lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetView {
    /// Which.
    pub sheet: Sheet,
    /// Its lines, from above, each with what holds there. Where that is not to be had there is
    /// none.
    pub lines: [Option<(Line, Option<Fact>)>; LINES],
    /// The line that the knob changes.
    pub marked: Option<Line>,
}

/// What stands in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    /// A word of the unit.
    Word(&'static str),
    /// What somebody has told it.
    Told(Text<24>),
    /// How light the screen is.
    Level(Percent),
    /// How far that was moved.
    Offset(LightOffset),
    /// Watts.
    Watts(u8),
}

impl SecondRadio {
    pub(super) fn sheet_view(&self, sheet: Sheet, place: usize) -> SheetView {
        let mut lines = [None; LINES];
        for (to, line) in lines.iter_mut().zip(sheet.lines()) {
            *to = Some((*line, self.fact(*line)));
        }
        SheetView {
            sheet,
            lines,
            marked: sheet.changeable().nth(place),
        }
    }

    fn fact(&self, line: Line) -> Option<Fact> {
        let choices = &self.memory.choices;
        let [top, bottom] = choices.soft_keys.map(Shortcut::as_str);
        let edition = self.inputs.edition.filter(|_| !self.inputs.lacks_database);
        Some(match line {
            Line::TopKey => Fact::Word(top),
            Line::BottomKey => Fact::Word(bottom),
            Line::Distance => Fact::Word(choices.distance.as_str()),
            Line::LightSource => {
                self.inputs.cockpit_light?;
                Fact::Word("Photocell")
            }
            Line::LightLevel => Fact::Level(Percent::new((self.light()? * 100.0 + 0.5) as u8)),
            Line::LightOffset => Fact::Offset(choices.light),
            Line::Cycle => Fact::Told(edition?.cycle),
            Line::Region => Fact::Told(edition?.region),
            Line::Effective => Fact::Told(edition?.effective),
            Line::Expires => Fact::Told(edition?.expires),
            // This one has no number, and nothing measures the noise of its receiver.
            Line::SerialNumber | Line::SystemId | Line::ReceiverNoise => return None,
            Line::Version => Fact::Word(env!("CARGO_PKG_VERSION")),
            Line::TransmitPower => Fact::Watts(self.watts() as u8),
        })
    }
}
