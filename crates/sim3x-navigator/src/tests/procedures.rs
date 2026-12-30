//! The pages with procedures (190-01004-03 Rev. P, sec. 6).

use super::plan::{REFUSED, place, plan, text};
use super::*;

mod picture;
mod reached;
mod routes;
mod window;

/// The approaches of an airport, more than are told at once.
const NUMBER: usize = 20;
/// A channel that two of them have.
const BOTH: u32 = 77_777;

fn approach(nth: usize) -> Procedure {
    Procedure {
        key: text(&format!("R{nth:02}")),
        kind: ProcedureKind::Approach,
        name: text(&format!("RNAV {nth:02}")),
        level: Some(text("LPV")),
        channel: Some(Channel {
            number: 90_000 + nth as u32,
            ident: text("W26A"),
        }),
        transition: Some(Transition::Vectors),
        runway: None,
    }
}

/// What the databases answer: 20 approaches at KTWF and none anywhere else, each with a way in
/// from vectors and from two fixes.
fn answer(query: ProcedureQuery) -> ProcedureAnswer {
    let rows: Vec<ProcedureRow> = match query.list {
        ProcedureList::Procedures {
            airport,
            kind: ProcedureKind::Approach,
        } if airport == text("KTWF") => {
            let all = (1..=NUMBER).map(approach);
            all.map(ProcedureRow::Procedure).collect()
        }
        ProcedureList::Procedures { airport, kind } => routes::of(airport, kind),
        ProcedureList::Every { airport } => {
            let approaches = [1, 2].map(approach).map(ProcedureRow::Procedure);
            let arrivals = routes::of(airport, ProcedureKind::Arrival);
            let departures = routes::of(airport, ProcedureKind::Departure);
            let all = approaches.into_iter().chain(departures).chain(arrivals);
            all.collect()
        }
        ProcedureList::Runways { .. } => ["RW07", "RW25"]
            .map(|ident| ProcedureRow::Runway(ForRunway::One(text(ident))))
            .to_vec(),
        ProcedureList::Channel { number: BOTH, .. } => {
            [3, 4].map(approach).map(ProcedureRow::Procedure).to_vec()
        }
        ProcedureList::Channel { number, .. } => {
            let all = (1..=NUMBER).map(approach);
            let such = all.filter(|it| it.channel.unwrap().number == number);
            such.map(ProcedureRow::Procedure).collect()
        }
        ProcedureList::Transitions { .. } => [
            Transition::Vectors,
            Transition::Fix(text("DRYAD")),
            Transition::Fix(text("HAZZL")),
        ]
        .map(ProcedureRow::Transition)
        .to_vec(),
    };
    let mut told = rows.iter().copied().skip(query.from);
    ProcedureAnswer {
        query,
        count: rows.len(),
        rows: std::array::from_fn(|_| told.next()),
    }
}

fn loaded(name: &str) -> LoadedProcedure {
    LoadedProcedure {
        airport: text("KTWF"),
        name: text(name),
        level: Some(text("LPV")),
    }
}

/// A plan to Twin Falls without a procedure.
fn nothing_loaded() -> Procedures {
    Procedures {
        airports: [Some(text("KBOI")), Some(text("KTWF")), Some(text("KTWF"))],
        ..Procedures::default()
    }
}

/// The page with the procedures of a plan that has `procedures`.
fn opened(procedures: Procedures) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan(&["KBOI", "KTWF"], Some(1)));
    bench.has(procedures);
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::Procedures)).unwrap();
    bench
}

/// The page on which an approach is put together.
fn selecting() -> Bench {
    let mut bench = opened(nothing_loaded());
    bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
    bench
}

impl Bench {
    /// The plan has these `procedures`.
    fn has(&mut self, procedures: Procedures) {
        self.inputs.plan.as_mut().unwrap().procedures = procedures;
    }

    /// Touches it, and answers what the unit asks then.
    fn of_procedures(&mut self, touch: ProcedureTouch) -> Result<(), Refused> {
        let done = self.touch(Touch::Procedures(touch));
        self.look_up_procedures();
        done
    }

    fn do_it(&mut self, touch: ProcedureTouch) {
        self.of_procedures(touch).unwrap();
    }

    fn select(&mut self, key: SelectionKey) {
        self.do_it(ProcedureTouch::Selection(key));
    }

    fn look_up_procedures(&mut self) {
        if let Some(query) = self.unit.asks_procedures() {
            self.inputs.page = Some(PageAnswer::Procedures(answer(query)));
        }
        self.wait(STEP_S);
    }

    fn requested(&mut self) -> Option<ProcedureRequest> {
        self.unit.take_request().map(|request| match request {
            PlanRequest::Procedure(request) => request,
            request => panic!("{request:?}"),
        })
    }
}

fn shown(bench: &Bench) -> ProceduresView {
    match bench.view().page {
        PageView::Procedures(view) => view,
        page => panic!("{page:?}"),
    }
}

fn selection(bench: &Bench) -> SelectionView {
    match shown(bench) {
        ProceduresView::Selection(view) => view,
        page => panic!("{page:?}"),
    }
}

/// The keys of the page that do something.
fn keys(bench: &Bench) -> Vec<SelectionKey> {
    let keys = selection(bench).keys.into_iter().flatten();
    keys.filter_map(|(key, works)| works.then_some(key))
        .collect()
}

/// The rows in view, and which of them is the chosen one.
fn rows(bench: &Bench) -> (Vec<String>, Option<usize>) {
    let ProceduresView::List(view) = shown(bench) else {
        panic!("{:?}", shown(bench));
    };
    let lines = view.lines.into_iter().flatten();
    let named = lines.map(|(row, _)| match row {
        ProcedureRow::Procedure(row) => row.name.as_str().to_owned(),
        ProcedureRow::Transition(row) => row.as_str().to_owned(),
        ProcedureRow::Runway(row) => row.as_str().to_owned(),
    });
    let is_chosen = |line: &Option<(ProcedureRow, bool)>| line.is_some_and(|(_, chosen)| chosen);
    (named.collect(), view.lines.iter().position(is_chosen))
}

// Fig. 6-2: the keys beside an empty plan are grey.
#[test]
fn the_page_of_the_procedures_has_dashes_until_one_is_loaded() {
    let mut bench = opened(nothing_loaded());
    let ProceduresView::Overview(view) = shown(&bench) else {
        panic!("{:?}", shown(&bench));
    };
    assert_eq!(view.kinds, ProcedureKind::ALL.map(|kind| (kind, None)));
    assert_eq!(view.keys, FlyKey::ALL.map(|key| (key, false)));
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    for key in FlyKey::ALL {
        assert_eq!(bench.of_procedures(ProcedureTouch::Fly(key)), REFUSED);
    }
    assert_eq!(bench.requested(), None);
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.view().page, PageView::Home(_)));
}

// Sec. 6.4, fig. 6-16 to 6-19.
#[test]
fn an_approach_is_chosen_from_the_lists_of_the_destination() {
    let mut bench = selecting();
    let view = selection(&bench);
    assert_eq!(view.airport, Some(text("KTWF")));
    assert_eq!((view.chosen, view.transition), (None, None));
    let first = [
        SelectionKey::Airport,
        SelectionKey::Procedure,
        SelectionKey::Channel,
    ];
    assert_eq!(keys(&bench), first);
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(
        bench.of_procedures(ProcedureTouch::Selection(SelectionKey::Load)),
        REFUSED
    );

    bench.select(SelectionKey::Procedure);
    assert_eq!(
        rows(&bench),
        (
            vec!["RNAV 01".into(), "RNAV 02".into(), "RNAV 03".into()],
            None
        )
    );
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.do_it(ProcedureTouch::Choose(1));
    // From vectors, until the crew wants another way.
    let view = selection(&bench);
    assert_eq!(view.chosen, Some(approach(2)));
    assert_eq!(view.transition, Some(Transition::Vectors));
    let shown = SelectionKey::ALL.into_iter();
    let shown: Vec<_> = shown.filter(|key| *key != SelectionKey::Runway).collect();
    assert_eq!(keys(&bench), shown);

    bench.select(SelectionKey::Transition);
    assert_eq!(
        rows(&bench),
        (
            vec!["Vectors".into(), "DRYAD".into(), "HAZZL".into()],
            Some(0)
        )
    );
    bench.do_it(ProcedureTouch::Choose(2));
    let hazzl = Transition::Fix(text("HAZZL"));
    assert_eq!(selection(&bench).transition, Some(hazzl));
    // The lists show then what is chosen.
    bench.select(SelectionKey::Procedure);
    assert_eq!(rows(&bench).1, Some(1));
    assert_eq!(bench.of_procedures(ProcedureTouch::Choose(3)), REFUSED);
}

// Sec. 6.4: the plan is shown once an approach is in it.
#[test]
fn it_is_loaded_or_loaded_and_flown() {
    for (key, activates) in [
        (SelectionKey::Load, false),
        (SelectionKey::LoadAndActivate, true),
    ] {
        for (line, transition) in [(0, None), (1, Some(text("DRYAD")))] {
            let mut bench = selecting();
            bench.select(SelectionKey::Procedure);
            bench.do_it(ProcedureTouch::Choose(0));
            bench.select(SelectionKey::Transition);
            bench.do_it(ProcedureTouch::Choose(line));
            bench.select(key);
            let way = ProcedureWay {
                airport: text("KTWF"),
                key: text("R01"),
                transition,
                runway: None,
            };
            let load = ProcedureRequest::Load { way, activates };
            assert_eq!(bench.requested(), Some(load));
            let page = bench.view().page;
            assert!(matches!(page, PageView::Planning(PlanPageView::List(_))));
            bench.touch(Touch::Back).unwrap();
            assert!(matches!(bench.view().page, PageView::Home(_)));
        }
    }
}

#[test]
fn another_airport_has_other_approaches() {
    let mut bench = selecting();
    bench.select(SelectionKey::Procedure);
    bench.do_it(ProcedureTouch::Choose(0));
    bench.select(SelectionKey::Airport);
    bench.look_up("KGNG", &[place("KGNG", "Gooding")], None);
    bench.touch(Touch::Enter).unwrap();
    bench.look_up_procedures();
    let view = selection(&bench);
    assert_eq!(view.airport, Some(text("KGNG")));
    assert_eq!((view.chosen, view.transition), (None, None));
    // It has none.
    assert_eq!(keys(&bench), [SelectionKey::Airport, SelectionKey::Channel]);
    let list = ProcedureTouch::Selection(SelectionKey::Procedure);
    assert_eq!(bench.of_procedures(list), REFUSED);
}

#[test]
fn a_long_list_is_told_round_what_is_in_view() {
    let mut bench = selecting();
    bench.select(SelectionKey::Procedure);
    assert_eq!(bench.touch(Touch::Up), REFUSED);
    for _ in 3..NUMBER {
        bench.touch(Touch::Down).unwrap();
        bench.look_up_procedures();
    }
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    let query = bench.unit.asks_procedures().unwrap();
    assert!(query.from > 0 && query.from <= NUMBER - 3, "{query:?}");
    assert_eq!(rows(&bench).0, ["RNAV 18", "RNAV 19", "RNAV 20"]);
    // An answer about something else is none.
    let other = ProcedureList::Procedures {
        airport: text("KBOI"),
        kind: ProcedureKind::Approach,
    };
    let Some(PageAnswer::Procedures(told)) = &mut bench.inputs.page else {
        panic!("{:?}", bench.inputs.page);
    };
    told.query.list = other;
    bench.wait(STEP_S);
    assert_eq!(rows(&bench).0, [""; 0]);
    assert_eq!(
        bench.touch(Touch::Procedures(ProcedureTouch::Choose(0))),
        REFUSED
    );
}

// Sec. 6.6, fig. 6-22 and 6-23.
#[test]
fn an_approach_in_the_plan_is_flown_replaced_or_taken_out() {
    let mut told = nothing_loaded();
    told.loaded[2] = Some(loaded("RNAV 26"));
    (told.offers_vectors, told.offers_missed) = (true, true);
    let mut bench = opened(told);
    let ProceduresView::Overview(view) = shown(&bench) else {
        panic!("{:?}", shown(&bench));
    };
    assert_eq!(view.kinds[2], (ProcedureKind::Approach, told.loaded[2]));
    assert_eq!(view.keys.map(|(_, works)| works), [false, true, true]);
    let fly = |key| ProcedureTouch::Fly(key);
    assert_eq!(bench.of_procedures(fly(FlyKey::Approach)), REFUSED);
    bench.do_it(fly(FlyKey::Vectors));
    assert_eq!(
        bench.requested(),
        Some(ProcedureRequest::Fly(FlyKey::Vectors))
    );

    let options = |bench: &mut Bench| {
        bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
        match shown(bench) {
            ProceduresView::Options(view) => view.keys.map(|key| key.unwrap().1),
            page => panic!("{page:?}"),
        }
    };
    assert_eq!(options(&mut bench), [false, true, true, true, true]);
    bench.do_it(ProcedureTouch::Option(OptionKey::Fly(FlyKey::Missed)));
    assert_eq!(
        bench.requested(),
        Some(ProcedureRequest::Fly(FlyKey::Missed))
    );
    assert!(matches!(shown(&bench), ProceduresView::Overview(_)));

    options(&mut bench);
    bench.do_it(ProcedureTouch::Option(OptionKey::Select));
    assert_eq!(selection(&bench).airport, Some(text("KTWF")));
    assert_eq!(selection(&bench).chosen, None);
    bench.touch(Touch::Back).unwrap();

    bench.do_it(ProcedureTouch::Option(OptionKey::Remove));
    assert_eq!(
        shown(&bench),
        ProceduresView::Removes(ProcedureKind::Approach, told.loaded[2])
    );
    assert_eq!(bench.requested(), None, "it is asked first");
    bench.do_it(ProcedureTouch::Accept);
    let remove = ProcedureRequest::Remove(ProcedureKind::Approach);
    assert_eq!(bench.requested(), Some(remove));
    assert!(matches!(shown(&bench), ProceduresView::Overview(_)));
}

#[test]
fn without_a_plan_the_crew_enters_the_airport() {
    let mut bench = opened(Procedures::default());
    bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
    assert_eq!(selection(&bench).airport, None);
    assert_eq!(keys(&bench), [SelectionKey::Airport]);
    assert_eq!(bench.unit.asks_procedures(), None);
    for key in SelectionKey::ALL.into_iter().skip(1) {
        let touch = ProcedureTouch::Selection(key);
        assert_eq!(bench.of_procedures(touch), REFUSED, "{key:?}");
    }
}

impl Bench {
    /// On the keypad for a channel, with `number` in its field.
    fn type_channel(&mut self, number: u32) -> ChannelView {
        self.select(SelectionKey::Channel);
        for digit in number.to_string().bytes() {
            self.touch(Touch::Digit(digit - b'0')).unwrap();
            self.look_up_procedures();
        }
        match shown(self) {
            ProceduresView::Channel(view) => view,
            page => panic!("{page:?}"),
        }
    }
}

// Sec. 6.4, step 6.
#[test]
fn an_approach_is_found_by_its_channel() {
    let mut bench = selecting();
    let typed = bench.type_channel(90_007);
    assert_eq!((typed.found, typed.is_unknown), (Some(approach(7)), false));
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(bench.view().right, Right::Enter);
    bench.has_knobs_for_a_number();
    bench.touch(Touch::Enter).unwrap();
    let view = selection(&bench);
    assert_eq!(view.chosen, Some(approach(7)));
    assert_eq!(view.transition, Some(Transition::Vectors));
    // The keypad begins with that of the approach on the page.
    bench.select(SelectionKey::Channel);
    let ProceduresView::Channel(view) = shown(&bench) else {
        panic!("{:?}", shown(&bench));
    };
    assert_eq!(view.entry.value(), Some(90_007.0));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(selection(&bench).chosen, Some(approach(7)));

    let typed = bench.type_channel(12_345);
    assert_eq!((typed.found, typed.is_unknown), (None, true));
    assert_eq!(bench.touch(Touch::Enter), REFUSED);
}

#[test]
fn of_several_approaches_on_a_channel_the_crew_chooses() {
    let mut bench = selecting();
    bench.type_channel(BOTH);
    bench.touch(Touch::Enter).unwrap();
    bench.look_up_procedures();
    assert_eq!(rows(&bench).0, ["RNAV 03", "RNAV 04"]);
    bench.do_it(ProcedureTouch::Choose(1));
    assert_eq!(selection(&bench).chosen, Some(approach(4)));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(shown(&bench), ProceduresView::Overview(_)));
}
