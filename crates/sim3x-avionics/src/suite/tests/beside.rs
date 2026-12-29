//! The units beside the display, spoken for by somebody else than the suite itself.

mod ask;
mod guide;
mod hear;
mod tune;

use sim3x_lines::{RadioRequest, Refused};

use super::*;
use crate::navdata::NavDb;
use crate::refusal::Refusal;
use crate::sensed::units::ComFault;
use crate::sensed::{Navigator, NavigatorLink};
use crate::suite::beside::{Beside, BuiltIn};
use crate::suite::fms::{Here, NavigatorView, PlanRequest, Told};
use crate::suite::radios::RadioView;
use crate::suite::vnav::VnavLimit;

const DIALLED: u16 = 0o4271;

/// How the external navigator is spoken for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Guides {
    /// As in the suite itself.
    #[default]
    AsBuiltIn,
    /// It is not heard.
    Unheard,
    /// It flies on, and has no guidance to give.
    Nowhere,
}

/// Speaks for the units, and keeps what it was asked with.
#[derive(Default)]
pub(in crate::suite) struct StandIn {
    asked: Vec<(Sensed, f64)>,
    /// The code it says is dialled; nothing when it is not heard.
    code: Option<u16>,
    /// What was asked of the radios and the transponder.
    pub requests: Vec<RadioRequest>,
    /// Why it does none of it; otherwise it is done as in the suite itself.
    refuses: Option<Refused>,
    guides: Guides,
    /// What was asked of the navigator, by name.
    pub asks: Vec<&'static str>,
    /// Why the navigator does none of it.
    navigator_refuses: Option<Refusal>,
    /// What reached the display of the navigator, and what that was told of the aircraft's
    /// altitude and of the descent, each time it was asked.
    guided: Vec<(NavigatorLink, Option<f64>, Option<VnavLimit>)>,
}

impl StandIn {
    /// The navigator does nothing of what it is asked when there is a reason in `refuses`.
    pub(in crate::suite) fn navigator_answering(refuses: Option<Refusal>) -> Self {
        Self {
            navigator_refuses: refuses,
            ..Self::default()
        }
    }

    /// One that does nothing it is asked to, and says `why`.
    pub fn refusing(why: Refused) -> Self {
        Self {
            refuses: Some(why),
            ..Self::default()
        }
    }
}

impl Beside for StandIn {
    fn listen(&mut self, heard: &mut RadioView<'_>, sensed: &Sensed, dt_s: f64) {
        self.asked.push((sensed.clone(), dt_s));
        if let Some(code) = self.code {
            heard.transponder.code = code;
        }
    }

    fn tune(&mut self, heard: &mut RadioView<'_>, request: RadioRequest) -> Result<(), Refused> {
        self.requests.push(request);
        self.refuses
            .map_or_else(|| BuiltIn.tune(heard, request), Err)
    }

    fn guide(&mut self, heard: &mut NavigatorView<'_>, sensed: &Navigator, told: Told<'_>) {
        let altitude_ft = told.aboard.flight.altitude_ft;
        self.guided
            .push((sensed.link, altitude_ft, told.no_descent));
        if self.guides != Guides::Unheard {
            BuiltIn.guide(heard, sensed, told);
        }
        if self.guides == Guides::Nowhere {
            heard.flown.guidance = None;
        }
    }

    fn ask(
        &mut self,
        heard: &mut NavigatorView<'_>,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal> {
        self.asks.push(match request {
            PlanRequest::Change(..) => "change",
            PlanRequest::Take(_) => "take",
            PlanRequest::Fly(..) => "fly",
            PlanRequest::Receive(_) => "receive",
            PlanRequest::FlyReceived(_) => "fly received",
            PlanRequest::DropReceived => "drop received",
            PlanRequest::MovePoint(..) => "move point",
            PlanRequest::LeadTo(..) => "lead to",
            PlanRequest::FlyStraightOn => "fly straight on",
            PlanRequest::ReleaseScale => "release scale",
            PlanRequest::GiveBack(..) => "give back",
            PlanRequest::ReadMessages => "read messages",
            PlanRequest::Scale(_) => "scale",
            PlanRequest::RemainSuspended => "remain suspended",
        });
        self.navigator_refuses
            .map_or_else(|| BuiltIn.ask(heard, request, here), Err)
    }

    fn look_up(&mut self, heard: &mut NavigatorView<'_>, db: &dyn NavDb) -> bool {
        self.asks.push("look up");
        BuiltIn.look_up(heard, db)
    }
}

/// Readings of a flight in which one thing after another is lost and comes back, one each
/// 0.2 seconds. Now and then the transponder answers a radar.
fn losses() -> Vec<Sensed> {
    const LOST: [(&str, usize, usize); 7] = [
        ("com1-power", 20, 40),
        ("nav1-power", 30, 50),
        ("transponder", 60, 80),
        ("transponder-link", 90, 110),
        ("navigator", 120, 150),
        ("adahrs", 130, 160),
        ("display-power", 170, 180),
    ];
    let mut flier = Flier::touring();
    let mut readings = Vec::new();
    for at in 0..340 {
        for (name, from, to) in LOST {
            assert!(flier.failures.switch(name, (from..to).contains(&at)));
        }
        flier.fly(0.2);
        let mut sensed = flier.suite.sensed.clone();
        sensed.units.replying = at % 10 == 0;
        readings.push(sensed);
    }
    readings
}

#[test]
fn each_step_asks_once_and_a_command_does_not() {
    let mut suite = Suite::new(c172s("N12345"));
    let mut units = StandIn::default();
    let readings = losses();
    let mut dark = 0;
    for (steps, sensed) in readings.into_iter().enumerate() {
        assert_eq!(units.asked.len(), steps);
        suite.step_with(sensed, 0.2, &EmptyNavDb, &mut units);
        assert_eq!(units.asked.len(), steps + 1);
        suite
            .command(Command::Radio(RadioCommand::Ident), &EmptyNavDb)
            .ok();
        dark += usize::from(!suite.status.display.is_on());
    }
    assert!(dark > 0, "the units go on while the display is dark");
}

/// It is asked after the last reading is taken away or stood in for, and before anything is
/// made of its answer.
#[test]
fn it_is_asked_with_the_readings_the_display_goes_by() {
    let mut suite = Suite::new(c172s("N12345"));
    let level = Attitude {
        heading_deg: Some(90.0),
        ..Attitude::default()
    };
    let mut sensed = Sensed {
        air: Some(AirData {
            ias_kt: f64::NAN,
            ..AirData::default()
        }),
        standby: Some(Standby {
            air: None,
            attitude: Some(level),
            baro_inhg: None,
            bugs: None,
        }),
        com_receiving: [true, true],
        ..Sensed::default()
    };
    sensed.units.com[0] = Some(ComFault::Silent);
    let mut units = StandIn::default();
    suite.step_with(sensed, 5.0, &EmptyNavDb, &mut units);
    let [(asked, dt_s)] = &units.asked[..] else {
        panic!("asked {} times", units.asked.len());
    };
    assert_eq!(asked.air, None, "no number at all");
    assert_eq!(asked.attitude, Some(level), "from the standby");
    assert_eq!(asked.com_receiving, [false, true], "one radio is silent");
    assert_eq!(*asked, suite.sensed);
    assert_eq!(*dt_s, 1.0, "the longest step");
}

#[test]
fn what_it_says_is_there_after_the_same_step() {
    let mut flier = Flier::touring();
    let mut units = StandIn {
        code: Some(DIALLED),
        ..StandIn::default()
    };
    let sensed = flier.suite.sensed.clone();
    flier
        .suite
        .step_with(sensed, STEP_S, &flier.world, &mut units);
    let reply = flier.suite.radios.transponder.reply(&flier.suite.sensed);
    assert_eq!(reply.map(|reply| reply.code), Some(DIALLED));
}

#[test]
fn units_that_are_not_heard_leave_what_was_heard_last() {
    let mut flier = Flier::touring();
    flier.fault = |sensed| sensed.units.replying = true;
    flier.send(Command::Radio(RadioCommand::Code(DIALLED)));
    flier.send(Command::Radio(RadioCommand::Ident));
    flier.fly(1.0);
    let last = flier.suite.radios.transponder.clone();
    assert!(last.replied() && last.ident_s > 0.0);
    let mut sensed = flier.suite.sensed.clone();
    sensed.units.replying = false;
    let mut alone = flier.suite.clone();
    let mut silent = StandIn::default();
    for _ in 0..100 {
        let suite = &mut flier.suite;
        suite.step_with(sensed.clone(), 0.5, &flier.world, &mut silent);
        alone.step(sensed.clone(), 0.5, &flier.world);
    }
    assert_eq!(flier.suite.radios.transponder, last);
    // The suite's own has let both run out in the meantime.
    let own = &alone.radios.transponder;
    assert!(!own.replied() && own.ident_s == 0.0);
}

#[test]
fn the_suite_steps_with_its_own_units_as_it_does_alone() {
    let flier = Flier::touring();
    let (mut alone, mut lent) = (flier.suite.clone(), flier.suite);
    let bytes = |suite: &Suite| postcard::to_allocvec(suite).unwrap();
    let (mut done, mut replied, mut dark, mut silent) = (0, 0, 0, 0);
    for (at, sensed) in losses().into_iter().enumerate() {
        if at % 100 == 5 {
            // Now and then nobody is there to do it: both say so.
            let [one, other] = [&mut alone, &mut lent].map(|suite| {
                let ident = Command::Radio(RadioCommand::Ident);
                suite.command(ident, &flier.world)
            });
            assert_eq!(one, other, "step {at}");
            done += usize::from(one.is_ok());
        }
        silent += usize::from(sensed.units.transponder.is_some());
        alone.step(sensed.clone(), 0.2, &flier.world);
        lent.step_with(sensed, 0.2, &flier.world, &mut BuiltIn);
        assert_eq!(bytes(&alone), bytes(&lent), "step {at}");
        replied += usize::from(alone.radios.transponder.replied());
        dark += usize::from(!alone.status.display.is_on());
    }
    assert!(done > 0 && replied > 0 && dark > 0 && silent > 0);
    assert!(alone.status.display.is_on(), "it came back");
}
