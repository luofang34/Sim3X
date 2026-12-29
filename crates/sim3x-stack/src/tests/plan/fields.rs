//! The values that the crew can have in a field (190-01004-03 Rev. P, table 1-1).

use sim3x_avionics::earth::wrap_360;
use sim3x_navigator::{
    AirTouch, FieldData, FieldTab, FieldValue, GuidanceTouch, HomeKey, SafeHeights, UtilitiesView,
    UtilityKey, UtilityTouch,
};

use super::guidance::guided;
use super::*;

impl Planning {
    /// The value that is called so, on the page.
    pub(super) fn value(&self, name: &str) -> Option<FieldValue> {
        let mut planning = self.clone_with(|_| {});
        planning.choose(&[name]);
        planning.shown()[0]
    }

    /// The first fields of the page show what is called so from now on.
    fn choose(&mut self, names: &[&str]) {
        self.guide(GuidanceTouch::Menu);
        self.guide(GuidanceTouch::Configure);
        for (place, name) in names.iter().enumerate() {
            self.guide(GuidanceTouch::Field(place));
            self.touch(Touch::Tab(FieldTab::Data));
            let nth = FieldData::ALL
                .iter()
                .position(|data| data.as_str() == *name);
            self.touch(Touch::Choice(nth.unwrap()));
        }
        self.touch(Touch::Back);
    }

    fn shown(&self) -> Vec<Option<FieldValue>> {
        let fields = self.guidance().fields.into_iter();
        fields.map(|field| field.unwrap().value).collect()
    }
}

/// Table 1-1. The last airport of the plan is not its end here.
#[test]
fn the_crew_reads_where_the_aircraft_is_from_its_airport_and_how_its_track_is_off() {
    let mut planning = guided();
    let airport = planning.world.named("KTST", planning.at()).remove(0).at;
    let flown = planning.flown().guidance.unwrap();
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = airport.moved(200.0, 12.5);
    fix.track_deg = wrap_360(flown.shown_deg + 5.0);
    planning.step();
    planning.step();
    let Some(FieldValue::Apart(from, far)) = planning.value("B/D APT") else {
        panic!("{:?}", planning.value("B/D APT"));
    };
    let variation_deg = planning.bench.suite.flight.variation_deg;
    assert!((from.direction.get() + variation_deg - 200.0).abs() < 1e-3);
    assert!((far.get() - 12.5).abs() < 1e-3);
    let Some(FieldValue::TrackError(right_deg)) = planning.value("TKE") else {
        panic!("{:?}", planning.value("TKE"));
    };
    let wanted = planning.flown().guidance.unwrap().shown_deg;
    let track = planning.bench.readings.navigator.fix.unwrap().track_deg;
    assert!((wrap_180(track - wanted) - right_deg).abs() < 1e-6);
}

/// What the display measures of the air, and what follows from it, is the same at both.
#[test]
fn the_air_is_that_of_the_display() {
    let planning = guided();
    let suite = &planning.bench.suite;
    let celsius = |name: &str| match planning.value(name) {
        Some(FieldValue::Temperature(celsius)) => celsius,
        value => panic!("{value:?}"),
    };
    let static_c = suite.sensed.air.unwrap().oat_c.unwrap();
    assert_eq!(celsius("OAT (static)"), static_c);
    // A knot is worth less than a hundredth of a degree at such a speed.
    let warmer = celsius("OAT (total)") - static_c;
    let kt = suite.flight.telling_tas_kt().unwrap();
    assert!((warmer - (kt / 87.2).powi(2)).abs() < 0.05, "{warmer}");
    let Some(FieldValue::Wind(from, wind_kt)) = planning.value("Wind") else {
        panic!("{:?}", planning.value("Wind"));
    };
    let wind = suite.flight.wind.unwrap();
    let shown_deg = from.direction.get() + suite.flight.variation_deg;
    assert!((wind_kt - wind.speed_kt()).abs() < 0.5);
    assert!(
        wrap_180(shown_deg - wind.from_deg()).abs() < 2.0,
        "{shown_deg}"
    );
}

/// Sec. 14.6. The display takes the airspeed as it is and the unit the temperature with the heat
/// of the speed, which is no difference at this one. The unit gets the altimeter with its setting
/// too (190-01115-01 Rev. BA, sec. 31.4.22).
#[test]
fn the_unit_works_out_the_same_air_from_what_the_display_measures() {
    let mut planning = guided();
    planning.bench.suite.selections.set_baro(30.52);
    planning.step();
    for touch in [
        Touch::Back,
        Touch::Home(HomeKey::Utilities),
        Touch::Utility(UtilityTouch::Key(UtilityKey::AirData)),
        Touch::Utility(UtilityTouch::Compute),
    ] {
        planning.touch(touch);
    }
    let results = |planning: &Planning| match planning.page() {
        PageView::Utilities(UtilitiesView::AirResults(page)) => page,
        page => panic!("{page:?}"),
    };
    let page = results(&planning);
    for touch in [
        UtilityTouch::Compute,
        UtilityTouch::Air(AirTouch::Sensors),
        UtilityTouch::Compute,
    ] {
        planning.touch(Touch::Utility(touch));
    }
    let entered_ft = results(&planning).density_ft.unwrap();
    assert!((entered_ft - page.density_ft.unwrap()).abs() < 1.0);
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    let PageView::Utilities(UtilitiesView::Air(entered)) = planning.page() else {
        panic!("{:?}", planning.page());
    };
    let [altitude, setting, ..] = entered
        .values
        .map(|value| value.and_then(|(_, value)| value));
    let air = planning.bench.suite.sensed.air.unwrap();
    assert_eq!(setting, Some(30.52));
    assert_eq!(altitude, planning.bench.suite.flight.altitude_ft);
    assert!(altitude.unwrap() > air.pressure_alt_ft + 500.0);
    let flight = &planning.bench.suite.flight;
    let true_kt = page.true_kt.unwrap() - flight.telling_tas_kt().unwrap();
    let density_ft = page.density_ft.unwrap() - flight.density_alt_ft.unwrap();
    let (_, wind_kt) = page.wind.unwrap();
    let wind_kt = wind_kt - flight.wind.unwrap().speed_kt();
    assert!(true_kt.abs() < 0.5, "{true_kt}");
    assert!(density_ft.abs() < 5.0, "{density_ft}");
    assert!(wind_kt.abs() < 0.5, "{wind_kt}");
}

/// Sec. 18.1: within ten nautical miles of the aircraft, and of the course that this unit flies.
#[test]
fn the_safe_heights_are_those_of_the_grid_under_the_navigators_own_course() {
    let mut planning = guided();
    planning.choose(&["MSA", "ESA"]);
    let heights = |planning: &Planning| {
        [0, 1].map(|place| match planning.shown()[place] {
            Some(FieldValue::Height(height)) => height.get(),
            value => panic!("{value:?}"),
        })
    };
    // It stands behind the 76th meridian, where the squares want 4,500 feet, and goes to the east.
    assert_eq!(heights(&planning)[0], 4_500.0);
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = FIELD;
    planning.step();
    planning.step();
    assert_eq!(heights(&planning)[0], 3_000.0);
    for (toward_deg, wanted) in [(90.0, 3_000.0), (270.0, 4_500.0)] {
        let mut end = planning.world.named("CHARL", planning.at()).remove(0);
        end.at = planning.at().moved(toward_deg, 14.0);
        planning
            .display(PlanCommand::DirectTo(end.into(), None))
            .unwrap();
        planning.step();
        planning.step();
        assert_eq!(heights(&planning), [3_000.0, wanted]);
    }
}

#[test]
fn the_databases_are_asked_for_safe_heights_only_while_the_crew_sees_them() {
    let planning = guided();
    let unit = planning.bench.stack.navigator().unwrap();
    assert!(!unit.shows_safe_heights());
    assert_eq!(planning.bench.told.navigator.safe, SafeHeights::NONE);
}
