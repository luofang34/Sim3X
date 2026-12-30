//! Barometric minimums flown through the display and unit stack (190-02472-00 Rev. F, pp. 56-57).

use sim3x_avionics::command::{Select, Setting};
use sim3x_avionics::suite::alerts::{MinimumsStage, Sound};

use super::*;

fn calls(bench: &Bench) -> usize {
    bench
        .suite
        .alerts
        .sounds
        .iter()
        .filter(|(_, sound)| *sound == Sound::Minimums)
        .count()
}

fn fly_at(bench: &mut Bench, pressure_alt_ft: f64, vs_fpm: f64) -> (MinimumsStage, usize) {
    let air = bench.readings.air.as_mut().unwrap();
    air.pressure_alt_ft = pressure_alt_ft;
    air.vs_fpm = vs_fpm;
    bench.step();
    (bench.suite.alerts.minimums, calls(bench))
}

fn select_minimums(bench: &mut Bench, ft: Option<f64>) {
    let (command, world) = (Command::Select(Select::Minimums(ft)), World::default());
    bench
        .suite
        .command_with(command, &world, &mut bench.stack)
        .unwrap();
}

#[test]
fn barometric_minimums_trigger_hold_reset_rearm_and_clear_on_the_bench() {
    let mut bench = Bench::new();
    let base_alt = bench.readings.air.unwrap().pressure_alt_ft;
    let baro_alt = bench.suite.flight.altitude_ft.unwrap();
    let bias = baro_alt - base_alt;
    let min_ft = 2_000.0;
    select_minimums(&mut bench, Some(min_ft));

    // Descend through minimums: triggers once on crossing downward.
    for (alt_ft, vs_fpm, stage, count) in [
        (2_200.0, -500.0, MinimumsStage::Away, 0),
        (2_060.0, -500.0, MinimumsStage::Away, 0),
        (1_995.0, -500.0, MinimumsStage::Reached, 1),
        // Below 50 ft above minimums: stays Reached.
        (2_040.0, 500.0, MinimumsStage::Reached, 1),
        // At/above 50 ft above minimums: returns to Away.
        (2_060.0, 500.0, MinimumsStage::Away, 1),
        // Dip again without climbing 150 ft above minimums: Reached, no repeat call.
        (1_990.0, -500.0, MinimumsStage::Reached, 1),
        // Climb 150 ft or more above minimums: re-arms and calls again on next descent.
        (2_060.0, 500.0, MinimumsStage::Away, 1),
        (2_160.0, 500.0, MinimumsStage::Away, 1),
        (2_090.0, -500.0, MinimumsStage::Away, 1),
        (1_990.0, -500.0, MinimumsStage::Reached, 2),
    ] {
        assert_eq!(
            fly_at(&mut bench, alt_ft - bias, vs_fpm),
            (stage, count),
            "at {alt_ft} ft"
        );
    }

    // Disabling the Minimums Alert sound still sets Reached without queueing audio.
    let mut sound = bench.suite.settings.sound;
    sound.minimums = false;
    let (cmd, world) = (Command::Set(Setting::Sound(sound)), World::default());
    bench
        .suite
        .command_with(cmd, &world, &mut bench.stack)
        .unwrap();
    assert_eq!(
        fly_at(&mut bench, 2_200.0 - bias, 500.0),
        (MinimumsStage::Away, 2)
    );
    assert_eq!(
        fly_at(&mut bench, 1_990.0 - bias, -500.0),
        (MinimumsStage::Reached, 2)
    );

    // Clearing minimums returns to Away.
    select_minimums(&mut bench, None);
    assert_eq!(
        fly_at(&mut bench, 1_990.0 - bias, -500.0),
        (MinimumsStage::Away, 2)
    );
}

#[test]
fn barometric_minimums_clear_on_power_cycle_on_the_bench() {
    let mut bench = Bench::new();
    select_minimums(&mut bench, Some(2_000.0));
    assert_eq!(bench.suite.selections.minimums_ft, Some(2_000.0));
    bench.go_dark(2.0);
    bench.step();
    assert_eq!(bench.suite.selections.minimums_ft, None);
    assert_eq!(bench.suite.alerts.minimums, MinimumsStage::Away);
}
