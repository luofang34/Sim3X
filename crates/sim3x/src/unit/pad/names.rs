//! What the keypads are called, and the units of what is typed.

use sim3x_avionics::Suite;

use super::super::act::{Entry, NumberFor, PointFor, TextFor};

/// What the window of `entry` is called.
pub(super) fn title(entry: &Entry) -> &'static str {
    match entry {
        Entry::Heading => "Selected Heading",
        Entry::Altitude => "Selected Altitude",
        Entry::Baro => "Baro Setting",
        Entry::Course => "Selected Course",
        Entry::Obs(_) => "OBS Course",
        Entry::Minimums => "Minimums",
        Entry::Code => "Transponder",
        Entry::Frequency(_) | Entry::OwnFrequency(..) => "Frequency",
        Entry::Point(PointFor::Procedures(_)) => "Airport Identifier",
        Entry::Point(_) => "Waypoint Identifier",
        Entry::Place(_) => "Location",
        Entry::UserAltitude(_) => "Waypoint Altitude",
        Entry::Text(text) => match text {
            TextFor::FlightId => "Flight ID",
            TextFor::FrequencyName(_) => "Name",
            TextFor::PlanName => "Flight Plan Name",
            TextFor::UserName(_) => "Waypoint Name",
            TextFor::TrackName(_) => "Track Name",
            TextFor::SearchName(_) => "Search Name",
            TextFor::SearchCity(_) => "Search City",
            TextFor::Airway(_) => "Airway",
            TextFor::DisplayName => "Display Name",
        },
        Entry::Number(number) => match number {
            NumberFor::FuelRemaining => "Fuel Remaining",
            NumberFor::FuelUsed => "Fuel Used",
            NumberFor::ActualFuel => "Actual Fuel Used",
            NumberFor::Station(_) => "Weight",
            NumberFor::LoadedFuel => "Fuel",
            NumberFor::ProximityRadius(_) => "Radius",
            NumberFor::TrackEvery | NumberFor::VectorLength => "Distance",
            NumberFor::LimitAt(_) | NumberFor::VnavAltitude => "Altitude",
            NumberFor::VnavRate => "Descent Rate",
            NumberFor::VnavBefore => "Distance",
            NumberFor::ArrivalAlarm
            | NumberFor::WaypointDistance
            | NumberFor::TransitionDistance => "Distance",
            NumberFor::TankInterval => "Interval",
            NumberFor::TankFuel => "Fuel Used Interval",
            NumberFor::FlowAdjustment => "Fuel Flow Adjustment",
            NumberFor::DirectCourse => "Course",
            NumberFor::PlanFuel => "Plan Fuel",
            NumberFor::PlanSpeed => "Plan Speed",
            NumberFor::RunwayLength => "Min Runway Length",
            NumberFor::EmptyWeight => "Empty Weight",
            NumberFor::EmptyArm => "Empty CG Arm",
            NumberFor::HoldCourse => "Hold Course",
            NumberFor::HoldTime => "Hold Leg Time",
            NumberFor::HoldDistance => "Hold Leg Distance",
            NumberFor::HoldEfc => "EFC Time (UTC)",
        },
    }
}

/// The unit of what is typed.
pub(super) fn unit(entry: &Entry, suite: &Suite) -> &'static str {
    let units = &suite.settings.units;
    match entry {
        Entry::Heading
        | Entry::Course
        | Entry::Obs(_)
        | Entry::Number(NumberFor::DirectCourse | NumberFor::HoldCourse) => "°",
        Entry::Altitude | Entry::Minimums | Entry::UserAltitude(_) => "FT",
        Entry::Baro => units.pressure.letters(),
        Entry::Number(number) => match number {
            NumberFor::Station(_) | NumberFor::EmptyWeight if units.kilograms => "KG",
            NumberFor::Station(_) | NumberFor::EmptyWeight => "LB",
            NumberFor::EmptyArm => "IN",
            NumberFor::LimitAt(_) | NumberFor::VnavAltitude | NumberFor::RunwayLength => "FT",
            NumberFor::VnavRate => "FPM",
            NumberFor::VnavBefore
            | NumberFor::ArrivalAlarm
            | NumberFor::WaypointDistance
            | NumberFor::TransitionDistance
            | NumberFor::ProximityRadius(_)
            | NumberFor::TrackEvery
            | NumberFor::VectorLength
            | NumberFor::HoldDistance => "NM",
            NumberFor::HoldTime => "MMSS",
            NumberFor::HoldEfc => "HHMM",
            NumberFor::LoadedFuel => "GAL",
            NumberFor::TankInterval => "MIN",
            NumberFor::FlowAdjustment => "%",
            NumberFor::PlanFuel => "GPH",
            NumberFor::PlanSpeed => "KT",
            _ => "GAL",
        },
        _ => "",
    }
}
