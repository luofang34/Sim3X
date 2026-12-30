//! Round the corners of a plan in gusts: a turn that is counted down does not move away.

use super::*;

/// How a corner was flown.
#[derive(Debug, Default)]
struct Blown {
    /// The steepest bank asked for, degrees.
    steepest_deg: f64,
    /// So far the bank went back while it was rolled in, degrees.
    back_deg: f64,
    /// So often the seconds that a display counts down to the turn went back.
    counted_back: u32,
}

/// Gusts along the wind that reach `peak_kt`, of three to seventeen seconds. `phase` tells one
/// flight from another.
fn gust_kt(at_s: f64, peak_kt: f64, phase: f64) -> f64 {
    let waves = [(3.1, 1.0), (5.3, 2.0), (8.9, 3.0), (17.0, 5.0)];
    let wave = |(period_s, turn): (f64, f64)| {
        libm::sin(core::f64::consts::TAU * at_s / period_s + turn * phase)
    };
    waves.map(wave).iter().sum::<f64>() * peak_kt / 4.0
}

impl Corner {
    /// Flies the turn with the wind behind the aircraft before it, in gusts of `peak_kt`.
    fn blown_round(&self, peak_kt: f64, phase: f64) -> Blown {
        let mut flier = self.approached(PlanSource::Navigator, 90.0);
        let mut seen = Blown::default();
        let (mut now_s, mut gust, mut count) = (0.0, 0.0, None);
        let mut is_rolled_in = false;
        loop {
            now_s += STEP_S;
            assert!(now_s < 300.0, "{}: no turn", self.name);
            let more = gust_kt(now_s, peak_kt, phase) * f64::min(now_s / 10.0, 1.0) - gust;
            gust += more;
            // The aircraft keeps its way, and the air about it gets slower or faster.
            flier.wind[1] += more;
            flier.tas_kt -= more * libm::sin(flier.heading_true.to_radians());
            flier.fly(STEP_S);
            let on = flier.suite.afcs.director().and_then(|on| on.commands);
            let asked = on.unwrap().roll_deg * self.turn_deg.signum();
            seen.steepest_deg = seen.steepest_deg.max(asked);
            is_rolled_in |= asked > 0.85 * self.bank_deg;
            if is_rolled_in {
                let way = flier.suite.fms.guidance.unwrap();
                let is_last = flier.suite.fms.active_index() == Some(2);
                if is_last && wrap_180(way.course_deg - way.shown_deg).abs() < 0.01 {
                    return seen;
                }
                continue;
            }
            seen.back_deg = seen.back_deg.max(seen.steepest_deg - asked);
            let turn = flier.suite.fms.navigator.advice.turn.map(|turn| turn.in_s);
            seen.counted_back += u32::from(match (count, turn) {
                (Some(was), Some(is)) => is > was,
                (Some(was), None) => was > 1,
                (None, _) => false,
            });
            count = turn;
        }
    }
}

const PHASES: [f64; 6] = [0.0, 1.1, 2.1, 3.2, 4.3, 5.3];

/// The turn would be begun again elsewhere if a gust moved it while the aircraft rolls in.
#[test]
fn gusts_do_not_take_the_bank_back_while_a_turn_is_begun() {
    for corner in CORNERS {
        for phase in PHASES {
            let seen = corner.blown_round(10.0, phase);
            assert!(seen.back_deg < 2.0, "{}, {phase}: {seen:?}", corner.name);
        }
    }
}

/// Both displays count the last ten seconds to a turn, which is flown with the bank that it was
/// planned with.
#[test]
fn a_turn_is_counted_down_and_flown_in_gusts_as_in_a_steady_wind() {
    for corner in CORNERS {
        for phase in PHASES {
            let seen = corner.blown_round(5.0, phase);
            assert_eq!(seen.counted_back, 0, "{}, {phase}: {seen:?}", corner.name);
            let over_deg = seen.steepest_deg - corner.bank_deg;
            assert!(over_deg < 1.5, "{}, {phase}: {seen:?}", corner.name);
        }
    }
}
