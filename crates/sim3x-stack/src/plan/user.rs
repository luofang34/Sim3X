//! What the crew does at the navigator to its own waypoints. There is one store of them, that of
//! the suite, so a name means one place in every plan.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::{Ident, NavDb, NavPoint, PointKind, UserSymbol};
use sim3x_avionics::refusal::{PlanRefusal, Refusal};
use sim3x_avionics::suite::fms::{PlanCommand, UserCommand};
use sim3x_navigator::{PointName, UserPoint, UserRequest};

use crate::Stack;
use crate::stations::{cut, place_of};

impl Stack {
    /// Has `suite` do what the crew asks of its own waypoints, as the same at the display is done.
    pub(super) fn work_user(
        &mut self,
        request: UserRequest,
        suite: &mut Suite,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let stored = |name: PointName| {
            let mut points = suite.fms.user_points.iter();
            points.find(|point| cut(&point.ident) == name)
        };
        let name_of = |name| stored(name).map(|point| point.ident.to_string());
        let commands = match request {
            UserRequest::Create(point) => {
                // To store one takes the place of another with that name.
                if stored(point.name).is_some() {
                    return Err(PlanRefusal::WaypointExists.into());
                }
                Vec::from([UserCommand::Store(Box::new(made(&point, None, db)?))])
            }
            UserRequest::Change(name, point) => {
                let before = stored(name).ok_or(Refusal::NoSuchWaypoint)?;
                let after = made(&point, Some(before), db)?;
                let command = UserCommand::Change(before.ident.to_string(), Box::new(after));
                Vec::from([command])
            }
            UserRequest::Delete(name) => {
                let name = name_of(name).ok_or(Refusal::NoSuchWaypoint)?;
                Vec::from([UserCommand::Delete(name)])
            }
            UserRequest::DeleteAll => {
                let names = suite.fms.user_points.iter();
                let names: Vec<String> = names.map(|point| point.ident.to_string()).collect();
                names.into_iter().map(UserCommand::Delete).collect()
            }
        };
        for command in commands {
            suite.command_with(Command::Plan(PlanCommand::User(command)), db, self)?;
        }
        Ok(())
    }
}

/// The `point` of the crew as the store has it, instead of the one that it was `before`.
fn made(point: &UserPoint, before: Option<&NavPoint>, db: &dyn NavDb) -> Result<NavPoint, Refusal> {
    let at = place_of(&point.place, db).ok_or(Refusal::NoSuchWaypoint)?;
    let ident = Ident::new(point.name.as_str()).map_err(|_| Refusal::ValueOutOfRange)?;
    let before = before.cloned();
    let known = before.unwrap_or_else(|| NavPoint::new(ident, PointKind::User, at));
    let name = point.comment.map_or_else(
        || known.name,
        |c| sim3x_avionics::navdata::place_name(c.as_str()),
    );
    Ok(NavPoint {
        ident,
        name,
        at,
        elevation_ft: point.elevation_ft.or_else(|| db.terrain_ft(at)),
        // The display has more symbols, which stay.
        symbol: match (point.is_airport, known.is_airport()) {
            (true, false) => UserSymbol::Airport,
            (false, true) => UserSymbol::Waypoint,
            _ => known.symbol,
        },
        ..known
    })
}
