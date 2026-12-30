use super::*;

fn radios(sidetone: Option<u8>) -> Bench {
    let setup = Setup {
        sidetone,
        ..setup()
    };
    let mut bench = Bench::of(memory(), setup);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::Setup)).unwrap();
    bench.touch(Touch::Sub(SubKey::Radios)).unwrap();
    bench
}

fn lines(bench: &Bench) -> Vec<Line> {
    match bench.page() {
        PageView::Settings(view) => view.lines.into_iter().flatten().collect(),
        other => panic!("{other:?}"),
    }
}

// 190-01004-03 Rev. P, sec. 15.4.4.3
#[test]
fn sidetone_controls_stay_hidden_and_refused_unless_enabled_by_installer() {
    let mut bench = radios(None);
    assert_eq!(lines(&bench).len(), 2);
    let refused = Err(Refused::KeyInhibited);
    assert_eq!(bench.touch(Touch::Switch(Switch::SidetoneLink)), refused);
    assert_eq!(bench.touch(Touch::Arrow { is_up: true }), refused);
    bench.inputs.talks = true;
    bench.wait(STEP_S);
    assert_eq!(bench.unit.com_sound().unwrap().sidetone, None);
}

// 190-01004-03 Rev. P, sec. 15.4.4.3
#[test]
fn sidetone_offset_steps_by_one_and_clamps_to_ten_percent_either_way() {
    let mut bench = radios(Some(50));
    let shown = lines(&bench);
    assert_eq!(shown.len(), 4);
    assert_eq!(
        shown[2],
        Line::Switch(Switch::SidetoneLink, "Link to COM VOL", false)
    );
    assert_eq!(shown[3], Line::Level("Sidetone Offset", 0, [true, true]));
    bench.touch(Touch::Arrow { is_up: true }).unwrap();
    assert_eq!(bench.unit.memory().settings.sidetone_offset, 1);
    while bench.touch(Touch::Arrow { is_up: true }).is_ok() {}
    assert_eq!(bench.unit.memory().settings.sidetone_offset, 10);
    assert_eq!(
        lines(&bench)[3],
        Line::Level("Sidetone Offset", 10, [true, false])
    );
    while bench.touch(Touch::Arrow { is_up: false }).is_ok() {}
    assert_eq!(bench.unit.memory().settings.sidetone_offset, -10);
    assert_eq!(
        lines(&bench)[3],
        Line::Level("Sidetone Offset", -10, [false, true])
    );
}

// 190-01004-03 Rev. P, sec. 15.4.4.3
#[test]
fn sidetone_tracks_configured_or_com_volume_only_while_transmitting() {
    let mut bench = radios(Some(60));
    assert_eq!(bench.unit.com_sound().unwrap().sidetone, None);
    for _ in 0..4 {
        bench.touch(Touch::Arrow { is_up: false }).unwrap();
    }
    bench.inputs.talks = true;
    bench.wait(STEP_S);
    assert_eq!(bench.unit.com_sound().unwrap().sidetone, Some(56));
    bench.touch(Touch::Switch(Switch::SidetoneLink)).unwrap();
    assert!(bench.unit.memory().settings.sidetone_linked);
    assert_eq!(bench.unit.com_sound().unwrap().sidetone, Some(46));
    bench.inputs.talks = false;
    bench.wait(STEP_S);
    assert_eq!(bench.unit.com_sound().unwrap().sidetone, None);
}

// 190-01004-03 Rev. P, sec. 15.4.4.3
#[test]
fn sidetone_settings_outlast_supply() {
    let mut bench = radios(Some(50));
    bench.touch(Touch::Switch(Switch::SidetoneLink)).unwrap();
    bench.touch(Touch::Arrow { is_up: true }).unwrap();
    bench.touch(Touch::Arrow { is_up: true }).unwrap();
    let before = bench.unit.memory();
    bench.lose_supply();
    assert!(bench.unit.memory().settings.sidetone_linked);
    assert_eq!(bench.unit.memory().settings.sidetone_offset, 2);
    assert_eq!(bench.unit.memory(), before);
}
