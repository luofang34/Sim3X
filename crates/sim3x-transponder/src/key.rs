//! What is asked of the unit.

use sim3x_lines::{TransponderMode, TransponderRequest};

/// A key on the front of the unit, as it goes down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Switches the unit off. A short press is enough (XPW-005, assumed).
    Off,
    /// One of the three keys that choose a mode, and switch the unit on.
    Mode(TransponderMode),
    /// Selects the code for flight under visual rules, or the one before it.
    Visual,
    /// Sends the identification pulse.
    Ident,
    /// A figure from 0 to 9. Where none is entered, 8 goes up and 9 goes down.
    Digit(u8),
    /// Takes back what was entered last. Whether it is still held is told by
    /// [`Inputs::clear_is_down`](crate::Inputs::clear_is_down).
    Clear,
    /// The cursor key: puts the cursor on what can be set on a page, and takes it away.
    Cursor,
    /// The key FUNC, which goes round the four groups of pages.
    Function,
    /// The key ENT, which takes what was chosen or entered.
    Enter,
}

/// Something the unit is to do, from its own keys or from the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// A key was pressed.
    Key(Key),
    /// A request came over the line from the display.
    Line(TransponderRequest),
}
