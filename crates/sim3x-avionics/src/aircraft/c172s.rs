//! The Cessna 172S: a 180 hp fuel-injected four-seater with fixed gear and a fixed-pitch
//! propeller.
//!
//! Speeds, engine limits and loading come from the type's published limitations. The
//! empty weight and arm are those of the aircraft's own papers where they are known, and
//! else of a well-equipped example.

use super::{
    Aircraft, AutopilotFit, AutopilotLimits, BandKind, Category, EngineLimits, EngineProbes,
    EngineStrip, Gauge, GlideControl, LoadDial, MassLayout, Navigators, OwnProcedures, ScaleBand,
    SpeedFlag, SpeedMarks, SpeedUnit, StartupExtent, Station, StationKind,
};
use crate::checklists::{CheckItem, Checklist, Checklists, ListGroup, Placing};
use crate::suite::settings::DataBarSetup;
use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use BandKind::{Caution, Normal, Plain, Warning};

/// A gauge from `low` to `high` with `bands`, each with where it starts and ends.
pub(super) fn gauge(low: f64, high: f64, bands: &[(f64, f64, BandKind)]) -> Gauge {
    Gauge {
        low,
        high,
        bands: bands
            .iter()
            .map(|&(from, to, kind)| ScaleBand { from, to, kind })
            .collect(),
    }
}

fn volts() -> Gauge {
    gauge(
        20.0,
        33.0,
        &[
            (20.0, 24.5, Warning),
            (24.5, 27.0, Caution),
            (27.0, 29.5, Normal),
            (29.5, 32.0, Caution),
            (32.0, 33.0, Warning),
        ],
    )
}

fn engine() -> EngineLimits {
    EngineLimits {
        rated_hp: 180.0,
        rated_rpm: 2_700.0,
        manifold: Some(gauge(
            10.0,
            30.0,
            &[(10.0, 15.0, Plain), (15.0, 29.5, Normal)],
        )),
        rpm: gauge(
            0.0,
            3_000.0,
            &[
                (0.0, 2_100.0, Plain),
                (2_100.0, 2_700.0, Normal),
                (2_700.0, 3_000.0, Warning),
            ],
        ),
        fuel_flow: gauge(0.0, 20.0, &[(0.0, 12.0, Normal), (12.0, 20.0, Plain)]),
        oil_pressure: gauge(
            0.0,
            120.0,
            &[
                (0.0, 20.0, Warning),
                (20.0, 50.0, Caution),
                (50.0, 90.0, Normal),
                (90.0, 115.0, Caution),
                (115.0, 120.0, Warning),
            ],
        ),
        oil_temperature: gauge(
            75.0,
            250.0,
            &[
                (75.0, 100.0, Plain),
                (100.0, 245.0, Normal),
                (245.0, 250.0, Warning),
            ],
        ),
        cht: gauge(
            100.0,
            500.0,
            &[
                (100.0, 200.0, Plain),
                (200.0, 435.0, Normal),
                (435.0, 490.0, Caution),
                (490.0, 500.0, Warning),
            ],
        ),
        egt: gauge(1_000.0, 1_600.0, &[(1_000.0, 1_600.0, Plain)]),
        probes: EngineProbes::FOUR_CYLINDERS,
        fuel_pressure: gauge(
            0.0,
            35.0,
            &[
                (0.0, 14.0, Warning),
                (14.0, 30.0, Normal),
                (30.0, 35.0, Warning),
            ],
        ),
        fuel: gauge(
            0.0,
            26.5,
            &[
                (0.0, 1.5, Warning),
                (1.5, 5.0, Caution),
                (5.0, 26.5, Normal),
            ],
        ),
        volts: volts(),
        amps: gauge(-60.0, 60.0, &[(-60.0, -5.0, Caution), (-5.0, 60.0, Normal)]),
        alerted_at_rest: Vec::new(),
    }
}

/// The basic empty weight of `registration`, pounds, and its arm, inches. Full oil and the fuel
/// that cannot be used are in it: a flight model that has that fuel in its tanks has a lighter
/// empty aircraft, whose weight is not this one.
fn empty(registration: &str) -> (f64, f64) {
    match registration {
        // As it was weighed.
        "N642SP" => (1_697.42, 40.26),
        _ => (1_691.0, 39.9),
    }
}

fn mass(registration: &str) -> MassLayout {
    let station = |name: &str, kind, arm_in, max_lb| Station {
        name: name.to_owned(),
        kind,
        arm_in,
        max_lb,
    };
    let (empty_lb, empty_arm_in) = empty(registration);
    MassLayout {
        empty_lb,
        empty_arm_in,
        stations: vec![
            station("Front Seats", StationKind::Seats, 37.0, 800.0),
            station("Rear Seats", StationKind::Seats, 73.0, 800.0),
            station("Baggage A", StationKind::Baggage, 95.0, 120.0),
            station("Baggage B", StationKind::Baggage, 123.0, 50.0),
            station("Fuel", StationKind::Fuel, 48.0, 318.0),
        ],
        max_ramp_lb: 2_558.0,
        max_takeoff_lb: 2_550.0,
        max_landing_lb: 2_550.0,
        categories: vec![
            Category {
                name: "Normal Category".to_owned(),
                envelope: vec![
                    [35.0, 1_500.0],
                    [35.0, 1_950.0],
                    [41.0, 2_550.0],
                    [47.3, 2_550.0],
                    [47.3, 1_500.0],
                ],
            },
            Category {
                name: "Utility Category".to_owned(),
                envelope: vec![
                    [35.0, 1_500.0],
                    [35.0, 1_950.0],
                    [37.5, 2_200.0],
                    [40.5, 2_200.0],
                    [40.5, 1_500.0],
                ],
            },
        ],
    }
}

fn checklist(title: &str, items: &[(&str, &str)]) -> Checklist {
    let items = items.iter().map(|&(challenge, response)| CheckItem::Check {
        placing: Placing::In(0),
        challenge: challenge.to_owned(),
        response: Some(response.to_owned()),
    });
    Checklist {
        title: title.to_owned(),
        items: items.collect(),
    }
}

/// The checklists of `registration`.
fn checklists(registration: &str) -> Checklists {
    let mut normal = departure_checklists();
    normal.extend(arrival_checklists());
    let groups = [("Normal", normal), ("Emergency", emergency_checklists())];
    let groups = groups.map(|(name, lists)| ListGroup {
        name: name.to_owned(),
        lists,
    });
    Checklists {
        name: "Checklists".to_owned(),
        model: "Cessna 172S".to_owned(),
        aircraft: registration.to_owned(),
        manufacturer: "Cessna".to_owned(),
        groups: groups.into(),
        ..Checklists::default()
    }
}

fn departure_checklists() -> Vec<Checklist> {
    vec![
        checklist(
            "Before Start",
            &[
                ("Preflight inspection", "COMPLETE"),
                ("Seats, belts", "ADJUST, LOCK"),
                ("Brakes", "TEST, SET"),
                ("Circuit breakers", "IN"),
                ("Electrical equipment", "OFF"),
                ("Fuel selector", "BOTH"),
                ("Fuel shutoff valve", "ON"),
            ],
        ),
        checklist(
            "Engine Start",
            &[
                ("Throttle", "OPEN 1/4 IN"),
                ("Mixture", "IDLE CUTOFF"),
                ("Propeller area", "CLEAR"),
                ("Master switch", "ON"),
                ("Auxiliary pump", "ON"),
                ("Mixture", "RICH FOR 3-5 GPH, THEN CUTOFF"),
                ("Ignition", "START"),
                ("Mixture", "ADVANCE WHEN IT FIRES"),
                ("Oil pressure", "CHECK"),
                ("Auxiliary pump", "OFF"),
                ("Avionics", "ON"),
            ],
        ),
        checklist(
            "Before Takeoff",
            &[
                ("Flight controls", "FREE, CORRECT"),
                ("Flight instruments", "CHECK, SET"),
                ("Autopilot", "ENGAGE, DISCONNECT"),
                ("Fuel quantity", "CHECK"),
                ("Throttle", "1800 RPM"),
                ("Magnetos", "CHECK, 150 MAX, 50 DIFF"),
                ("Engine instruments", "CHECK"),
                ("Throttle", "IDLE CHECK, 1000 RPM"),
                ("Elevator trim", "TAKEOFF"),
                ("Flaps", "0-10"),
                ("Transponder", "ALT"),
                ("Doors, windows", "CLOSED"),
            ],
        ),
    ]
}

fn arrival_checklists() -> Vec<Checklist> {
    vec![
        checklist(
            "Climb",
            &[
                ("Airspeed", "70-85 KIAS"),
                ("Throttle", "FULL"),
                ("Mixture", "RICH; LEAN ABOVE 3000 FT"),
            ],
        ),
        checklist(
            "Cruise",
            &[
                ("Power", "2000-2700 RPM"),
                ("Elevator trim", "ADJUST"),
                ("Mixture", "LEAN"),
            ],
        ),
        checklist(
            "Before Landing",
            &[
                ("Seats, belts", "SECURE"),
                ("Fuel selector", "BOTH"),
                ("Mixture", "RICH"),
                ("Landing light", "ON"),
                ("Autopilot", "OFF"),
                ("Flaps", "AS NEEDED"),
                ("Airspeed", "60-70 KIAS"),
            ],
        ),
        checklist(
            "Shutdown",
            &[
                ("Parking brake", "SET"),
                ("Avionics, electrical", "OFF"),
                ("Mixture", "IDLE CUTOFF"),
                ("Ignition", "OFF"),
                ("Master switch", "OFF"),
                ("Control lock", "INSTALL"),
            ],
        ),
    ]
}

fn emergency_checklists() -> Vec<Checklist> {
    vec![
        checklist(
            "Engine Failure in Flight",
            &[
                ("Airspeed", "68 KIAS"),
                ("Fuel shutoff valve", "ON"),
                ("Fuel selector", "BOTH"),
                ("Auxiliary pump", "ON"),
                ("Mixture", "RICH"),
                ("Ignition", "BOTH"),
            ],
        ),
        checklist(
            "Forced Landing",
            &[
                ("Airspeed", "70 KIAS, 65 WITH FLAPS"),
                ("Mixture", "IDLE CUTOFF"),
                ("Fuel shutoff valve", "OFF"),
                ("Ignition", "OFF"),
                ("Flaps", "AS NEEDED, 30"),
                ("Master switch", "OFF"),
                ("Doors", "UNLATCH"),
                ("Touchdown", "SLIGHTLY TAIL LOW"),
            ],
        ),
        checklist(
            "Engine Fire in Flight",
            &[
                ("Mixture", "IDLE CUTOFF"),
                ("Fuel shutoff valve", "OFF"),
                ("Auxiliary pump", "OFF"),
                ("Master switch", "OFF"),
                ("Cabin heat, air", "OFF"),
                ("Airspeed", "100 KIAS"),
            ],
        ),
        checklist(
            "Low Volts",
            &[
                ("Avionics", "OFF"),
                ("Alternator breaker", "CHECK IN"),
                ("Master switch", "OFF, THEN ON"),
                ("Low volts message", "CHECK OUT"),
                ("Avionics", "ON"),
                ("If it returns", "ALTERNATOR OFF, SHED LOAD"),
            ],
        ),
    ]
}

fn speeds() -> SpeedMarks {
    SpeedMarks {
        stall_flaps_kt: 40.0,
        stall_clean_kt: 48.0,
        full_flaps_kt: 85.0,
        first_flaps_kt: 110.0,
        rough_air_kt: 129.0,
        never_exceed_kt: 163.0,
        never_exceed_tas_kt: None,
        never_exceed_mach: None,
    }
}

/// The Cessna 172S `registration`.
#[must_use]
pub fn c172s(registration: &str) -> Aircraft {
    let flag = |letter, kt| SpeedFlag { letter, kt };
    Aircraft {
        registration: registration.to_owned(),
        type_name: "C172S".to_owned(),
        speed_unit: SpeedUnit::Knots,
        speeds: speeds(),
        flags: vec![
            flag('A', 105.0),
            flag('Y', 74.0),
            flag('G', 68.0),
            flag('X', 62.0),
            flag('R', 55.0),
        ],
        // The limits of the normal category with the flaps up; its handbook has no others.
        load_dial: Some(LoadDial {
            scale_g: [-2.0, 4.0],
            red_g: Some([-1.52, 3.8]),
            yellow_g: None,
        }),
        glide_kt: 68.0,
        glide_ratio: 9.0,
        // Its handbook names neither a least runway nor a greatest gust.
        glide_limits: super::GlideLimits::default(),
        engine: engine(),
        strip: EngineStrip::default(),
        startup: StartupExtent::Whole,
        data_bar: DataBarSetup::default(),
        total_time: super::TotalTime::OilPressure,
        fuel_capacity_gal: 53.0,
        fuel_tabs_gal: 35.0,
        fuel_lb_per_gal: 6.0,
        // Set by whoever installs the display; close to the ground the terrain of the
        // database is no measure of the height.
        least_height_ft: 100.0,
        com_radios: 2,
        nav_receivers: 2,
        navigators: Navigators {
            external: true,
            own_procedures: OwnProcedures::None,
            emergency_glide: GlideControl::None,
        },
        fitted: super::Fitted {
            incidence_probe: true,
            audio_panel: super::AudioPanelKind::Remote,
            ..super::Fitted::default()
        },
        autopilot: AutopilotLimits {
            // The supplement of the autopilot gives the fastest from the speed never to be
            // exceeded: 10 knots less, and on again at 15 less. A pilot who flies by hand is
            // pushed back at one more.
            speed_kt: [60.0, 153.0],
            recovered_speed_kt: [65.0, 148.0],
            pitch_deg: [-15.0, 20.0],
            bank_deg: 30.0,
            attitude_deg: [50.0, 75.0],
            takeoff_pitch_deg: 7.0,
            climb_kt: 74.0,
            fit: AutopilotFit {
                yaw_damper: false,
                level_key: true,
                track_mode: true,
                takeoff_mode: true,
                flies_go_around: true,
            },
            protected_bank_deg: [45.0, 30.0],
            protected_pitch_deg: [-15.0, 20.0],
            protected_speed_kt: [50.0, 164.0],
        },
        mass: mass(registration),
        checklists: checklists(registration),
    }
}

/// The same aircraft with another external navigator, which can steer an emergency glide,
/// and a switch on its panel that asks for one.
#[must_use]
pub fn c172s_with_glide(registration: &str) -> Aircraft {
    let mut aircraft = c172s(registration);
    aircraft.navigators.emergency_glide = GlideControl::Switch;
    aircraft
}
