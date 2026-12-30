//! What the keys of these pages do.

use sim3x_lines::{NavChannel, Refused};

use crate::frequency::Frequency;
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{PreviewWay, Purpose, Waypoint, WaypointKind};
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

use super::{AirportKey, InfoKey, InfoPage, InfoTouch, Lights, RunwayFacts, Service, Subject};

impl Navigator {
    /// Opens the page with the kinds of waypoints.
    pub(crate) fn open_info(&mut self) {
        self.open_page_of(InfoPage::Menu);
    }

    /// Opens the page of `waypoint`, from a list in which it stands.
    pub(crate) fn show_info(&mut self, waypoint: Waypoint) -> Result<(), Refused> {
        self.open_page_of(InfoPage::Point(waypoint.kind, Some(waypoint)));
        Ok(())
    }

    fn open_page_of(&mut self, page: InfoPage) {
        self.session.pages.open(Page::Info(page));
    }

    pub(crate) fn touch_info(&mut self, touch: InfoTouch) -> Result<(), Refused> {
        let Page::Info(page) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (page, touch) {
            (InfoPage::Menu, InfoTouch::Menu(InfoKey::Kind(kind))) => {
                self.open_page_of(InfoPage::Point(kind, None));
                Ok(())
            }
            (InfoPage::Menu, InfoTouch::Menu(InfoKey::User)) => {
                self.open_page_of(InfoPage::Point(WaypointKind::User, None));
                Ok(())
            }
            (InfoPage::Menu, InfoTouch::Menu(InfoKey::Create)) => {
                self.make_user();
                Ok(())
            }
            (InfoPage::Menu, InfoTouch::Menu(_))
            | (InfoPage::Point(_, None) | InfoPage::Airspace(_), InfoTouch::Preview) => {
                self.not_available()
            }
            (InfoPage::Point(_, Some(waypoint)), InfoTouch::Preview) => {
                self.open_preview(PreviewWay::Waypoint(waypoint));
                Ok(())
            }
            (InfoPage::Point(kind, _), InfoTouch::Waypoint) => self.open_ident(Purpose::Info(kind)),
            (InfoPage::Point(..), InfoTouch::Frequency) => self.load(self.range_frequency()),
            (InfoPage::Point(_, Some(airport)), InfoTouch::Airport(key)) => {
                self.work_airport(airport, key)
            }
            (InfoPage::Runway(airport, nth), InfoTouch::Runway) => {
                let page = InfoPage::Runways(airport, nth, Scroll::round(Some(nth)));
                self.open_page_of(page);
                Ok(())
            }
            (InfoPage::Runway(_, nth), InfoTouch::Lights) => {
                self.load(self.runway(nth).and_then(RunwayFacts::lit_by))
            }
            (InfoPage::Runways(airport, ..), InfoTouch::Choose(nth)) => {
                self.runway(nth).ok_or(Refused::KeyInhibited)?;
                self.session.pages.back();
                self.session.pages.shown = Page::Info(InfoPage::Runway(airport, nth));
                Ok(())
            }
            (InfoPage::Airspace(sector), InfoTouch::Frequencies) if self.service_count() > 0 => {
                let of = Subject::Airspace(sector);
                self.open_page_of(InfoPage::Services(of, Scroll::default()));
                Ok(())
            }
            (InfoPage::Services(_, scroll), InfoTouch::Service(line)) => {
                let service = self.service_place(scroll, line);
                self.load(service.map(|(_, service)| service.frequency))
            }
            (InfoPage::Services(of, scroll), InfoTouch::More(line)) => {
                let service = self.service_place(scroll, line);
                let known = service.filter(|(_, service)| service.details.is_some());
                let (nth, _) = known.ok_or(Refused::KeyInhibited)?;
                self.open_page_of(InfoPage::Service(of, nth));
                Ok(())
            }
            (InfoPage::Service(_, nth), InfoTouch::Detailed) => {
                self.load(self.service(nth).map(|service| service.frequency))
            }
            (InfoPage::Vrps(_, scroll), InfoTouch::Vrp(line)) => {
                let vrp = self.vrp_place(scroll, line).ok_or(Refused::KeyInhibited)?;
                self.show_info(vrp.waypoint)
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// Whether `key` on the page of an airport leads anywhere.
    pub(crate) fn airport_key_works(&self, key: AirportKey) -> bool {
        match key {
            AirportKey::Info => self.airport_facts().is_some(),
            AirportKey::Runways => self.runway_count() > 0,
            AirportKey::Vrps => self.vrp_count() > 0,
            AirportKey::Services => self.service_count() > 0,
            _ => true,
        }
    }

    fn work_airport(&mut self, airport: Waypoint, key: AirportKey) -> Result<(), Refused> {
        if airport.kind != WaypointKind::Airport || !self.airport_key_works(key) {
            return Err(Refused::KeyInhibited);
        }
        self.open_page_of(match key {
            AirportKey::Info => InfoPage::Airport(airport),
            AirportKey::Runways => InfoPage::Runway(airport, 0),
            AirportKey::Vrps => InfoPage::Vrps(airport, Scroll::default()),
            AirportKey::Services => {
                InfoPage::Services(Subject::Airport(airport), Scroll::default())
            }
            AirportKey::Procedures => return self.open_every_procedure(airport),
            AirportKey::Preview => {
                self.open_preview(PreviewWay::Waypoint(airport));
                return Ok(());
            }
            AirportKey::Weather => InfoPage::Weather(airport),
            AirportKey::Notices => InfoPage::Notices(airport, Scroll::default()),
        });
        Ok(())
    }

    /// Puts `frequency` into the standby window of its radio. That window is in view then, and
    /// the page stays (fig. 12-10).
    pub(crate) fn load(&mut self, frequency: Option<Frequency>) -> Result<(), Refused> {
        let frequency = self.tunable(frequency.ok_or(Refused::KeyInhibited)?)?;
        self.tune_standby(frequency)?;
        self.session.tuner.select(frequency.side());
        Ok(())
    }

    /// The frequency of the range that is shown. No radio here receives a beacon.
    pub(crate) fn range_frequency(&self) -> Option<Frequency> {
        NavChannel::new(self.facts()?.khz?).ok().map(Frequency::Nav)
    }

    pub(crate) fn runway(&self, nth: usize) -> Option<&RunwayFacts> {
        self.airport_facts()?.runways.iter().flatten().nth(nth)
    }

    pub(crate) fn runway_count(&self) -> usize {
        let runways = self.airport_facts().map(|airport| &airport.runways);
        runways.map_or(0, |runways| runways.iter().flatten().count())
    }

    /// The frequencies of the airport or of the airspace that is shown.
    fn services(&self) -> impl Iterator<Item = Service> {
        let of_airport = self.airport_facts().map(|airport| airport.services.iter());
        let of_airspace = self
            .airspace_facts()
            .map(|airspace| airspace.services.iter());
        let of_airport = of_airport.into_iter().flatten();
        let all = of_airport.chain(of_airspace.into_iter().flatten());
        all.flatten().copied()
    }

    pub(crate) fn service(&self, nth: usize) -> Option<Service> {
        self.services().nth(nth)
    }

    pub(crate) fn service_count(&self) -> usize {
        self.services().count()
    }

    /// The frequency in the `line`-th row in view, and its place in the whole list.
    fn service_place(&self, scroll: Scroll, line: usize) -> Option<(usize, Service)> {
        let first = scroll.first(self.service_count(), LINES_IN_VIEW);
        let nth = first.checked_add(line).filter(|_| line < LINES_IN_VIEW)?;
        Some((nth, self.service(nth)?))
    }

    pub(crate) fn vrp(&self, nth: usize) -> Option<&super::VrpEntry> {
        self.airport_facts()?.vrps.iter().flatten().nth(nth)
    }

    pub(crate) fn vrp_count(&self) -> usize {
        let vrps = self.airport_facts().map(|airport| &airport.vrps);
        vrps.map_or(0, |vrps| vrps.iter().flatten().count())
    }

    fn vrp_place(&self, scroll: Scroll, line: usize) -> Option<&super::VrpEntry> {
        let first = scroll.first(self.vrp_count(), LINES_IN_VIEW);
        let nth = first.checked_add(line).filter(|_| line < LINES_IN_VIEW)?;
        self.vrp(nth)
    }

    pub(crate) fn notam_count(&self) -> usize {
        let notams = self.airport_facts().map(|airport| &airport.notams);
        notams.map_or(0, |notams| notams.iter().flatten().count())
    }

    /// The rows of the list that `page` has, and how many of them are in view.
    pub(crate) fn info_rows(&self, page: InfoPage) -> [usize; 2] {
        match page {
            InfoPage::Runways(..) => [self.runway_count(), LINES_IN_VIEW],
            InfoPage::Services(..) => [self.service_count(), LINES_IN_VIEW],
            InfoPage::Vrps(..) => [self.vrp_count(), LINES_IN_VIEW],
            InfoPage::Notices(..) => [self.notam_count(), LINES_IN_VIEW],
            _ => [0, 0],
        }
    }

    /// `waypoint` stands on the page from which the keypad was opened.
    pub(crate) fn choose_info(&mut self, waypoint: Waypoint) -> Result<(), Refused> {
        while self.session.pages.back() {
            if let Page::Info(InfoPage::Point(_, chosen)) = &mut self.session.pages.shown {
                *chosen = Some(waypoint);
                return Ok(());
            }
        }
        Err(Refused::KeyInhibited)
    }
}

impl RunwayFacts {
    /// The frequency on which the crew switches its lights on.
    pub(crate) const fn lit_by(&self) -> Option<Frequency> {
        match self.lights {
            Lights::Piloted(frequency) => Some(frequency),
            Lights::Unknown | Lights::None | Lights::PartTime | Lights::FullTime => None,
        }
    }
}
