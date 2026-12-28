//! The units beside the display.
//!
//! The suite holds what the display last heard from them. Who tells it that is lent to it for
//! the length of a [step](super::Suite::step_with) or a [command](super::Suite::command_with) and
//! is no part of its state.

pub use sim3x_lines::{RadioRequest, Refused};

use crate::navdata::NavDb;
use crate::refusal::Refusal;
use crate::sensed::{Navigator, Sensed};

use super::fms::{Here, NavigatorView, PlanRequest, Told};
use super::radios::RadioView;

/// Speaks for the units beside the display.
///
/// A unit that cannot be heard is no error: what was heard last stays as it is.
pub trait Beside {
    /// Brings `heard` to what the display hears from the radios and the transponder `dt_s`
    /// seconds after the last time. It is asked once in each step, and `sensed` is what the
    /// display takes from the sensors in that step. A unit that is silent by that is not heard.
    ///
    /// The list of the frequencies used lately is the display's own and is not to be changed.
    fn listen(&mut self, heard: &mut RadioView<'_>, sensed: &Sensed, dt_s: f64);

    /// Has a radio or the transponder do `request`, and brings `heard` to what the display hears
    /// of it afterwards. The next command finds that, however soon it comes.
    ///
    /// The list of the frequencies used lately is the display's own and is not to be changed.
    ///
    /// # Errors
    ///
    /// Returns why the unit has not done it. `heard` is then to be as it was. A command that is
    /// refused so is refused whole; a glide goes on without its frequency.
    fn tune(&mut self, heard: &mut RadioView<'_>, request: RadioRequest) -> Result<(), Refused>;

    /// Brings `heard` to the plan and the guidance that the display hears from the external
    /// navigator, for an aircraft that flies as it is `told`. `sensed` is what reaches the
    /// display of it now.
    ///
    /// It is asked in each step, and again without time in between when a command or the step
    /// itself has changed what is flown.
    fn guide(&mut self, heard: &mut NavigatorView<'_>, sensed: &Navigator, told: Told<'_>);

    /// Has the external navigator do `request`, for an aircraft that is `here`, and brings
    /// `heard` to what the display hears of it afterwards.
    ///
    /// # Errors
    ///
    /// Returns why it has not done it. `heard` is then to be as it was.
    fn ask(
        &mut self,
        heard: &mut NavigatorView<'_>,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal>;

    /// Has the external navigator take the procedures of its plan as `db` has them. Tells whether
    /// one is no longer in it.
    fn look_up(&mut self, heard: &mut NavigatorView<'_>, db: &dyn NavDb) -> bool;
}

/// The units as the suite has them within itself. Their whole state is what the display hears.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltIn;

impl Beside for BuiltIn {
    fn listen(&mut self, heard: &mut RadioView<'_>, sensed: &Sensed, dt_s: f64) {
        heard.transponder.step(sensed, dt_s);
    }

    fn tune(&mut self, heard: &mut RadioView<'_>, request: RadioRequest) -> Result<(), Refused> {
        heard.work(request)
    }

    fn guide(&mut self, heard: &mut NavigatorView<'_>, sensed: &Navigator, told: Told<'_>) {
        heard.step(sensed, told);
    }

    fn ask(
        &mut self,
        heard: &mut NavigatorView<'_>,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal> {
        heard.work(request, here)
    }

    fn look_up(&mut self, heard: &mut NavigatorView<'_>, db: &dyn NavDb) -> bool {
        heard.flown.look_up_again(db)
    }
}
