//! The pages with procedures, and what the databases of the bench know of them.

use sim_glass::{Rect, Theme};
use sim3x_navigator::{
    Channel, FlyKey, ForRunway, HomeKey, LoadedProcedure, OptionKey, PROCEDURE_ROWS, Procedure,
    ProcedureAnswer, ProcedureKind, ProcedureList, ProcedureQuery, ProcedureRow, ProcedureTouch,
    Procedures, ProceduresView, SelectionKey, Text, Touch, Transition, WindowKey,
};

use super::super::ink::{Ink, Word};
use super::bench::Bench;
use super::entered::shows;
use super::planning::press;
use super::{PageView, ink, touched};

fn text<const N: usize>(words: &str) -> Text<N> {
    Text::new(words).unwrap()
}

/// A plan to the airport of the figures, with no procedure in it.
pub(super) fn procedures() -> Procedures {
    Procedures {
        airports: [Some(text("KSLE")), Some(text("KTWF")), Some(text("KTWF"))],
        ..Procedures::default()
    }
}

/// The same with an approach that is not flown yet.
fn with_approach() -> Procedures {
    let approach = LoadedProcedure {
        airport: text("KONP"),
        name: text("RNAV 16"),
        level: Some(text("LNAV/VNAV")),
    };
    Procedures {
        loaded: [None, None, Some(approach)],
        offers_approach: true,
        offers_vectors: true,
        ..procedures()
    }
}

pub(super) fn answer(query: ProcedureQuery) -> ProcedureAnswer {
    let approach = |(name, level): (&str, Option<&str>)| {
        ProcedureRow::Procedure(Procedure {
            key: text(name),
            kind: ProcedureKind::Approach,
            name: text(name),
            level: level.map(text),
            channel: level.map(|_| Channel {
                number: 56_311,
                ident: text("W26A"),
            }),
            transition: Some(Transition::Vectors),
            runway: None,
        })
    };
    let route = |kind, name: &str| {
        ProcedureRow::Procedure(Procedure {
            key: text(name),
            kind,
            name: text(name),
            level: None,
            channel: None,
            transition: None,
            runway: (kind == ProcedureKind::Arrival).then_some(ForRunway::All),
        })
    };
    let rows = match query.list {
        ProcedureList::Channel { number: 56_311, .. } => {
            vec![approach(("RNAV 26", Some("LPV")))]
        }
        ProcedureList::Channel { .. } => Vec::new(),
        ProcedureList::Procedures {
            kind: ProcedureKind::Departure,
            ..
        } => vec![route(ProcedureKind::Departure, "SNAKO1")],
        ProcedureList::Procedures {
            kind: ProcedureKind::Arrival,
            ..
        } => ["FISSK1", "GSH4", "MOTIF3"]
            .map(|name| route(ProcedureKind::Arrival, name))
            .to_vec(),
        ProcedureList::Every { .. } => vec![
            approach(("ILS 26", None)),
            approach(("RNAV 08", Some("LPV"))),
            route(ProcedureKind::Departure, "SNAKO1"),
        ],
        ProcedureList::Runways { .. } => ["RW07", "RW25"]
            .map(|ident| ProcedureRow::Runway(ForRunway::One(text(ident))))
            .to_vec(),
        ProcedureList::Procedures { .. } => [
            ("ILS 26", None),
            ("RNAV 08", Some("LPV")),
            ("RNAV 26", Some("LPV")),
            ("RNAV (RNP) Z", Some("LNAV/VNAV")),
            ("VOR 26", None),
        ]
        .map(approach)
        .to_vec(),
        ProcedureList::Transitions { .. } => {
            let fixes = ["DRYAD", "HAZZL", "MALTT"].map(|fix| Transition::Fix(text(fix)));
            let all = [Transition::Vectors].into_iter().chain(fixes);
            all.map(ProcedureRow::Transition).collect()
        }
    };
    let mut told = rows.iter().copied().skip(query.from);
    ProcedureAnswer {
        query,
        count: rows.len(),
        rows: std::array::from_fn::<_, PROCEDURE_ROWS, _>(|_| told.next()),
    }
}

/// The bench with the page of the procedures on its screen.
pub(super) fn opened(procedures: Procedures) -> Bench {
    let mut bench = Bench::new();
    bench.has(procedures);
    bench.wait(0.25);
    press(&mut bench, Touch::Home(HomeKey::Procedures));
    bench
}

/// The one with an approach in the plan.
pub(super) fn loaded() -> Bench {
    opened(with_approach())
}

/// The one that has passed the missed approach point.
pub(super) fn missed() -> Bench {
    let mut bench = loaded();
    let told = Procedures {
        offers_missed: true,
        asks_missed: true,
        ..with_approach()
    };
    bench.has(told);
    bench.wait(0.25);
    bench
}

/// The one that has just been told to fly an approach with a hold.
pub(super) fn hold() -> Bench {
    let mut bench = opened(Procedures {
        hold: Some(text("HAZZL")),
        ..with_approach()
    });
    press(
        &mut bench,
        Touch::Procedures(ProcedureTouch::Fly(FlyKey::Approach)),
    );
    bench
}

/// Does `touch` once it is seen that the word stands on the key for it. The same word can stand
/// on another one too.
pub(super) fn press_word(bench: &mut Bench, word: &str, touch: Touch) {
    let screen = bench.unit.screen().unwrap();
    let words = ink(bench).words.into_iter().filter(|it| it.text == word);
    let mut places = words.map(|it| it.over.centre());
    let is_on_key = places.any(|at| touched(&screen, [at.x, at.y]) == Some(touch));
    assert!(is_on_key, "{word} is not on the key for {touch:?}");
    press(bench, touch);
}

/// The three words of the line that the first of them begins. Another line can have some of
/// them too.
fn written_together(shown: &Ink, words: [&str; 3]) -> [Word; 3] {
    let line = shown.word(words[0]).over;
    words.map(|text| {
        let in_line = |word: &&Word| (word.over.centre().y - line.centre().y).abs() < line.h;
        let mut such = shown.words.iter().filter(|word| word.text == text);
        such.find(in_line).unwrap().clone()
    })
}

pub(super) fn work(bench: &mut Bench, word: &str, touch: ProcedureTouch) {
    press_word(bench, word, Touch::Procedures(touch));
}

// Fig. 6-16 to 6-19.
#[test]
fn an_approach_is_chosen_and_loaded_with_the_finger() {
    let mut bench = opened(procedures());
    assert!(ink(&bench).says("Procedures"));
    work(
        &mut bench,
        "Approach",
        ProcedureTouch::Kind(ProcedureKind::Approach),
    );
    let shown = ink(&bench);
    assert!(shown.says("PROC - Approach"));
    assert_eq!(shown.word("KTWF").colour, Theme::CYAN);
    for dead in ["Transition", "Preview", "Load"] {
        assert_eq!(shown.word(dead).colour, Theme::DISABLED, "{dead}");
    }
    let approach = ProcedureTouch::Selection(SelectionKey::Procedure);
    work(&mut bench, "Approach", approach);
    let shown = ink(&bench);
    assert!(shown.says("Select Approach - KTWF"));
    // Satellites lead there, which a small sign says.
    let [name, sign, level] = written_together(&shown, ["RNAV 08", " GPS ", "LPV"]);
    assert!(name.over.x < sign.over.x && sign.over.x < level.over.x);
    assert!(sign.over.h < name.over.h && level.over.h == name.over.h);
    work(&mut bench, "RNAV 08", ProcedureTouch::Choose(1));
    let shown = ink(&bench);
    let [_, _, level] = written_together(&shown, ["RNAV 08", " GPS ", "LPV"]);
    assert_eq!(level.colour, Theme::CYAN);
    for word in ["RNAV 08", "Vectors", "56311   W26A"] {
        assert_eq!(shown.word(word).colour, Theme::CYAN, "{word}");
    }
    let transition = ProcedureTouch::Selection(SelectionKey::Transition);
    work(&mut bench, "Transition", transition);
    work(&mut bench, "DRYAD", ProcedureTouch::Choose(1));
    assert_eq!(ink(&bench).word("DRYAD").colour, Theme::CYAN);
    let load = ProcedureTouch::Selection(SelectionKey::LoadAndActivate);
    work(&mut bench, "Load APPR", load);
    assert!(matches!(bench.page(), PageView::Planning(_)));
}

// Fig. 6-22 and 6-23.
#[test]
fn an_approach_in_the_plan_stands_on_its_key_with_the_keys_that_fly_it() {
    let mut bench = loaded();
    let shown = ink(&bench);
    for word in ["KONP RNAV 16", "LNAV/VNAV"] {
        assert_eq!(shown.word(word).colour, Theme::CYAN, "{word}");
    }
    let named = shown.words.iter().filter(|word| word.text == "Activate");
    let colours: Vec<_> = named.map(|word| word.colour).collect();
    assert_eq!(colours, [Theme::WHITE, Theme::WHITE, Theme::DISABLED]);
    work(
        &mut bench,
        "KONP RNAV 16",
        ProcedureTouch::Kind(ProcedureKind::Approach),
    );
    let shown = ink(&bench);
    assert!(shown.says("Approach Options") && shown.says("Activate Approach"));
    assert_eq!(shown.word("Vectors").colour, Theme::WHITE);
    let remove = ProcedureTouch::Option(OptionKey::Remove);
    work(&mut bench, "Remove", remove);
    let shown = ink(&bench);
    assert!(shown.says("Remove Approach?") && shown.says("KONP RNAV 16"));
    work(&mut bench, "OK", ProcedureTouch::Accept);
    let PageView::Procedures(ProceduresView::Overview(view)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(view.keys[2], (FlyKey::Missed, false));
}

// Fig. 6-21.
#[test]
fn the_question_at_the_missed_approach_point_covers_the_page_and_is_answered_first() {
    let mut bench = missed();
    let shown = ink(&bench);
    for word in ["Missed Approach", "Waypoint Reached", "Suspended"] {
        assert!(shown.says(word), "{word}");
    }
    // Nothing that lies beneath it takes the finger.
    let screen = bench.unit.screen().unwrap();
    for y in (0..287).step_by(5) {
        for x in (0..600).step_by(5) {
            let touch = touched(&screen, [x as f32, y as f32]);
            let is_open = matches!(touch, None | Some(Touch::Window(_) | Touch::ActiveWindow));
            assert!(is_open, "{x} {y} {touch:?}");
        }
    }
    press_word(&mut bench, "Activate GPS", Touch::Window(WindowKey::Missed));
}

/// Sees that `lines` stand on the key for `touch`, inside it and off each other, with what hangs
/// under a line. A page under a window can have the same words, so the last drawn count.
fn has_room(bench: &Bench, touch: Touch, lines: &[&str]) {
    let screen = bench.unit.screen().unwrap();
    let shown = ink(bench);
    let on_key = |x, y| assert_eq!(touched(&screen, [x, y]), Some(touch), "{lines:?}");
    let rooms = lines.iter().map(|line| {
        let on_top = shown.words.iter().rfind(|word| word.text == *line);
        let Rect { x, y, w, h } = on_top.unwrap().over;
        Rect::new(x, y, w, 1.25 * h)
    });
    let rooms: Vec<_> = rooms.collect();
    for room in &rooms {
        on_key(room.centre().x, room.y - 2.0);
        on_key(room.centre().x, room.bottom() + 2.0);
    }
    for pair in rooms.windows(2) {
        assert!(pair[0].bottom() <= pair[1].y, "{lines:?}");
    }
}

#[test]
fn a_key_with_three_lines_has_room_for_them() {
    let mut bench = loaded();
    let vectors = ProcedureTouch::Fly(FlyKey::Vectors);
    has_room(&bench, Touch::Procedures(vectors), &["Vectors", "To Final"]);
    let approach = ProcedureTouch::Kind(ProcedureKind::Approach);
    let lines = ["Approach", "KONP RNAV 16", "LNAV/VNAV"];
    has_room(&bench, Touch::Procedures(approach), &lines);
    press(&mut bench, Touch::Procedures(approach));
    let vectors = ProcedureTouch::Option(OptionKey::Fly(FlyKey::Vectors));
    has_room(&bench, Touch::Procedures(vectors), &["Vectors", "to Final"]);
    let lines = ["Activate GPS", "Missed", "Approach"];
    has_room(&missed(), Touch::Window(WindowKey::Missed), &lines);
}

#[test]
fn what_has_the_channel_stands_under_its_field() {
    let mut bench = opened(procedures());
    let approach = ProcedureTouch::Kind(ProcedureKind::Approach);
    work(&mut bench, "Approach", approach);
    let channel = ProcedureTouch::Selection(SelectionKey::Channel);
    work(&mut bench, "Channel / ID", channel);
    for digit in [5, 6, 3, 1] {
        press_word(&mut bench, &digit.to_string(), Touch::Digit(digit));
    }
    assert!(ink(&bench).says("Not found"));
    press_word(&mut bench, "1", Touch::Digit(1));
    let shown = ink(&bench);
    assert!(shown.says("RNAV 26") && shown.says("LPV"));
    shows(&bench, "56311", "ttttl");
    press_word(&mut bench, "Enter", Touch::Enter);
    assert_eq!(ink(&bench).word("56311   W26A").colour, Theme::CYAN);
}

#[test]
fn the_question_about_a_hold_names_its_fix() {
    let mut bench = hold();
    let shown = ink(&bench);
    assert!(shown.says("Holding Pattern") && shown.says("HAZZL"));
    // The words of both keys stand in the same lines.
    let (fly, skip) = (shown.word("Fly").over, shown.word("Skip").over);
    assert!((fly.y - skip.y).abs() < 0.1, "{fly:?} {skip:?}");
    press_word(&mut bench, "Skip", Touch::Window(WindowKey::SkipHold));
}

// Fig. 6-2 to 6-5.
#[test]
fn a_departure_is_put_together_with_the_finger() {
    let mut bench = opened(procedures());
    let departure = ProcedureTouch::Kind(ProcedureKind::Departure);
    work(&mut bench, "Departure", departure);
    assert!(ink(&bench).says("Select Departure - KSLE"));
    work(&mut bench, "SNAKO1", ProcedureTouch::Choose(0));
    assert!(ink(&bench).says("Select Transition - KSLE SNAKO1"));
    work(&mut bench, "DRYAD", ProcedureTouch::Choose(1));
    assert!(ink(&bench).says("Select Runway - KSLE SNAKO1"));
    work(&mut bench, "RW25", ProcedureTouch::Choose(1));
    let shown = ink(&bench);
    assert!(shown.says("PROC - Departure"));
    let [runway, transition] = ["RW25", "DRYAD"].map(|word| shown.word(word));
    assert_eq!([runway.colour, transition.colour], [Theme::CYAN; 2]);
    assert!(runway.over.x < transition.over.x);
    let load = ProcedureTouch::Selection(SelectionKey::Load);
    work(&mut bench, "Load", load);
    assert!(matches!(bench.page(), PageView::Planning(_)));
}

// Fig. 6-9 to 6-12.
#[test]
fn an_arrival_has_its_transition_before_its_runway() {
    let mut bench = opened(procedures());
    work(
        &mut bench,
        "Arrival",
        ProcedureTouch::Kind(ProcedureKind::Arrival),
    );
    let shown = ink(&bench);
    for dead in ["Transition", "Runway", "Preview", "Load"] {
        assert_eq!(shown.word(dead).colour, Theme::DISABLED, "{dead}");
    }
    let arrival = ProcedureTouch::Selection(SelectionKey::Procedure);
    work(&mut bench, "Arrival", arrival);
    work(&mut bench, "MOTIF3", ProcedureTouch::Choose(2));
    let transition = ProcedureTouch::Selection(SelectionKey::Transition);
    work(&mut bench, "Transition", transition);
    work(&mut bench, "DRYAD", ProcedureTouch::Choose(1));
    let shown = ink(&bench);
    assert!(shown.word("DRYAD").over.x < shown.word("ALL").over.x);
}
