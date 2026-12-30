//! The standby display beside the others.

use std::borrow::ToOwned;
use std::vec::Vec;

use sim3x_avionics::sensed::failures::NavigatorFailure;
use sim3x_avionics::suite::nav::{
    Bearing, BearingSource, Cdi, NavSource, SourceKind, ToFrom as AvionicsToFrom,
};
use sim3x_standby::{
    BearingKind, BearingPointer, Message, Nav, NavKind, StandbyDisplay, ToFrom, Wind,
};

use super::*;

impl Bench {
    fn standby(&self) -> &StandbyDisplay {
        self.stack.standby().unwrap()
    }

    fn messages(&self) -> Vec<Message> {
        let view = self.standby().view().unwrap();
        view.messages.into_iter().flatten().collect()
    }
}

/// 190-01112-12 Rev. M, table 1-2.
#[test]
fn it_says_that_it_hears_nothing_of_the_navigator() {
    let mut bench = Bench::new();
    bench.wait(120.0);
    assert_eq!(bench.messages(), []);
    let lost = Failure::Navigator(NavigatorFailure::Lost);
    bench.failures.fail(lost);
    bench.wait(1.0);
    assert_eq!(bench.messages(), [Message::NoNavigator]);
}

/// It is lit as the cockpit is until the crew sets its light.
#[test]
fn it_is_told_of_the_light_in_the_cockpit() {
    let mut bench = Bench::new();
    let light = |bench: &Bench| bench.standby().light();
    bench.readings.cockpit_lux = Some(100_000.0);
    bench.step();
    let day = light(&bench).unwrap();
    bench.readings.cockpit_lux = Some(0.1);
    bench.step();
    assert!(light(&bench).unwrap() < day);
}

/// 190-01112-12 Rev. M, sec. 1.5.2: the knob, pressed, opens the menu.
#[test]
fn its_knob_is_told_to_it() {
    let mut bench = Bench::new();
    let is_open = |bench: &Bench| bench.standby().view().unwrap().window.is_some();
    assert!(!is_open(&bench));
    bench.told.standby.knob_is_down = true;
    bench.step();
    assert!(is_open(&bench));
}

/// 190-01112-12 Rev. M, sec. 2.2 and 2.3: CDI, bearing pointers, distance, and wind flow from the
/// display into the standby HSI and clear when the navigator link is lost.
#[test]
fn standby_receives_nav_and_wind_and_drops_them_on_navigator_loss() {
    let mut bench = Bench::new();
    bench.wait(120.0);
    let mut suite = sim3x_avionics::Suite::new(sim3x_avionics::aircraft::n642sp());
    suite.nav.source = NavSource::Vloc(0);
    suite.nav.cdi = Cdi {
        kind: SourceKind::Vor,
        course_deg: 245.0,
        right: Some(0.5),
        flag: Some(AvionicsToFrom::From),
        across_nm: None,
        station_nm: Some(14.2),
        on_heading: false,
    };
    suite.nav.bearing_sources = [BearingSource::Gps, BearingSource::NearestAirport];
    suite.nav.bearings = [
        Bearing {
            bearing_deg: Some(180.0),
            ident: "KXYZ".to_owned(),
            distance_nm: Some(22.1),
        },
        Bearing {
            bearing_deg: Some(310.0),
            ident: "KABC".to_owned(),
            distance_nm: Some(6.4),
        },
    ];
    let nav = bench.stack.standby_nav(&suite).unwrap();
    assert_eq!(
        nav,
        Nav {
            kind: NavKind::Vor,
            course_deg: Some(245.0),
            deviation: Some(0.5),
            to_from: Some(ToFrom::From),
            distance_nm: Some(14.2),
            scale: None,
            bearings: [
                Some(BearingPointer {
                    kind: BearingKind::Gps,
                    bearing_deg: Some(180.0),
                    distance_nm: Some(22.1),
                }),
                Some(BearingPointer {
                    kind: BearingKind::NearestAirport,
                    bearing_deg: Some(310.0),
                    distance_nm: Some(6.4),
                }),
            ],
        }
    );
    let wind = Wind {
        speed_kt: 18.0,
        from_deg: 250.0,
    };
    bench.told.standby.nav = Some(nav);
    bench.told.standby.wind = Some(wind);
    bench.step();
    let view = bench.standby().view().unwrap();
    assert_eq!(view.nav, Some(nav));
    assert_eq!(view.wind, Some(wind));

    bench
        .failures
        .fail(Failure::Navigator(NavigatorFailure::Lost));
    bench.wait(1.0);
    let view = bench.standby().view().unwrap();
    assert_eq!(view.nav, None);
    assert_eq!(view.wind, None);
}
