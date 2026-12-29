//! The times of the unit, seconds.

/// A knob or the transfer key is held so long for its second meaning (RKN-003, RKN-004,
/// RKN-006).
pub(crate) const HOLD_S: f64 = 1.5;
/// The countdown to switching off. Assumed: a figure shows a 3, no text says that it begins
/// there (RPW-010).
pub(crate) const COUNTDOWN_S: f64 = 3.0;
/// The keys are lit so long at the start. Assumed: the guide says only "for a moment"
/// (RPW-002).
pub(crate) const KEYS_LIT_S: f64 = 1.0;
/// The sign that a picture was written. Assumed as well (RKN-037).
pub(crate) const CAMERA_S: f64 = 2.0;
/// The navigation side gives the knob back when nothing was touched for so long (RKN-035).
pub(crate) const NAV_IN_USE_S: f64 = 30.0;
/// A standby that was turned stays filled so long after the last click (RCM-009).
pub(crate) const TURNED_S: f64 = 3.0;
/// The volume stays on the screen so long after the last click. Assumed to be the same
/// (RCM-016).
pub(crate) const VOLUME_S: f64 = 3.0;
/// A talk key that is held so long is stuck, and the radio stops sending (RCM-038).
pub(crate) const STUCK_S: f64 = 30.0;
/// The name of a station is known after so long, about what it takes to send it once. Assumed:
/// the guide only says that it is decoded (RNV-013).
pub(crate) const IDENT_S: f64 = 5.0;
/// The sign of a new message is seen for half of this time and gone for the other half. Assumed:
/// the guide only says that it blinks (190-02766-02, "Active Message Indication").
pub(crate) const BLINK_S: f64 = 1.0;
