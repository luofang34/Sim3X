mod fuel;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;

use super::*;
use crate::aircraft::{Aircraft, c172s};
use crate::command::{Command, Setting};
use crate::demo::{Flier, World, point};
use crate::earth::LatLon;
use crate::navdata::{EmptyNavDb, NavDb, NavPoint, PointKind};
use crate::suite::fms::{PlanCommand, PlanLeg, StoredCommand, UserCommand};
use crate::suite::logs::flights::Flight;
use crate::suite::proximity::ProximityPoint;
use crate::suite::settings::{BacklightControl, GMeterView, PressureUnit, Sensitivity};

/// The power goes and comes back: the memory is a file in between.
fn power_cycle(flier: &Flier, db: &dyn NavDb) -> Suite {
    let mut suite = powered_on(flier);
    suite.look_up_plans(db);
    suite
}

/// The same, before it is known which database is in force.
fn powered_on(flier: &Flier) -> Suite {
    let kept = postcard::to_stdvec(&flier.suite.memory()).unwrap();
    Suite::remembering(c172s("N12345"), postcard::from_bytes(&kept).unwrap())
}

/// On the way to the field for the approach from the west, with a plan and a waypoint in
/// memory.
fn under_way() -> Flier {
    let mut flier = Flier::touring();
    let user = point("DOCK", PointKind::User, 10.0, 9.0);
    let load = PlanCommand::Load {
        airport: String::from("KTST"),
        key: String::from("R09"),
        transition: Some(String::from("ALPHA")),
        activate: false,
    };
    for command in [
        PlanCommand::User(UserCommand::Store(Box::new(user))),
        load,
        PlanCommand::Stored(StoredCommand::Save(Some(String::from("HOME")))),
        PlanCommand::ActivateLeg(1),
    ] {
        flier.send(Command::Plan(command));
    }
    flier.fly(2.0);
    flier
}

#[test]
fn plans_waypoints_and_settings_are_there_when_the_power_comes_back() {
    let mut flier = under_way();
    flier.suite.settings.units.pressure = PressureUnit::Hectopascals;
    flier.suite.radios.com[0].standby_khz = 125_350;
    flier.suite.engine.fuel_remaining_gal = 21.5;
    flier.suite.engine.fuel_set = true;
    let before = flier.suite.clone();
    flier.suite = power_cycle(&flier, &flier.world);
    let after = &flier.suite;
    assert_eq!(after.fms.plan, before.fms.plan);
    assert_eq!(after.fms.stored, before.fms.stored);
    assert_eq!(after.fms.user_points, before.fms.user_points);
    assert_eq!(after.fms.active_index(), before.fms.active_index());
    assert_eq!(after.fms.final_path, before.fms.final_path);
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.radios.com, before.radios.com);
    assert!((after.engine.fuel_remaining_gal - 21.5).abs() < 1e-9);
    // The flight goes on along the same leg.
    let was = before.fms.guidance.unwrap();
    flier.fly(1.0);
    let now = flier.suite.fms.guidance.unwrap();
    assert!((now.shown_deg - was.shown_deg).abs() < 1.0);
    assert!((now.distance_nm.unwrap() - was.distance_nm.unwrap()).abs() < 0.3);
}

#[test]
fn whatever_leg_was_being_flown_is_flown_on() {
    let ident = |flier: &Flier, ident| flier.world.named(ident, flier.at).remove(0);
    let planned = Flier::touring();
    let mut elsewhere = Flier::touring();
    let far = Box::new(ident(&elsewhere, "KFAR"));
    elsewhere.send(Command::Plan(PlanCommand::DirectTo(far, None)));
    let mut in_the_plan = Flier::touring();
    let field = Box::new(ident(&in_the_plan, "KTST"));
    in_the_plan.send(Command::Plan(PlanCommand::DirectTo(field, Some(80.0))));
    let mut on_vectors = under_way();
    on_vectors.send(Command::Plan(PlanCommand::VectorsToFinal));
    for (name, flier) in [
        ("the first leg", planned),
        ("direct to a point that is not in the plan", elsewhere),
        ("direct to a point of the plan", in_the_plan),
        ("vectors", on_vectors),
    ] {
        let before = &flier.suite.fms;
        assert!(before.leg.is_some(), "{name}");
        let after = power_cycle(&flier, &flier.world).fms;
        assert_eq!(after.leg, before.leg, "{name}");
        assert_eq!(after.plan, before.plan, "{name}");
        assert_eq!(after.final_path, before.final_path, "{name}");
    }
}

/// What the crew chose for the flight before is gone with it, however often.
#[test]
fn the_light_goes_by_what_the_installer_chose_each_time_power_comes() {
    use BacklightControl::{LightBus, Manual, PhotoCell};
    for installed in [Manual, LightBus, PhotoCell] {
        let aircraft = || Aircraft {
            backlight_control: installed,
            ..c172s("N12345")
        };
        let mut suite = Suite::new(aircraft());
        for chosen in [PhotoCell, LightBus, Manual] {
            let display = &mut suite.settings.display;
            assert_eq!(display.backlight_control, installed);
            assert!((display.backlight - 1.0).abs() < 1e-6);
            display.backlight_control = chosen;
            display.backlight = 0.2;
            let kept = postcard::to_stdvec(&suite.memory()).unwrap();
            suite = Suite::remembering(aircraft(), postcard::from_bytes(&kept).unwrap());
        }
        assert_eq!(suite.settings.display.backlight_control, installed);
    }
}

#[test]
fn what_is_only_for_one_flight_is_as_new() {
    let mut flier = under_way();
    flier.suite.settings.hazards.traffic.alerts = false;
    flier.suite.settings.hazards.terrain.obstacles = Sensitivity::Low;
    flier.suite.settings.display.backlight = 0.2;
    flier.suite.selections.minimums_ft = Some(900.0);
    flier.suite.settings.pfd.g_meter = GMeterView::On;
    flier.suite.settings.pfd.baro_sync = false;
    let after = power_cycle(&flier, &flier.world);
    assert!(after.settings.hazards.traffic.alerts);
    let obstacles = after.settings.hazards.terrain.obstacles;
    assert_eq!(obstacles, Sensitivity::Low);
    assert!((after.settings.display.backlight - 1.0).abs() < 1e-6);
    assert_eq!(after.selections.minimums_ft, None);
    assert_eq!(after.selections.altitude_ft, None);
    assert_eq!(after.settings.pfd.g_meter, GMeterView::Auto);
    assert!(after.settings.pfd.baro_sync);
    // Switched off it stays off.
    flier.suite.settings.pfd.g_meter = GMeterView::Off;
    let after = power_cycle(&flier, &flier.world);
    assert_eq!(after.settings.pfd.g_meter, GMeterView::Off);
}

#[test]
fn the_fuel_for_the_tank_reminder_is_counted_on_as_the_fuel_used_is() {
    let mut flier = Flier::at(270.0, 20.0, 270.0);
    flier.fault = |sensed| {
        sensed.engine.rpm = Some(2_400.0);
        sensed.engine.fuel_flow_gph = Some(12.0);
    };
    let mut alarms = flier.suite.settings.alarms;
    alarms.fuel_tank_gal = Some(2.0);
    flier.send(Command::Set(Setting::Alarms(alarms)));
    let reminded = |suite: &Suite| {
        let messages = suite.alerts.messages.iter();
        messages.filter(|m| m.text == "Switch Fuel Tanks").count()
    };
    // A gallon and a half in the air, then the power goes.
    flier.fly(460.0);
    let used = flier.suite.engine.fuel_used_gal;
    let counted = flier.suite.tanks.used_gal;
    assert!((1.4..1.6).contains(&counted), "{counted}");
    assert_eq!(reminded(&flier.suite), 0);
    flier.suite = power_cycle(&flier, &flier.world);
    assert!((flier.suite.engine.fuel_used_gal - used).abs() < 1e-9);
    assert!((flier.suite.tanks.used_gal - counted).abs() < 1e-9);
    // The half gallon that was left is what it takes, not two.
    flier.fly(200.0);
    assert_eq!(reminded(&flier.suite), 1);
}

#[test]
fn a_damaged_count_for_the_tanks_begins_anew() {
    let mut flier = Flier::touring();
    flier.suite.tanks.used_gal = f64::NAN;
    let after = power_cycle(&flier, &flier.world);
    assert!(after.tanks.used_gal.abs() < 1e-9);
}

#[test]
fn a_plan_flown_to_its_end_is_gone_and_the_stored_ones_are_not() {
    let mut flier = Flier::touring();
    let save = PlanCommand::Stored(StoredCommand::Save(None));
    flier.send(Command::Plan(save));
    let last = flier.suite.fms.plan.legs.len() - 1;
    flier.send(Command::Plan(PlanCommand::ActivateLeg(last)));
    flier.fly(1.0);
    // Still on the way there.
    assert_eq!(
        power_cycle(&flier, &flier.world).fms.plan,
        flier.suite.fms.plan
    );
    let field = flier.suite.fms.plan.legs[last].place().unwrap();
    flier.at = LatLon::new(field.lat_deg + 0.005, field.lon_deg);
    flier.fly(1.0);
    // The power may fail on the final approach, too: the flight is not over.
    assert_eq!(
        power_cycle(&flier, &flier.world).fms.plan,
        flier.suite.fms.plan
    );
    flier.fault = |sensed| {
        sensed.on_ground = true;
        if let Some(fix) = &mut sensed.gps {
            fix.ground_speed_kt = 0.0;
        }
    };
    flier.fly(25.0);
    let after = power_cycle(&flier, &flier.world);
    assert!(after.fms.plan.legs.is_empty());
    assert_eq!(after.fms.leg, None);
    assert_eq!(after.fms.stored.len(), 1);
}

#[test]
fn a_procedure_the_database_has_no_longer_is_taken_out_and_told() {
    let flier = under_way();
    let after = power_cycle(&flier, &EmptyNavDb);
    for plan in [&after.fms.plan, &after.fms.stored[0]] {
        assert_eq!(plan.approach(), None);
        // The field the approach stood in the place of is the destination again.
        assert_eq!(plan.legs.last().unwrap().ident(), "KTST");
    }
    let told = &after.alerts.messages[0].text;
    assert!(told.contains("not in the database"), "{told}");
    // Nothing is told when nothing is missing.
    let after = power_cycle(&flier, &flier.world);
    assert!(after.alerts.messages.is_empty());
}

/// The database a unit has at first may be of another cycle than the flight.
#[test]
fn until_the_plans_are_looked_up_they_are_kept_as_they_were() {
    let flier = under_way();
    let mut suite = powered_on(&flier);
    assert_eq!(suite.fms.plan, flier.suite.fms.plan);
    for _ in 0..50 {
        suite.step(flier.suite.sensed.clone(), 0.1, &EmptyNavDb);
    }
    let [kept, was] = [&suite, &flier.suite].map(|suite| suite.memory().plans.unwrap());
    let plan = |kept: PlanMemory| kept.navigator.unwrap().plan;
    assert_eq!((&kept.own, &kept.stored), (&was.own, &was.stored));
    assert_eq!(plan(kept), plan(was));
    let mut told = suite.alerts.messages.iter();
    assert!(!told.any(|message| message.text.contains("Procedures")));
    suite.look_up_plans(&flier.world);
    assert_eq!(suite.fms.final_path, flier.suite.fms.final_path);
}

/// What the crew is told of its memory as the power comes on with `memory`.
fn told_of(memory: Memory) -> Vec<String> {
    let suite = Suite::remembering(c172s("N12345"), memory);
    let messages = suite.alerts.messages.into_iter();
    messages.map(|message| message.text).collect()
}

#[test]
fn a_part_that_cannot_be_read_starts_as_new_and_the_crew_is_told() {
    let mut flier = under_way();
    flier.suite.settings.units.pressure = PressureUnit::Hectopascals;
    let whole = flier.suite.memory();
    assert_eq!(told_of(whole.clone()), [""; 0]);

    let mut memory = whole.clone();
    memory.plans.as_mut().unwrap().navigator = None;
    let suite = Suite::remembering(c172s("N12345"), memory.clone());
    assert!(suite.fms.plan.legs.is_empty() && suite.fms.leg.is_none());
    assert_eq!(suite.fms.stored, flier.suite.fms.stored);
    assert_eq!(suite.fms.user_points, flier.suite.fms.user_points);
    assert_eq!(suite.settings, flier.suite.settings);
    let told = "Data Lost - Pilot stored data was lost: flight plans. Recheck settings.";
    assert_eq!(told_of(memory.clone()), [told]);

    // Whatever else is gone, it is told once, and each thing by one name.
    memory.plans.as_mut().unwrap().own = None;
    memory.plans.as_mut().unwrap().scale = None;
    memory.vertical_messages = None;
    memory.tanks = None;
    let told = "Data Lost - Pilot stored data was lost: \
        flight plans, settings, fuel and hours. Recheck settings.";
    assert_eq!(told_of(memory), [told]);

    // A unit that starts again at once tells it again, until it has been read.
    let mut suite = Suite::remembering(c172s("N12345"), Memory::default()).restarted();
    assert_eq!(suite.alerts.messages.len(), 1);
    suite.alerts.see_messages();
    assert!(suite.restarted().alerts.messages.is_empty());

    let mut nothing = Suite::remembering(c172s("N12345"), Memory::default());
    assert_eq!(nothing.alerts.messages.len(), 1);
    nothing.alerts = Suite::new(c172s("N12345")).alerts;
    assert_eq!(nothing, Suite::new(c172s("N12345")));
}

#[test]
fn a_memory_that_was_damaged_harms_nothing() {
    let flier = under_way();
    let mut memory = flier.suite.memory();
    let plans = memory.plans.as_mut().unwrap();
    plans.user_points.as_mut().unwrap()[0].at.lat_deg = f64::NAN;
    let place = |lat_deg, lon_deg| {
        let at = LatLon { lat_deg, lon_deg };
        PlanLeg::to(NavPoint::new(
            crate::demo::called("LOST"),
            PointKind::Fix,
            at,
        ))
    };
    plans.stored.as_mut().unwrap()[0].legs[0] = place(39.0, 1e300);
    let flown = &mut plans.navigator.as_mut().unwrap().plan;
    flown.legs[0] = place(f64::INFINITY, -75.0);
    memory.engine.as_mut().unwrap().flow_factor = f64::NAN;
    let around = ProximityPoint {
        point: point("ROUND", PointKind::User, 10.0, 9.0),
        radius_nm: 1e9,
    };
    memory.proximity.as_mut().unwrap().points = vec![around];
    let mut endless = Flight::default();
    endless.lasted_s = f64::INFINITY;
    memory.logs.as_mut().unwrap().flights.flights = vec![endless];
    memory.load.as_mut().unwrap().stations_lb.clear();
    let mut suite = Suite::remembering(c172s("N12345"), memory);
    suite.look_up_plans(&World::default());
    assert!(suite.fms.user_points.iter().all(|p| p.ident != "DOCK"));
    assert!(suite.fms.stored.is_empty());
    assert_eq!((suite.fms.plan.legs.len(), &suite.fms.leg), (0, &None));
    let new = Suite::new(c172s("N12345"));
    assert_eq!(suite.engine, new.engine);
    assert_eq!(suite.load, new.load);
    assert!(suite.proximity.points.is_empty());
    assert!(suite.logs.flights.flights.is_empty());
    suite.step(flier.suite.sensed.clone(), 0.1, &flier.world);
}

/// Page 285: the protection of the envelope is on as the avionics start, whatever it was.
#[test]
fn protection_that_was_turned_off_is_on_when_the_power_comes_back() {
    use crate::suite::afcs::AfcsKey;
    let mut flier = under_way();
    flier.send(Command::Afcs(AfcsKey::Protection(false)));
    assert!(!flier.suite.afcs.shown().protection.is_on);
    flier.suite = powered_on(&flier);
    flier.fly(1.0);
    assert!(flier.suite.afcs.shown().protection.is_on);
}
