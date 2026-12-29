use super::*;

fn backlight() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.light.sensor = Some(0.5);
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::Backlight)).unwrap();
    bench
}

fn light(bench: &Bench) -> f64 {
    bench.unit.light().unwrap()
}

// NUN-027, NSY-044
#[test]
fn the_light_follows_the_sensor_with_an_offset_from_minus_ten_to_a_hundred() {
    let mut bench = backlight();
    assert_eq!(light(&bench), 0.5);
    let step = |bench: &mut Bench, is_up| bench.touch(Touch::Arrow { is_up });
    while step(&mut bench, false).is_ok() {}
    assert_eq!(bench.unit.memory().settings.light_offset, -10);
    assert_eq!(light(&bench), 0.4);
    while step(&mut bench, true).is_ok() {}
    assert_eq!(bench.unit.memory().settings.light_offset, 100);
    assert_eq!(light(&bench), 1.0);
}

/// 190-01004-03 Rev. P, sec. 15.9.
#[test]
fn the_picture_can_be_read_in_the_dark_however_far_it_is_turned_down() {
    let mut bench = backlight();
    while bench.touch(Touch::Arrow { is_up: false }).is_ok() {}
    bench.inputs.light.sensor = Some(0.05);
    bench.wait(STEP_S);
    assert_eq!(light(&bench), 0.05);
}

// NUN-027, NSY-045
#[test]
fn with_a_dimmer_the_offset_counts_for_nothing_and_cannot_be_changed() {
    let mut bench = backlight();
    bench.touch(Touch::Arrow { is_up: true }).unwrap();
    bench.inputs.light.dimmer = Some(0.2);
    bench.wait(STEP_S);
    assert_eq!(light(&bench), 0.2);
    let refused = Err(Refused::KeyInhibited);
    assert_eq!(bench.touch(Touch::Arrow { is_up: true }), refused);
    let PageView::Settings(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let level = Line::Level("Manual Offset", 5, [false, false]);
    assert_eq!(page.lines[..2], [Some(Line::Light(Some(20))), Some(level)]);
}

// NFL-016
#[test]
fn a_hot_picture_is_darker_but_stays_readable() {
    let mut bench = backlight();
    bench.inputs.faults.hot = true;
    bench.wait(STEP_S);
    assert_eq!(light(&bench), 0.5);
    bench.inputs.light.sensor = Some(1.0);
    bench.wait(STEP_S);
    assert!((0.5..1.0).contains(&light(&bench)));
}

#[test]
fn light_that_nobody_tells_is_not_known() {
    let mut bench = backlight();
    for unknown in [None, Some(f64::NAN)] {
        bench.inputs.light.sensor = unknown;
        bench.wait(STEP_S);
        assert_eq!(bench.unit.light(), None);
    }
    bench.inputs.light.sensor = Some(7.0);
    bench.wait(STEP_S);
    assert_eq!(light(&bench), 1.0);
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    assert_eq!(bench.unit.light(), None);
}
