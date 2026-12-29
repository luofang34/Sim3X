//! Whether satellites will be there (190-01004-03 Rev. P, sec. 14.3), and how the crew chooses the
//! day and the time for it.

mod chosen;
mod integrity;

use super::plan::{REFUSED, place};
use super::*;

/// Noon of the day of the tests, seconds.
const NOON_S: f64 = 20_812.5 * 86_400.0;

fn work(bench: &mut Bench, touch: UtilityTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(touch))
}

fn when(bench: &mut Bench, touch: WhenTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::When(touch))
}

fn predict(bench: &mut Bench, touch: PredictionTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::Prediction(touch))
}

fn tell_time(bench: &mut Bench, utc_s: Option<f64>) {
    bench.inputs.satellites.report = Some(PositionReport {
        utc: utc_s.and_then(|utc_s| Seconds::new(utc_s).ok()),
        ..report()
    });
    bench.wait(STEP_S);
}

/// A unit on the page, that is told the time.
fn arriving() -> Bench {
    let mut bench = Bench::new();
    tell_time(&mut bench, Some(NOON_S));
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::Prediction)).unwrap();
    bench
}

fn page(bench: &Bench) -> PredictionView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Prediction(page)) => page,
        page => panic!("{page:?}"),
    }
}

/// The day and the time on the page.
fn arrival(bench: &Bench) -> [String; 2] {
    let page = page(bench);
    [
        page.date.unwrap().to_string(),
        page.time.unwrap().to_string(),
    ]
}

/// Chooses an airport for the arrival.
fn choose_place(bench: &mut Bench) {
    predict(bench, PredictionTouch::Waypoint).unwrap();
    bench.look_up("KFRG", &[place("KFRG", "Republic")], None);
    bench.touch(Touch::Enter).unwrap();
}

/// So many satellites round the horizon, 45 degrees high, and one overhead.
fn round(count: u8) -> [Option<Sight>; SATELLITES] {
    std::array::from_fn(|nth| {
        let nth = nth as u8;
        (nth <= count).then(|| match nth.checked_sub(1) {
            None => Sight {
                azimuth_deg: 0.0,
                elevation_deg: 90.0,
            },
            Some(nth) => Sight {
                azimuth_deg: f32::from(nth) * 360.0 / f32::from(count),
                elevation_deg: 45.0,
            },
        })
    })
}

/// Answers what the unit asks, once.
fn answer(bench: &mut Bench, seen: [Option<Sight>; SATELLITES]) {
    let asked = bench.unit.asks_sky();
    bench.inputs.satellites.predicted = asked.map(|asked| SkyTold { asked, seen });
    bench.wait(STEP_S);
}

// Fig. 14-13
#[test]
fn it_begins_with_the_present_time_and_without_a_place() {
    let mut bench = arriving();
    assert_eq!(arrival(&bench), ["25-DEC-26", "12:00 UTC"]);
    let shown = page(&bench);
    assert_eq!((shown.waypoint, shown.can_compute), (None, false));
    assert_eq!(shown.result, PredictionResult::Unknown);
    assert_eq!(shown.result.as_str(), None);
    assert_eq!(predict(&mut bench, PredictionTouch::Compute), REFUSED);
    // The present goes on.
    tell_time(&mut bench, Some(NOON_S + 180.0));
    assert_eq!(arrival(&bench), ["25-DEC-26", "12:03 UTC"]);
    choose_place(&mut bench);
    let shown = page(&bench);
    assert_eq!(shown.waypoint, Some(place("KFRG", "Republic").waypoint));
    assert!(shown.can_compute);
    assert_eq!(bench.unit.asks_sky(), None, "nobody has asked for it");
}

/// Fig. 14-14, and 190-02046-01 Rev. A, "RAIM Prediction", for the quarter of an hour.
#[test]
fn it_judges_the_sky_from_before_the_arrival_until_after_it() {
    let mut bench = arriving();
    choose_place(&mut bench);
    predict(&mut bench, PredictionTouch::Compute).unwrap();
    let place = place("KFRG", "Republic").waypoint;
    let mut asked_for = Vec::new();
    while let Some(asked) = bench.unit.asks_sky() {
        assert_eq!(page(&bench).result.as_str(), Some("Computing"));
        assert!(!page(&bench).can_compute);
        assert_eq!(predict(&mut bench, PredictionTouch::Compute), REFUSED);
        assert_eq!(
            (asked.latitude, asked.longitude),
            (place.latitude, place.longitude)
        );
        asked_for.push(asked.utc.get() - NOON_S);
        // The clock goes on while it is at it.
        tell_time(&mut bench, Some(NOON_S + asked_for.len() as f64));
        answer(&mut bench, round(6));
    }
    assert_eq!(
        asked_for,
        [-900.0, -600.0, -300.0, 0.0, 300.0, 600.0, 900.0]
    );
    assert_eq!(page(&bench).result.as_str(), Some("RAIM Available"));
    assert!(page(&bench).can_compute);
}

#[test]
fn one_sky_that_is_too_empty_is_enough_for_no() {
    let mut bench = arriving();
    choose_place(&mut bench);
    predict(&mut bench, PredictionTouch::Compute).unwrap();
    for _ in 0..4 {
        answer(&mut bench, round(6));
        assert_eq!(page(&bench).result, PredictionResult::Computing);
    }
    answer(&mut bench, round(3));
    assert_eq!(page(&bench).result.as_str(), Some("RAIM Unavailable"));
    assert_eq!(bench.unit.asks_sky(), None);
}

#[test]
fn an_answer_to_another_question_is_none() {
    let mut bench = arriving();
    choose_place(&mut bench);
    predict(&mut bench, PredictionTouch::Compute).unwrap();
    let first = bench.unit.asks_sky();
    bench.wait(5.0);
    assert_eq!(bench.unit.asks_sky(), first, "nobody answers");
    answer(&mut bench, round(6));
    let second = bench.unit.asks_sky();
    assert_ne!(second, first);
    // The answer to the first is still there.
    bench.wait(5.0);
    assert_eq!(bench.unit.asks_sky(), second);
}

#[test]
fn what_is_known_holds_only_for_what_was_chosen() {
    let available = || {
        let mut bench = arriving();
        choose_place(&mut bench);
        predict(&mut bench, PredictionTouch::Compute).unwrap();
        while bench.unit.asks_sky().is_some() {
            answer(&mut bench, round(6));
        }
        assert_eq!(page(&bench).result, PredictionResult::Available);
        bench
    };
    let mut bench = available();
    choose_place(&mut bench);
    assert_eq!(page(&bench).result, PredictionResult::Unknown);
    for touch in [WhenTouch::Date, WhenTouch::Time] {
        let mut bench = available();
        when(&mut bench, touch).unwrap();
        bench.touch(Touch::Back).unwrap();
        assert_eq!(page(&bench).result, PredictionResult::Available);
        when(&mut bench, touch).unwrap();
        bench.touch(Touch::Enter).unwrap();
        assert_eq!(page(&bench).result, PredictionResult::Unknown, "{touch:?}");
    }
    let mut bench = available();
    predict(&mut bench, PredictionTouch::Compute).unwrap();
    assert!(bench.unit.asks_sky().is_some());
    bench.lose_supply();
    assert_eq!(bench.unit.asks_sky(), None);
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::Prediction)).unwrap();
    assert_eq!(page(&bench).waypoint, None);
    assert_eq!(page(&bench).result, PredictionResult::Unknown);
}
