//! What a navigator would fly once its crew has done with the changes that it makes to the plan on a
//! map (190-01004-03 Rev. P, "Graphically Edit Flight Plan Mode").

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::navdata::{AirwayLeg, NavDb, NavPoint};
use crate::refusal::Refusal;
use crate::suite::fms::{FlightPlan, Here, Navigation, PlanChange, PlanCommand, PlanEdit};

/// What a navigator flies, with the steps by which its crew has changed the plan so far. None of
/// them is done to the navigator itself.
#[derive(Debug, Clone, PartialEq)]
pub struct NavigationDraft {
    /// The navigator as it is.
    flown: Navigation,
    /// As it would be.
    tried: Navigation,
    steps: Vec<Vec<PlanEdit>>,
    /// What has to be asked of the navigator for that.
    commands: Vec<PlanCommand>,
    /// The first step that can be taken back.
    first: usize,
}

/// All of them, done one after another to a copy of the navigator.
type Tried = Result<(Navigation, Vec<PlanCommand>), Refusal>;

impl NavigationDraft {
    /// So many steps can be taken back.
    pub const BACK: usize = 9;

    /// `flown` before the first step.
    #[must_use]
    pub fn of(flown: &Navigation) -> Self {
        Self {
            flown: flown.clone(),
            tried: flown.clone(),
            steps: Vec::new(),
            commands: Vec::new(),
            first: 0,
        }
    }

    /// What the navigator would fly.
    #[must_use]
    pub const fn tried(&self) -> &Navigation {
        &self.tried
    }

    /// The same, for whoever works out its lines.
    pub const fn tried_mut(&mut self) -> &mut Navigation {
        &mut self.tried
    }

    /// Something is changed.
    #[must_use]
    pub const fn is_changed(&self) -> bool {
        !self.steps.is_empty()
    }

    /// The last step can be taken back.
    #[must_use]
    pub const fn has_way_back(&self) -> bool {
        self.steps.len() > self.first
    }

    /// What the navigator has to be asked in this order, so that it flies that.
    #[must_use]
    pub fn commands(&self) -> &[PlanCommand] {
        &self.commands
    }

    /// Goes on with what is `flown` now: the aircraft can have come to the next leg meanwhile. If
    /// its plan is another one, the steps are gone. Whether they could stay.
    pub fn follow(&mut self, flown: &Navigation, here: Here, db: &dyn NavDb) -> bool {
        let is_same_plan = self.flown.plan == flown.plan;
        if is_same_plan && self.flown.leg == flown.leg {
            return true;
        }
        let steps = core::mem::take(&mut self.steps);
        let first = self.first;
        *self = Self::of(flown);
        if !is_same_plan {
            return steps.is_empty();
        }
        let done = self.try_all(steps, here, db);
        self.first = first.min(self.steps.len());
        done.is_ok()
    }

    /// Makes one step of these `edits`.
    ///
    /// # Errors
    ///
    /// Returns why that cannot be; then nothing has changed.
    pub fn step(
        &mut self,
        edits: Vec<PlanEdit>,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let mut steps = self.steps.clone();
        steps.push(edits);
        self.try_all(steps, here, db)?;
        self.first = self.first.max(self.steps.len().saturating_sub(Self::BACK));
        Ok(())
    }

    /// Takes the last step back.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::ValueOutOfRange`] where none can be taken back.
    pub fn undo(&mut self, here: Here, db: &dyn NavDb) -> Result<(), Refusal> {
        if !self.has_way_back() {
            return Err(Refusal::ValueOutOfRange);
        }
        let mut steps = self.steps.clone();
        steps.pop();
        self.try_all(steps, here, db)
    }

    fn try_all(
        &mut self,
        steps: Vec<Vec<PlanEdit>>,
        here: Here,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let (tried, commands) = done(self.flown.clone(), &steps, here, db)?;
        self.tried = tried;
        self.commands = commands;
        self.steps = steps;
        Ok(())
    }
}

/// `navigation` after these `steps`, and what they are for the navigator. A waypoint that comes into
/// the leg that is flown is flown to next, and direct (sec. 8.3.3).
fn done(mut navigation: Navigation, steps: &[Vec<PlanEdit>], here: Here, db: &dyn NavDb) -> Tried {
    let mut commands = Vec::new();
    for step in steps {
        let mut next = None;
        for edit in step {
            let is_goal = |place: &usize| navigation.active_index() == Some(*place);
            let place = put_at(edit).map(|place| navigation.plan.behind_hold(place));
            next = next.or(place.filter(is_goal));
            navigation.work(PlanChange::Edit(edit.clone()), here, db)?;
            commands.push(PlanCommand::Edit(edit.clone()));
        }
        let Some((next, goal)) = next.and_then(|next| {
            let goal = navigation.plan.legs.get(next)?.ends_at()?.clone();
            Some((next, Box::new(goal)))
        }) else {
            continue;
        };
        // The plan can come to that waypoint more than once. This says which one it is.
        navigation.work(PlanChange::ActivateLeg(next), here, db)?;
        commands.push(PlanCommand::ActivateLeg(next));
        if here.at.is_some() {
            navigation.work(PlanChange::DirectTo(goal.clone(), None), here, db)?;
            commands.push(PlanCommand::DirectTo(goal, None));
        }
    }
    Ok((navigation, commands))
}

/// Where the first waypoint stands that `edit` puts into a plan.
const fn put_at(edit: &PlanEdit) -> Option<usize> {
    match edit {
        PlanEdit::Insert(place, _) => Some(*place),
        PlanEdit::InsertAirway { index, .. } => Some(index.saturating_add(1)),
        _ => None,
    }
}

impl FlightPlan {
    /// The changes by which the plan leads along that `leg` of an airway from the place `index` on.
    /// It is left at the end that lies farther from the waypoint before. If that is on the airway,
    /// it is joined there, and otherwise at the nearer end of the leg. Basis: assumed; the guide only
    /// says that an airway can be chosen like a waypoint.
    #[must_use]
    pub fn along_airway(&self, index: usize, leg: &AirwayLeg, db: &dyn NavDb) -> Vec<PlanEdit> {
        let before = index.checked_sub(1);
        let before = before.and_then(|place| Some((place, self.legs.get(place)?)));
        let [mut entry, mut exit] = leg.ends.each_ref();
        let from = before.and_then(|(_, leg)| leg.ends_at());
        if let Some(from) = from
            && from.at.distance_nm(entry.at) > from.at.distance_nm(exit.at)
        {
            [entry, exit] = [exit, entry];
        }
        let along = |index: usize| PlanEdit::InsertAirway {
            index,
            route: leg.route.clone(),
            exit: String::from(exit.ident.as_str()),
        };
        let is_on_it =
            |from: &NavPoint| !db.airway(&leg.route, &from.ident, &exit.ident).is_empty();
        match before {
            Some((place, _)) if from.is_some_and(is_on_it) => vec![along(place)],
            _ => vec![
                PlanEdit::Insert(index, Box::new(entry.clone())),
                along(index),
            ],
        }
    }
}
