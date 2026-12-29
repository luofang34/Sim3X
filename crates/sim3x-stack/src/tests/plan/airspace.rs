//! What the databases tell the navigator of airspaces (190-01004-03 Rev. P, sec. 12.8).

use std::string::String;

use sim3x_avionics::navdata::{Airspace, AirspaceClass};
use sim3x_navigator::{
    AirspaceStatus, AirspaceView, AirspacesView, Alerts, Frequency, InfoTouch, InfoView,
    NearestKey, NearestTouch, NearestView, NoAirspace, SubKey, Switch, SystemKey,
};

use super::*;

/// An airspace three miles round a place `nm` to the east of the airport, up to 2500 feet.
fn space(name: &str, class: AirspaceClass, nm: f64) -> Airspace {
    let middle = FIELD.moved(90.0, nm);
    let sides = (0..60_u8).map(|side| middle.moved(f64::from(side) * 6.0, 3.0));
    Airspace {
        name: name.to_owned(),
        class,
        floor_ft: 0.0,
        ceiling_ft: 2_500.0,
        outline: sides.collect(),
        agency: Some("Approach".to_owned()),
    }
}

impl Planning {
    /// The list, among `spaces`, for a crew that has switched on the alerts of all kinds. The
    /// aircraft flies east over the airport, two miles a minute.
    fn among(spaces: &[Airspace]) -> Self {
        let mut planning = Self::new();
        planning.world.airspaces = spaces.to_vec();
        planning.fly_to(0.0, 90.0, 2_000.0);
        planning.alert_of(sim3x_navigator::Airspace::ALL);
        planning
    }

    /// Switches the alerts of these `kinds`, and opens the list.
    fn alert_of(&mut self, kinds: &[sim3x_navigator::Airspace]) {
        self.home();
        self.touch(Touch::Home(HomeKey::System));
        self.touch(Touch::System(SystemKey::Alerts));
        self.touch(Touch::Sub(SubKey::AirspaceOptions));
        for &kind in kinds {
            self.touch(Touch::Switch(Switch::Airspace(kind)));
        }
        self.home();
        self.touch(Touch::Home(HomeKey::Nearest));
        self.touch(Touch::Nearest(NearestTouch::Menu(NearestKey::Airspace)));
    }

    /// Goes back from page to page, up to the first.
    fn home(&mut self) {
        while !matches!(self.page(), PageView::Home(_)) {
            self.touch(Touch::Back);
        }
    }

    /// Sets the aircraft `nm` to the east of the airport.
    fn fly_to(&mut self, nm: f64, track_deg: f64, altitude_ft: f64) {
        let fix = self.bench.readings.navigator.fix.as_mut().unwrap();
        fix.at = FIELD.moved(90.0, nm);
        fix.altitude_ft = Some(altitude_ft);
        (fix.track_deg, fix.ground_speed_kt) = (track_deg, 120.0);
        for _ in 0..12 {
            self.step();
        }
    }

    fn airspaces(&self) -> AirspacesView {
        match self.page() {
            PageView::Nearest(NearestView::Airspaces(view)) => view,
            page => panic!("{page:?}"),
        }
    }

    /// The names in view with how each stands to the aircraft.
    fn statuses(&self) -> Vec<(String, AirspaceStatus)> {
        let lines = self.airspaces().lines.into_iter().flatten();
        lines
            .map(|near| (near.sector.name.as_str().to_owned(), near.status))
            .collect()
    }

    fn airspace(&self) -> AirspaceView {
        match self.page() {
            PageView::Info(InfoView::Airspace(view)) => view,
            page => panic!("{page:?}"),
        }
    }
}

// Fig. 12-18.
#[test]
fn the_airspaces_ahead_are_listed_in_the_order_in_which_they_are_entered() {
    let far = space("Far", AirspaceClass::B, 15.0);
    let next = space("Next", AirspaceClass::Restricted, 9.0);
    let round = space("Round", AirspaceClass::D, 1.0);
    let planning = Planning::among(&[far, next, round]);
    let told = planning.statuses();
    let expected = [
        ("Round", AirspaceStatus::Inside),
        ("Next", AirspaceStatus::Ahead),
        ("Far", AirspaceStatus::Ahead),
    ];
    assert_eq!(
        told,
        expected.map(|(name, status)| (name.to_owned(), status))
    );
    let lines = planning.airspaces().lines.map(Option::unwrap);
    let signs = lines.map(|near| near.sector.sign.as_str().to_owned());
    assert_eq!(signs, ["CL D", "RSTR", "CL B"]);
    // Six and twelve miles at two a minute.
    let [inside, next, far] = lines.map(|near| near.entry_s);
    assert_eq!(inside, None);
    assert!((next.unwrap() - 180.0).abs() < 2.0, "{next:?}");
    assert!((far.unwrap() - 360.0).abs() < 2.0, "{far:?}");
}

// Sec. 12.8 and 15.5.3: the alerts of prohibited airspace cannot be switched off.
#[test]
fn only_what_the_crew_has_chosen_is_listed_and_what_is_prohibited() {
    let all = [
        space("Bravo", AirspaceClass::B, 9.0),
        space("Echo", AirspaceClass::E, 9.0),
        space("No Entry", AirspaceClass::Prohibited, 9.0),
    ];
    let mut planning = Planning::among(&all);
    let names = |planning: &Planning| -> Vec<String> {
        planning
            .statuses()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    assert_eq!(names(&planning), ["Bravo", "No Entry"]);
    planning.alert_of(&[sim3x_navigator::Airspace::ClassB]);
    assert_eq!(names(&planning), ["No Entry"]);
}

#[test]
fn how_they_stand_follows_the_aircraft() {
    let mut planning = Planning::among(&[space("Next", AirspaceClass::D, 9.0)]);
    let status = |planning: &Planning| planning.statuses().first().map(|(_, status)| *status);
    assert_eq!(status(&planning), Some(AirspaceStatus::Ahead));
    planning.fly_to(4.5, 90.0, 2_000.0);
    assert_eq!(status(&planning), Some(AirspaceStatus::AheadAndNear));
    planning.fly_to(4.5, 360.0, 2_000.0);
    assert_eq!(status(&planning), Some(AirspaceStatus::Near));
    planning.fly_to(8.0, 90.0, 2_000.0);
    assert_eq!(status(&planning), Some(AirspaceStatus::Inside));
    // Above it, first within the buffer that a new unit has and then not.
    planning.fly_to(8.0, 90.0, 2_600.0);
    assert_eq!(status(&planning), Some(AirspaceStatus::Near));
    planning.fly_to(0.0, 90.0, 2_600.0);
    assert_eq!(status(&planning), Some(AirspaceStatus::Ahead));
    planning.fly_to(8.0, 90.0, 2_750.0);
    assert_eq!(status(&planning), None);
    planning.fly_to(14.5, 90.0, 2_000.0);
    assert_eq!(status(&planning), None, "it is behind");
    assert_eq!(planning.airspaces().none, Some(NoAirspace::Near));
}

#[test]
fn without_a_position_there_are_none() {
    let mut planning = Planning::among(&[space("Round", AirspaceClass::D, 0.0)]);
    planning.bench.readings.navigator.fix = None;
    for _ in 0..200 {
        planning.step();
    }
    assert_eq!(planning.statuses(), []);
    assert_eq!(planning.airspaces().none, Some(NoAirspace::Position));
}

/// What lies to the north is not ahead of an aircraft whose track is not known.
#[test]
fn without_a_track_or_a_speed_nothing_is_ahead() {
    let mut north = space("North", AirspaceClass::D, 0.0);
    for corner in &mut north.outline {
        *corner = corner.moved(0.0, 9.0);
    }
    let mut planning = Planning::among(&[north]);
    planning.fly_to(0.0, 0.0, 2_000.0);
    let ahead = [("North".to_owned(), AirspaceStatus::Ahead)];
    assert_eq!(planning.statuses(), ahead);
    planning.fly_to(0.0, f64::NAN, 2_000.0);
    assert_eq!(planning.statuses(), []);
    planning.fly_to(0.0, 0.0, 2_000.0);
    assert_eq!(planning.statuses(), ahead);
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.ground_speed_kt = f64::NAN;
    for _ in 0..12 {
        planning.step();
    }
    assert_eq!(planning.statuses(), []);
}

#[test]
fn the_databases_are_asked_again_only_once_the_aircraft_has_flown_on() {
    let mut planning = Planning::among(&[space("Next", AirspaceClass::D, 9.0)]);
    planning.world.airspaces.clear();
    planning.fly_to(1.5, 90.0, 2_000.0);
    assert_eq!(planning.statuses().len(), 1);
    assert_eq!(planning.airspaces().none, None);
    planning.fly_to(2.5, 90.0, 2_000.0);
    assert_eq!(planning.statuses(), []);
    assert_eq!(planning.airspaces().none, Some(NoAirspace::Database));
}

/// An aircraft that has hardly moved since the last look sees at once what the databases tell now.
#[test]
fn what_the_databases_tell_anew_is_looked_at_at_once() {
    let mut planning = Planning::among(&[space("Next", AirspaceClass::D, 9.0)]);
    planning.fly_to(1.995, 90.0, 2_000.0);
    assert_eq!(planning.statuses().len(), 1);
    planning.world.airspaces.clear();
    planning.fly_to(2.005, 90.0, 2_000.0);
    assert_eq!(planning.statuses(), []);
}

// Fig. 12-19.
#[test]
fn the_page_of_one_has_its_limits_and_frequencies() {
    let mut planning = Planning::among(&[space("Next", AirspaceClass::C, 9.0)]);
    planning.touch(Touch::Nearest(NearestTouch::Airspace(0)));
    let page = planning.airspace();
    assert_eq!(page.sector.name.as_str(), "Next");
    assert_eq!(page.sector.limits_ft, [0.0, 2_500.0]);
    assert_eq!(page.contact.as_str(), "Approach");
    let (status, entry_s) = page.standing.unwrap();
    assert_eq!(status, AirspaceStatus::Ahead);
    assert!((entry_s.unwrap() - 180.0).abs() < 2.0);

    // It is left behind while its page is shown.
    planning.fly_to(14.5, 90.0, 2_000.0);
    assert_eq!(planning.airspace().standing, None);
    assert!(planning.airspace().has_frequencies);
    planning.touch(Touch::Info(InfoTouch::Frequencies));
    let lines = match planning.page() {
        PageView::Info(InfoView::Services(view)) => view.lines,
        page => panic!("{page:?}"),
    };
    let khz = lines
        .into_iter()
        .flatten()
        .map(|line| match line.frequency {
            Frequency::Com(channel) => channel.khz(),
            Frequency::Nav(channel) => channel.khz(),
        });
    assert_eq!(khz.collect::<Vec<_>>(), [124_350, 133_475]);
}

#[test]
fn a_new_unit_has_all_alerts_off_and_a_buffer() {
    let planning = Planning::new();
    let unit = planning.bench.stack.navigator().unwrap();
    let Alerts {
        airspace,
        buffer_ft,
        ..
    } = unit.watches_airspaces().unwrap();
    assert_eq!((airspace, buffer_ft), ([false; 6], 200));
}
