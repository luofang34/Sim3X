//! What the program is told on its command line.

#[cfg(all(test, not(target_os = "ios")))]
mod tests;

use sim3x_avionics::sensed::failures::PlannedFailure;

/// What the program is told on its command line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Arguments {
    /// What fails in the demonstration, and when. With any, the demonstration begins at
    /// once.
    pub failures: Vec<PlannedFailure>,
    /// The demonstration is flown in an aircraft with the emergency glide, and begins at
    /// once.
    pub emergency_glide: bool,
}

impl Arguments {
    /// Whether they are about the demonstration, which then begins at once.
    #[must_use]
    pub const fn demonstrate(&self) -> bool {
        self.emergency_glide || !self.failures.is_empty()
    }
}

#[cfg(not(target_os = "ios"))]
mod line {
    use std::str::FromStr;

    use clap::builder::ValueParser;
    use clap::{Arg, ArgAction, ArgMatches, Command};
    use sim3x_avionics::sensed::failures::{Failure, PlannedFailure};

    use super::Arguments;

    impl Arguments {
        /// The arguments [`command`] found.
        #[must_use]
        pub fn of(found: &ArgMatches) -> Self {
            let failures = found.get_many("fault").unwrap_or_default();
            Self {
                failures: failures.copied().collect(),
                emergency_glide: found.get_flag("emergency-glide"),
            }
        }
    }

    /// The command line of the program.
    #[must_use]
    pub fn command() -> Command {
        let fault = Arg::new("fault")
            .long("fault")
            .value_name("NAME[@SECONDS]")
            .value_parser(ValueParser::new(PlannedFailure::from_str))
            .action(ArgAction::Append)
            .help(
                "Fly the demonstration, and have something aboard fail in it, at once or after \
                 so many seconds; may be given again for more",
            );
        let glide = Arg::new("emergency-glide")
            .long("emergency-glide")
            .action(ArgAction::SetTrue)
            .help(
                "Fly the demonstration in an aircraft whose external navigator can steer a \
                 glide without the engine, with a switch that asks for it",
            );
        Command::new("sim3x-display")
            .about(env!("CARGO_PKG_DESCRIPTION"))
            .args([fault, glide])
            .after_long_help(format!("What can fail:\n{}", Failure::manual()))
    }
}

#[cfg(not(target_os = "ios"))]
pub use line::command;
