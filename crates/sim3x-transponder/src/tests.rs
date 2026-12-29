//! The unit by its requirements. The comment before each test names those it is for.

extern crate std;

mod codes;
mod entry;
mod flight;
mod lines;
mod modes;
mod pages;
mod power;
mod today;

use std::vec::Vec;

use sim3x_lines::{
    Accuracy, Code, Direction, FlightId, GroundSpeed, Height, Latitude, Longitude, PositionKind,
    PositionReport, PressureAltitude, Refused, Seconds, ToTransponder, TransponderMode,
    TransponderRequest, TransponderState,
};

use crate::{
    Answer, BroadcastAltitude, Figures, FlightLimits, FlightSigns, Inputs, Interrogation, Key,
    Memory, Operation, Order, Place, Setup, Transponder,
};

const STANDBY: TransponderMode = TransponderMode::Standby;
const ON: TransponderMode = TransponderMode::On;
const ALTITUDE: TransponderMode = TransponderMode::Altitude;
const EVERY_MODE: [TransponderMode; 3] = [STANDBY, ON, ALTITUDE];
const EVERY_INTERROGATION: [Interrogation; 4] = [
    Interrogation::Code,
    Interrogation::Altitude,
    Interrogation::AllCall,
    Interrogation::Selective,
];
const DARK: Inputs = Inputs::only(false);
/// A step that a floating-point number holds exactly.
const STEP_S: f64 = 0.125;

fn code(number: u16) -> Code {
    Code::new(number).unwrap()
}

fn altitude(feet: f64) -> PressureAltitude {
    PressureAltitude::new(feet).unwrap()
}

fn position() -> PositionReport {
    PositionReport {
        latitude: Latitude::new(39.0).unwrap(),
        longitude: Longitude::new(-75.5).unwrap(),
        height: Height::new(5_730.0).ok(),
        ground_speed: GroundSpeed::new(110.0).ok(),
        track: Direction::new(270.0).ok(),
        kind: Some(PositionKind::Differential),
        accuracy: Accuracy::new(12.0).ok(),
        utc: Seconds::new(1.0e9).ok(),
    }
}

/// Everything there is, at 5,500 feet, with the gear's contact saying `gear`.
fn at(gear: Place) -> Inputs {
    Inputs {
        display: Some(ToTransponder {
            pressure_altitude: Some(altitude(5_500.0)),
        }),
        position: Some(position()),
        flight: FlightSigns {
            gear: Some(gear),
            ..FlightSigns::NONE
        },
        ..Inputs::only(true)
    }
}

fn unit_with(setup: Setup) -> Transponder {
    let id = FlightId::new("TEST12").unwrap();
    Transponder::new(setup, Memory::new(&setup, id))
}

/// A unit that was told everything once, in the air, in `mode`.
fn flying(mode: TransponderMode) -> Transponder {
    placed(mode, Place::Air)
}

fn placed(mode: TransponderMode, place: Place) -> Transponder {
    let mut unit = unit_with(Setup::default());
    assert_eq!(press(&mut unit, Key::Mode(mode)), Ok(()));
    unit.step(&at(place), STEP_S);
    unit
}

/// A unit in `mode` that has been switched off by its key.
fn switched_off(mode: TransponderMode) -> Transponder {
    let mut unit = flying(mode);
    assert_eq!(press(&mut unit, Key::Off), Ok(()));
    unit.step(&at(Place::Air), STEP_S);
    unit
}

fn press(unit: &mut Transponder, key: Key) -> Result<(), Refused> {
    unit.work(Order::Key(key))
}

fn ask(unit: &mut Transponder, request: TransponderRequest) -> Result<(), Refused> {
    unit.work(Order::Line(request))
}

fn dial(unit: &mut Transponder, digits: &[u8]) {
    for digit in digits {
        assert_eq!(press(unit, Key::Digit(*digit)), Ok(()), "{digit}");
    }
}

/// Has the same inputs in every step of `seconds`.
fn run(unit: &mut Transponder, inputs: &Inputs, seconds: f64) {
    let mut left = seconds;
    while left > 0.0 {
        unit.step(inputs, STEP_S);
        left -= STEP_S;
    }
}

fn state(unit: &Transponder) -> TransponderState {
    unit.state().unwrap()
}

fn mode(unit: &Transponder) -> TransponderMode {
    state(unit).mode
}

fn code_of(unit: &Transponder) -> Code {
    state(unit).code
}

fn answers(unit: &Transponder) -> [Option<Answer>; 4] {
    EVERY_INTERROGATION.map(|to| unit.answer(to))
}

/// Nothing goes out of it on the air or on a line, nothing comes in, and its screen is dark.
fn assert_dead(unit: &Transponder) {
    assert!(!unit.is_on());
    assert_eq!(answers(unit), [None; 4]);
    assert_eq!(unit.broadcast(), None);
    assert!(!unit.squitters());
    assert_eq!(unit.operation(), None);
    assert_eq!(unit.state(), None);
    assert_eq!(unit.data_link(), None);
    assert_eq!(unit.screen(), None);
}

/// Everything a crew can do, on the unit and at the display.
fn every_order() -> [Order; 18] {
    [
        Order::Key(Key::Off),
        Order::Key(Key::Mode(STANDBY)),
        Order::Key(Key::Mode(ON)),
        Order::Key(Key::Mode(ALTITUDE)),
        Order::Key(Key::Visual),
        Order::Key(Key::Ident),
        Order::Key(Key::Digit(0)),
        Order::Key(Key::Digit(8)),
        Order::Key(Key::Clear),
        Order::Key(Key::Cursor),
        Order::Key(Key::Function),
        Order::Key(Key::Enter),
        Order::Line(TransponderRequest::Code(code(0o4271))),
        Order::Line(TransponderRequest::VisualCode),
        Order::Line(TransponderRequest::Mode(ON)),
        Order::Line(TransponderRequest::Ident),
        Order::Line(TransponderRequest::FlightId(
            FlightId::new("OTHER1").unwrap(),
        )),
        Order::Line(TransponderRequest::Broadcast(false)),
    ]
}

// No row: a copy is the whole unit, so that a flight can be gone back to.
#[test]
fn a_copy_made_in_the_middle_goes_on_as_the_original_does() {
    let mut unit = flying(ALTITUDE);
    assert_eq!(press(&mut unit, Key::Ident), Ok(()));
    dial(&mut unit, &[4, 2]);
    assert_eq!(press(&mut unit, Key::Clear), Ok(()));
    let held = Inputs {
        clear_is_down: true,
        has_answered: true,
        ..at(Place::Ground)
    };
    run(&mut unit, &held, 0.5);

    // The whole unit after each step, and after each key.
    let go_on = |mut unit: Transponder| {
        let mut seen = Vec::new();
        let mut follow = |unit: &mut Transponder, inputs: &Inputs, steps: usize| {
            for _ in 0..steps {
                unit.step(inputs, STEP_S);
                seen.push(*unit);
            }
        };
        follow(&mut unit, &held, 3);
        follow(&mut unit, &at(Place::Air), 24);
        assert_eq!(press(&mut unit, Key::Visual), Ok(()));
        follow(&mut unit, &DARK, 1);
        follow(&mut unit, &at(Place::Air), 1);
        assert_eq!(press(&mut unit, Key::Mode(ON)), Ok(()));
        follow(&mut unit, &at(Place::Air), 8);
        seen
    };
    let copy = unit;
    assert_eq!(go_on(unit), go_on(copy));
}

// No row: a refusal is one, whatever was asked in whatever state.
#[test]
fn an_order_that_is_refused_changes_nothing() {
    let mut entering = flying(STANDBY);
    dial(&mut entering, &[4]);
    let mut dark = flying(ON);
    dark.step(&DARK, STEP_S);
    let mut refusals = 0;
    for unit in [
        flying(STANDBY),
        flying(ALTITUDE),
        entering,
        dark,
        switched_off(ON),
    ] {
        for order in every_order() {
            let mut after = unit;
            if after.work(order).is_err() {
                refusals += 1;
                assert_eq!(after, unit, "{order:?}");
            }
        }
    }
    // 6 in standby, 4 with altitude, 4 in an entry, 18 without supply, 15 when switched off.
    assert_eq!(refusals, 47);
}

// No row: a clock that stands still, runs back or breaks ends nothing.
#[test]
fn a_step_without_a_usable_time_lets_no_time_go_by() {
    let mut unit = flying(ALTITUDE);
    assert_eq!(press(&mut unit, Key::Ident), Ok(()));
    for dt_s in [0.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        unit.step(&at(Place::Air), dt_s);
        assert_eq!(state(&unit).ident_left.get(), 18.0, "{dt_s}");
    }
}
