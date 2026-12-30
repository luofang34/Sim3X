//! The displays and the navigator on the dimmed lines to the lights of the cockpit.

use avionics_base::readings::Volts;
use sim3x_avionics::command::Setting;
use sim3x_avionics::suite::light::{DIMMEST, by_photocell};
use sim3x_avionics::suite::settings::BacklightControl;
use sim3x_navigator::Setup;
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Fitting, Kept};

use super::*;
use crate::{LightLine, LightWiring, LineSetup, OnLine};

const PANEL: OnLine = OnLine {
    line: LightLine::Panel,
    setup: LineSetup::ON_28_VOLTS,
};
const RADIOS: OnLine = OnLine {
    line: LightLine::Radios,
    ..PANEL
};
/// Long enough for a unit to be where its line is.
const SETTLED_S: f64 = 30.0;

/// The aeroplane in flight by day on a live bus, with a navigator, its units `wired` so and the
/// displays told to go by the line.
fn wired(wiring: LightWiring) -> Flown {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = Some(Volts(28.0));
    let fitting = Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    };
    flown.deck.fit_units(&fitting, &Kept::default()).unwrap();
    flown.deck.lights = wiring;
    flown.control(BacklightControl::LightBus);
    flown
}

impl Flown {
    fn control(&mut self, control: BacklightControl) {
        let mut setup = self.deck.suite.settings.display;
        setup.backlight_control = control;
        self.send(Command::Set(Setting::Display(setup)));
    }

    /// The dimmers are turned so that their lines have these volts.
    fn dim(&mut self, radios: f64, panel: f64) {
        self.electrics.radio_lights = Some(Volts(radios));
        self.electrics.panel_lights = Some(Volts(panel));
    }

    /// How light the displays are.
    fn display_light(&self) -> f32 {
        let suite = &self.deck.suite;
        let sensed = &suite.sensed;
        let setup = suite.settings.display;
        setup.brightness(sensed.light_bus, sensed.cockpit_lux)
    }

    /// How light the navigator is.
    fn navigator_light(&self) -> f64 {
        self.deck.stack().navigator().unwrap().light().unwrap()
    }

    /// What suits the light in the cockpit.
    fn by_photocell(&self) -> f32 {
        by_photocell(self.deck.suite.sensed.cockpit_lux.unwrap())
    }
}

#[track_caller]
fn assert_near(light: impl Into<f64>, expected: impl Into<f64>) {
    let (light, expected) = (light.into(), expected.into());
    assert!((light - expected).abs() < 1e-3, "{light}, not {expected}");
}

#[test]
fn a_unit_that_is_on_no_line_does_not_heed_the_dimmers() {
    let mut flown = wired(LightWiring::NONE);
    flown.dim(12.0, 12.0);
    flown.fly(1.0);
    assert_eq!(flown.deck.suite.sensed.light_bus, None);
    let suits = flown.by_photocell();
    assert_near(flown.navigator_light(), suits);
}

/// A quarter and a half of the way from the least light, at 6 volts, to the most, at 24.
#[test]
fn each_unit_follows_the_line_that_it_is_wired_to() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        navigator: Some(RADIOS),
    });
    flown.dim(10.5, 15.0);
    flown.fly(1.0);
    assert_near(flown.navigator_light(), 0.325);
    assert_near(flown.display_light(), 0.55);
    flown.dim(28.0, 28.0);
    flown.fly(SETTLED_S);
    assert_near(flown.navigator_light(), 1.0);
    assert_near(flown.display_light(), 1.0);
}

/// The pilot turns the lights of the cockpit off in the morning. The screens do not go dark with them.
#[test]
fn with_the_dimmer_turned_down_the_units_go_by_their_photocells() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        navigator: Some(PANEL),
    });
    flown.dim(0.0, 7.0);
    flown.fly(1.0);
    assert_near(flown.display_light(), 0.15);
    flown.dim(0.0, 0.0);
    flown.fly(SETTLED_S);
    let suits = flown.by_photocell();
    assert!(suits > 0.9, "it is day: {suits}");
    assert_near(flown.display_light(), suits);
    assert_near(flown.navigator_light(), suits);
    assert_eq!(
        flown.deck.suite.sensed.light_bus,
        Some(0.0),
        "the line is still there to be chosen"
    );
}

#[test]
fn without_a_voltage_to_be_off_at_the_units_stay_at_their_least_light() {
    let never_off = OnLine {
        setup: LineSetup {
            off: Volts(0.0),
            ..LineSetup::ON_28_VOLTS
        },
        ..PANEL
    };
    let mut flown = wired(LightWiring {
        displays: Some(never_off),
        navigator: Some(never_off),
    });
    flown.dim(0.0, 0.0);
    flown.fly(1.0);
    assert_near(flown.display_light(), 0.1);
    assert_near(flown.navigator_light(), 0.1);
}

/// A screen must stay readable, whatever its installer has set.
#[test]
fn a_least_light_of_nothing_is_not_taken_for_a_dimmer_that_is_off() {
    let to_nothing = OnLine {
        setup: LineSetup {
            least: (Volts(6.0), 0.0),
            ..LineSetup::ON_28_VOLTS
        },
        ..PANEL
    };
    let mut flown = wired(LightWiring {
        displays: Some(to_nothing),
        ..LightWiring::NONE
    });
    flown.dim(0.0, 6.2);
    flown.fly(1.0);
    assert_near(flown.display_light(), DIMMEST);
}

/// Between 5.5 and 6.1 volts it stays with what it goes by.
#[test]
fn near_the_voltage_to_be_off_at_the_light_does_not_flicker() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        ..LightWiring::NONE
    });
    let mut goes_by_line = |volts: f64| {
        flown.dim(0.0, volts);
        flown.fly(SETTLED_S);
        flown.deck.suite.sensed.light_bus.unwrap() > 0.0
    };
    let turned = [6.0, 6.2, 5.9, 5.6, 5.4, 5.6, 6.0].map(&mut goes_by_line);
    assert_eq!(turned, [false, true, true, true, false, false, false]);
}

#[test]
fn the_light_follows_the_dimmer_in_a_few_seconds() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        ..LightWiring::NONE
    });
    flown.dim(0.0, 6.2);
    flown.fly(1.0);
    let before = flown.display_light();
    flown.dim(0.0, 24.0);
    flown.fly(2.0);
    let done = (flown.display_light() - before) / (1.0 - before);
    assert!((0.62..0.65).contains(&done), "{done}");
    flown.fly(8.0);
    assert!(flown.display_light() > 0.98);
}

#[test]
fn units_that_start_again_are_at_once_as_light_as_the_line_asks() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        navigator: Some(PANEL),
    });
    flown.dim(0.0, 24.0);
    flown.fly(1.0);
    flown.electrics.avionics_bus = Some(Volts(0.0));
    flown.dim(0.0, 0.0);
    flown.fly(3.0);
    flown.electrics.avionics_bus = Some(Volts(28.0));
    flown.dim(0.0, 15.0);
    flown.step();
    assert!(flown.deck.has_started());
    assert_eq!(flown.deck.suite.sensed.light_bus, Some(0.55));
}

#[test]
fn what_the_crew_sets_by_hand_goes_before_the_line() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        ..LightWiring::NONE
    });
    flown.control(BacklightControl::Manual);
    flown.dim(0.0, 15.0);
    flown.fly(1.0);
    assert_near(
        flown.display_light(),
        flown.deck.suite.settings.display.backlight,
    );
}

/// The displays have nothing then that they could be told to go by.
#[test]
fn an_aircraft_that_tells_of_no_line_offers_none() {
    let mut flown = wired(LightWiring {
        displays: Some(PANEL),
        navigator: Some(PANEL),
    });
    flown.electrics.radio_lights = Some(Volts(28.0));
    flown.fly(1.0);
    assert_eq!(flown.deck.suite.sensed.light_bus, None);
    let suits = flown.by_photocell();
    assert_near(flown.navigator_light(), suits);
}

/// Half as many volts mean the same on a line of 14 as on one of 28.
#[test]
fn a_line_of_14_volts_is_followed_as_one_of_28() {
    let mut on = [LineSetup::ON_28_VOLTS, LineSetup::ON_14_VOLTS].map(|setup| {
        wired(LightWiring {
            displays: Some(OnLine { setup, ..PANEL }),
            ..LightWiring::NONE
        })
    });
    for share in [0.0, 0.2, 0.22, 0.5, 0.8, 1.0] {
        let [of_28, of_14] = &mut on;
        of_28.dim(0.0, 28.0 * share);
        of_14.dim(0.0, 14.0 * share);
        let [first, second] = [of_28, of_14].map(|flown| {
            flown.fly(SETTLED_S);
            flown.display_light()
        });
        assert_near(first, second);
    }
}
