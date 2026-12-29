use super::*;

/// A unit on the page with the own frequencies of the radio for speech.
fn listing() -> Bench {
    let mut bench = Bench::new();
    for touch in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::User),
    ] {
        bench.touch(touch).unwrap();
    }
    bench
}

fn lines(bench: &Bench) -> Vec<(String, u32)> {
    let PageView::Owns(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let lines = page.lines.into_iter().flatten();
    lines
        .map(|own| (own.name.as_str().to_owned(), own.frequency.khz()))
        .collect()
}

fn spell(bench: &mut Bench, name: &str) {
    bench.touch(Touch::OwnName).unwrap();
    for sign in name.chars() {
        bench.touch(Touch::Sign(sign)).unwrap();
    }
    bench.touch(Touch::Enter).unwrap();
}

fn add(bench: &mut Bench, name: &str, digits: &[u8]) -> Result<(), Refused> {
    bench.touch(Touch::AddOwn).unwrap();
    spell(bench, name);
    bench.touch(Touch::OwnFrequency).unwrap();
    bench.digits(digits);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::Enter)
}

// NTN-036, NTN-037
#[test]
fn a_named_frequency_goes_into_the_list_and_from_there_into_the_standby() {
    let mut bench = listing();
    assert_eq!(lines(&bench), []);
    add(&mut bench, "HOME 1", &[2, 7, 2]).unwrap();
    assert_eq!(lines(&bench), [("HOME 1".to_owned(), 127_200)]);
    assert_eq!(bench.khz(Side::Com)[1], 124_850);
    bench.touch(Touch::Line(0)).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], 127_200);
    assert_eq!(bench.unit.memory().radios.nav.lists.own, [None; OWN]);
}

#[test]
fn a_pair_that_is_not_complete_is_not_stored() {
    let mut bench = listing();
    bench.touch(Touch::AddOwn).unwrap();
    let refused = Err(Refused::KeyInhibited);
    assert_eq!(bench.touch(Touch::Enter), refused);
    spell(&mut bench, "A");
    assert_eq!(bench.touch(Touch::Enter), refused);
    assert_eq!(bench.touch(Touch::DeleteOwn), refused);
    bench.touch(Touch::OwnName).unwrap();
    bench.touch(Touch::Erase).unwrap();
    assert_eq!(bench.touch(Touch::Enter), refused);
    // The keypad for an own frequency tunes nothing.
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::OwnFrequency).unwrap();
    bench.digits(&[2]);
    for key in [Touch::Transfer, Touch::Monitor, Touch::Find] {
        assert_eq!(bench.touch(key), refused);
    }
}

#[test]
fn a_name_has_capitals_and_figures_and_eight_places() {
    let mut entry: NameEntry = NameEntry::new(Text::new("OLD").unwrap());
    for sign in ['a', '\u{c4}', '-', '\n'] {
        assert_eq!(entry.sign(sign), Err(Refused::ValueOutOfRange));
    }
    assert!(!entry.is_changed());
    for sign in "ABC 1234".chars() {
        entry.sign(sign).unwrap();
    }
    assert_eq!(entry.sign('5'), Err(Refused::ValueOutOfRange));
    assert_eq!(entry.text().as_str(), "ABC 1234");
    for _ in 0..7 {
        entry.erase();
    }
    assert_eq!(entry.text(), Text::new("A").unwrap());
    for _ in 0..2 {
        entry.erase();
    }
    assert!(entry.text().is_empty());
}

// NTN-038, NTN-039
#[test]
fn fifteen_are_kept_and_a_further_one_is_refused_with_a_window() {
    let mut bench = listing();
    for _ in 0..OWN {
        add(&mut bench, "FULL", &[2, 5]).unwrap();
    }
    let before = bench.unit.memory();
    assert_eq!(before.radios.com.lists.own.iter().flatten().count(), 15);
    let further = add(&mut bench, "MORE", &[3, 1]);
    assert_eq!(further, Err(Refused::KeyInhibited));
    assert_eq!(bench.view().notice, Some(Notice::OwnListFull));
    assert_eq!(bench.unit.memory(), before);
}

// NTN-040, NPW-033
#[test]
fn an_own_frequency_can_be_changed_and_taken_out_and_the_list_is_kept() {
    let mut bench = listing();
    for (name, digits) in [("A", [2, 1]), ("B", [2, 2]), ("C", [2, 3])] {
        add(&mut bench, name, &digits).unwrap();
    }
    bench.touch(Touch::EditOwn(1)).unwrap();
    assert_eq!(bench.view().left.key, Some(LeftKey::Delete));
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    spell(&mut bench, "X");
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.touch(Touch::Enter).unwrap();
    let named = |name: &str, khz| (name.to_owned(), khz);
    let [a, x, c] = [
        named("A", 121_000),
        named("X", 122_000),
        named("C", 123_000),
    ];
    assert_eq!(lines(&bench), [a.clone(), x, c.clone()]);
    bench.touch(Touch::EditOwn(1)).unwrap();
    bench.touch(Touch::DeleteOwn).unwrap();
    assert_eq!(lines(&bench), [a, c]);
    assert_eq!(bench.touch(Touch::EditOwn(2)), Err(Refused::KeyInhibited));
    let before = bench.unit.memory();
    bench.lose_supply();
    assert_eq!(bench.unit.memory(), before);
}
