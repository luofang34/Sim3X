use super::*;

fn number(bench: &Bench) -> NumberView {
    match bench.page() {
        PageView::Number(view) => view,
        other => panic!("{other:?}"),
    }
}

fn keys(bench: &Bench) -> [Option<f64>; 2] {
    match bench.page() {
        PageView::SelfTest(view) => [view.on_board.value, view.flow.value],
        other => panic!("{other:?}"),
    }
}

fn digits(bench: &mut Bench, digits: &[u8]) {
    for digit in digits {
        bench.touch(Touch::Digit(*digit)).unwrap();
    }
}

// NPW-021
#[test]
fn the_two_values_of_the_fuel_are_entered_on_a_keypad_each() {
    let mut bench = Bench::testing();
    assert_eq!(keys(&bench), [None, None]);
    bench.touch(Touch::FuelOnBoard).unwrap();
    let page = number(&bench);
    assert_eq!(
        (page.field, page.has_capacities, page.entry.has_point()),
        (FuelField::OnBoard, true, false)
    );
    digits(&mut bench, &[5, 3]);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::FuelFlow).unwrap();
    let page = number(&bench);
    assert_eq!(
        (page.field, page.has_capacities, page.entry.has_point()),
        (FuelField::Flow, false, true)
    );
    digits(&mut bench, &[8]);
    bench.touch(Touch::Point).unwrap();
    digits(&mut bench, &[5]);
    // The small knob does the same as 'Enter' (NUN-010).
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(keys(&bench), [Some(53.0), Some(8.5)]);
}

// NUN-005
#[test]
fn after_the_first_figure_back_reads_cancel_and_throws_the_entry_away() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelFlow).unwrap();
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    digits(&mut bench, &[7]);
    assert_eq!(bench.view().left.back.map(BackKey::as_str), Some("Cancel"));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(keys(&bench), [None, None]);
}

#[test]
fn enter_without_a_change_keeps_what_was_there() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelFlow).unwrap();
    digits(&mut bench, &[8, 2]);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::FuelFlow).unwrap();
    assert_eq!(number(&bench).entry.value(), Some(82.0));
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(keys(&bench), [None, Some(82.0)]);
}

#[test]
fn an_empty_field_is_not_taken_and_no_zero_stands_for_it() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelFlow).unwrap();
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    digits(&mut bench, &[4]);
    bench.touch(Touch::Erase).unwrap();
    assert_eq!(number(&bench).entry.value(), None);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    digits(&mut bench, &[0]);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(keys(&bench), [None, Some(0.0)]);
}

#[test]
fn a_number_keeps_to_its_places_and_is_erased_sign_by_sign() {
    let mut entry = NumberEntry::new(Some(12.0), [5, 1]);
    assert!(!entry.is_changed());
    for digit in [1, 2, 3, 4, 5] {
        entry.digit(digit).unwrap();
    }
    assert_eq!(entry.digit(6), Err(Refused::ValueOutOfRange));
    assert_eq!(entry.digit(10), Err(Refused::ValueOutOfRange));
    entry.point().unwrap();
    assert_eq!(entry.point(), Err(Refused::KeyInhibited));
    entry.digit(7).unwrap();
    assert_eq!(entry.digit(1), Err(Refused::ValueOutOfRange));
    assert_eq!(entry.value(), Some(12_345.7));
    let left = [(); 4].map(|()| {
        entry.erase();
        entry.value()
    });
    assert_eq!(
        left,
        [Some(12_345.0), Some(12_345.0), Some(1_234.0), Some(123.0)]
    );
    let mut untouched = NumberEntry::new(Some(12.0), [5, 1]);
    untouched.erase();
    assert_eq!(untouched.value(), None);
}

// Fig. 4-16, 5-2, 14-41 and 15-27: each place of the number is told from the ones the crew typed.
#[test]
fn a_number_tells_which_of_its_places_the_crew_has_filled() {
    let mut entry = NumberEntry::new(Some(12.0), [3, 1]);
    assert_eq!(entry.places(), [3, 1]);
    assert_eq!(entry.filled(), None);
    let mut tells = Vec::new();
    for digit in [0, 0, 1, 8] {
        entry.digit(digit).unwrap();
        tells.push((entry.filled(), entry.value()));
    }
    let typed = |count, value| (Some([count, 0]), Some(value));
    let wanted = [typed(1, 0.0), typed(2, 0.0), typed(3, 1.0), typed(3, 18.0)];
    assert_eq!(tells, wanted, "a zero the crew types is one of its figures");
    entry.point().unwrap();
    assert_eq!((entry.filled(), entry.value()), typed(3, 18.0));
    entry.digit(5).unwrap();
    assert_eq!((entry.filled(), entry.value()), (Some([3, 1]), Some(18.5)));
    for left in [3, 3, 2, 1, 0, 0] {
        entry.erase();
        assert_eq!(entry.filled(), Some([left, 0]));
    }
    assert_eq!(entry.value(), None);
    let nothing = NumberEntry::new(None, [3, 0]);
    assert_eq!((nothing.filled(), nothing.value()), (Some([0, 0]), None));
    let time = NumberEntry::of_time(Some(100.0), 2);
    assert!(time.is_time() && !entry.is_time());
    assert_eq!((time.places(), time.filled()), ([4, 0], None));
    entry.fill(240.5);
    assert_eq!((entry.filled(), entry.value()), (Some([3, 1]), Some(240.5)));
}

// 190-01004-03 Rev. P, fig. 14-42
#[test]
fn the_setting_of_an_altimeter_has_two_figures_after_its_point() {
    let mut entry = NumberEntry::new(None, [2, 2]);
    assert!(entry.has_point());
    entry.digit(2).unwrap();
    entry.digit(9).unwrap();
    assert_eq!(entry.digit(9), Err(Refused::ValueOutOfRange));
    entry.point().unwrap();
    for (digit, value) in [(0, 29.0), (4, 29.04)] {
        entry.digit(digit).unwrap();
        assert_eq!(entry.value(), Some(value));
    }
    assert_eq!(entry.digit(4), Err(Refused::ValueOutOfRange));
    entry.erase();
    entry.digit(7).unwrap();
    assert_eq!(entry.value(), Some(29.07));
    assert!(!NumberEntry::new(None, [3, 0]).has_point());
}

// NPW-023, NPW-024
#[test]
fn full_and_tabs_fill_in_the_capacities_that_were_set_and_nothing_before() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelOnBoard).unwrap();
    let refused = Err(Refused::KeyInhibited);
    assert_eq!(bench.touch(Touch::Full), refused);
    bench.touch(Touch::SetCapacities).unwrap();
    for (key, figures) in [(Touch::FullCapacity, [5, 3]), (Touch::TabCapacity, [3, 5])] {
        bench.touch(key).unwrap();
        digits(&mut bench, &figures);
        bench.touch(Touch::Enter).unwrap();
    }
    let PageView::Capacities(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!([page.full.value, page.tabs.value], [Some(53.0), Some(35.0)]);
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Tabs).unwrap();
    assert_eq!(number(&bench).entry.value(), Some(35.0));
    bench.touch(Touch::Full).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(keys(&bench), [Some(53.0), None]);
}

#[test]
fn the_keys_of_the_fuel_do_nothing_on_other_pages() {
    let mut bench = Bench::new();
    let touches = [
        Touch::FuelOnBoard,
        Touch::FuelFlow,
        Touch::Full,
        Touch::SetCapacities,
        Touch::FullCapacity,
        Touch::Digit(1),
        Touch::Point,
        Touch::Erase,
        Touch::Enter,
        Touch::Update,
        Touch::Choose(0),
    ];
    for touch in touches {
        assert_eq!(bench.touch(touch), Err(Refused::KeyInhibited), "{touch:?}");
        assert!(bench.is_home());
    }
}

// NPW-025, NSY-038
#[test]
fn fuel_is_shown_in_the_unit_that_is_chosen() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelOnBoard).unwrap();
    digits(&mut bench, &[1, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    let units = [
        (FuelUnit::Gallons, "GAL", 100.0),
        (FuelUnit::ImperialGallons, "IG", 83.267),
        (FuelUnit::Litres, "LT", 378.541),
        (FuelUnit::Kilograms, "KG", 272.550),
        (FuelUnit::Pounds, "LB", 600.869),
    ];
    for (unit, sign, expected) in units {
        let mut memory = bench.unit.memory();
        memory.settings.units.fuel = unit;
        let mut other = Bench::starting(memory, None);
        other.touch(Touch::Anywhere).unwrap();
        other.touch(Touch::Continue).unwrap();
        let value = keys(&other)[0].unwrap();
        assert_eq!(unit.as_str(), sign);
        assert!((value - expected).abs() < 0.001, "{unit:?} {value}");
    }
}

#[test]
fn a_density_that_no_fuel_has_is_refused() {
    for wrong in [0.0, 0.49, 1.01, -0.7, f64::NAN, f64::INFINITY] {
        assert_eq!(FuelDensity::new(wrong), Err(Refused::ValueOutOfRange));
    }
    assert!(FuelDensity::new(0.8).is_ok());
}
