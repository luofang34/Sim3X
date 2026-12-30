//! The sky for which the navigator asks (190-01004-03 Rev. P, sec. 14.3).

use sim3x_avionics::sensed::{Reception, Satellite};
use sim3x_navigator::{PredictionResult, PredictionTouch, UtilitiesView, UtilityKey, UtilityTouch};

use super::*;

/// The aircraft answers, and the unit goes on until it has judged them all.
#[test]
fn the_unit_judges_the_skies_that_it_is_told() {
    let mut planning = Planning::with(&["BRAVO"]);
    planning.bench.told.navigator.clock_utc_s = Some(1_798_200_000.0);
    planning.step();
    let utility = |touch| Touch::Utility(touch);
    let predict = |touch| utility(UtilityTouch::Prediction(touch));
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::Utilities));
    planning.touch(utility(UtilityTouch::Key(UtilityKey::Prediction)));
    planning.touch(predict(PredictionTouch::Waypoint));
    "KTST"
        .chars()
        .for_each(|sign| planning.touch(Touch::Sign(sign)));
    planning.touch(Touch::Enter);
    planning.touch(predict(PredictionTouch::Compute));
    let there: Vec<_> = (0..8_u8)
        .map(|nth| Satellite {
            prn: nth + 1,
            azimuth_deg: f32::from(nth) * 45.0,
            elevation_deg: if nth % 2 == 0 { 20.0 } else { 60.0 },
            reception: Reception::Used,
            ..Satellite::default()
        })
        .collect();
    let field = planning.world.named("KTST", planning.at()).remove(0).at;
    let mut skies = 0;
    while let Some(asked) = planning.bench.stack.navigator().unwrap().asks_sky() {
        assert!((asked.latitude.get() - field.lat_deg).abs() < 1e-6);
        assert!((asked.longitude.get() - field.lon_deg).abs() < 1e-6);
        planning.bench.told.navigator = planning.bench.told.navigator.predicting(asked, &there);
        planning.step();
        skies += 1;
        assert!(skies < 20, "it goes on for ever");
    }
    assert_eq!(skies, 7);
    match planning.page() {
        PageView::Utilities(UtilitiesView::Prediction(page)) => {
            assert_eq!(page.result, PredictionResult::Available);
        }
        page => panic!("{page:?}"),
    }
}
