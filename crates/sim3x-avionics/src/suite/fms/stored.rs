//! The plans in memory.

use alloc::vec::Vec;

use crate::navdata::{NavDb, ProcedureKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::beside::Beside;

use super::command::{Here, PlanEdit, StoredCommand};
use super::plan::Loading;
use super::{FlightPlan, Fms, PlanSource};

/// Plans the memory holds.
pub const MAX_STORED: usize = 50;

impl Fms {
    pub(super) fn stored_command(
        &mut self,
        unit: PlanSource,
        command: StoredCommand,
        here: Here,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        match command {
            StoredCommand::New => self.keep(FlightPlan::default())?,
            StoredCommand::Save(name) => {
                self.free_for(name.as_deref(), None)?;
                let mut copy = self.unit(unit).plan.clone();
                copy.name = name.or(copy.name);
                self.keep(copy)?;
            }
            StoredCommand::Activate(index) => {
                let plan = self.stored.get(index).ok_or(Refusal::NoSuchPlan)?;
                self.activate(unit, plan.clone(), here, db, beside)?;
            }
            StoredCommand::Edit(index, edit) => {
                if let PlanEdit::Name(name) = &edit {
                    self.free_for(name.as_deref(), Some(index))?;
                }
                if matches!(edit, PlanEdit::Hold(..) | PlanEdit::AlongTrack(..)) {
                    return Err(PlanRefusal::NavigatorOnly.into());
                }
                self.remember_entered(&edit);
                let plan = self.stored.get_mut(index).ok_or(Refusal::NoSuchPlan)?;
                plan.edit(edit, db)?;
            }
            StoredCommand::Load {
                index,
                airport,
                key,
                transition,
            } => {
                let how = self.own.loading();
                let plan = self.stored.get_mut(index).ok_or(Refusal::NoSuchPlan)?;
                plan.load_chosen((airport, key, transition), how, db)?;
            }
            StoredCommand::Copy(index) => {
                let copy = self.stored.get(index).cloned();
                self.keep(copy.ok_or(Refusal::NoSuchPlan)?)?;
            }
            StoredCommand::Delete(index) => {
                self.stored.get(index).ok_or(Refusal::NoSuchPlan)?;
                self.stored.remove(index);
            }
            StoredCommand::DeleteAll => self.stored.clear(),
        }
        Ok(())
    }

    /// No stored plan but that at `index` has the name the pilot entered.
    fn free_for(&self, name: Option<&str>, index: Option<usize>) -> Result<(), Refusal> {
        let mut others = self.stored.iter().enumerate();
        let taken =
            |(at, plan): (usize, &FlightPlan)| Some(at) != index && plan.name.as_deref() == name;
        if name.is_some() && others.any(taken) {
            return Err(PlanRefusal::PlanExists.into());
        }
        Ok(())
    }

    pub(super) fn keep(&mut self, plan: FlightPlan) -> Result<(), Refusal> {
        if self.stored.len() >= MAX_STORED {
            return Err(Refusal::MemoryFull);
        }
        self.stored.push(plan);
        Ok(())
    }
}

impl FlightPlan {
    /// Takes its procedures out of the present database again, `how` a unit loads them, and
    /// leaves out those it no longer has. A missed approach before its approach stays. Returns
    /// whether any was left out.
    pub(super) fn look_up_again(&mut self, how: Loading, db: &dyn NavDb) -> bool {
        let how = Loading {
            keeps_missed: true,
            ..how
        };
        let loaded: Vec<_> = self
            .procedures
            .iter()
            .map(|p| {
                (
                    p.kind,
                    (p.airport.clone(), p.key.clone(), p.transition.clone()),
                )
            })
            .collect();
        let mut lost = false;
        for (kind, chosen) in loaded {
            if self.load_chosen(chosen, how, db).is_err() {
                self.remove_procedure(kind);
                lost = true;
            }
        }
        lost
    }

    /// [The same](Self::look_up_again) for one that nobody flies, with its approach where it was
    /// when it was stored, whichever navigator that was for.
    pub(super) fn look_up_stored(&mut self, how: Loading, db: &dyn NavDb) -> bool {
        let how = Loading {
            over_destination: self.is_over_destination(),
            ..how
        };
        self.look_up_again(how, db)
    }

    /// The approach in it.
    #[must_use]
    pub fn approach(&self) -> Option<&super::LoadedProcedure> {
        self.procedure(ProcedureKind::Approach)
    }
}
