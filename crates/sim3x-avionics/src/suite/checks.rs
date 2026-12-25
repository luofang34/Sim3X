//! The checklists the crew works through: those of the file on the memory card.

#[cfg(test)]
mod tests;

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::Suite;
use crate::checklists::{CardLists, CheckItem, ChecklistFault, Checklists, ListAt};
use crate::command::CheckCommand;
use crate::refusal::Refusal;

/// The checklists, which of them is turned to, and what is ticked.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Checks {
    file: Option<Box<CardLists>>,
    /// The list that is turned to.
    at: ListAt,
    /// The ticked items of each list of each group.
    ticked: Vec<Vec<Vec<bool>>>,
}

impl Checks {
    /// Whether there is a file on the card. The crew is offered no checklists without one.
    #[must_use]
    pub const fn has_file(&self) -> bool {
        self.file.is_some()
    }

    /// Whether the file on the card is known to be this one, or to be missing.
    #[must_use]
    pub fn knows(&self, file: Option<&CardLists>) -> bool {
        match (self.file.as_deref(), file) {
            (Some(known), Some(file)) => known.is_same(file),
            (known, file) => known.is_none() && file.is_none(),
        }
    }

    /// Why the file on the card is not used.
    #[must_use]
    pub fn fault(&self) -> Option<ChecklistFault> {
        self.file.as_ref()?.fault()
    }

    /// The checklists, if there is a file that can be used.
    #[must_use]
    pub fn lists(&self) -> Option<&Checklists> {
        let file = self.file.as_ref()?;
        file.fault().is_none().then(|| file.lists())
    }

    /// The list that is turned to.
    #[must_use]
    pub const fn at(&self) -> ListAt {
        self.at
    }

    /// Whether an item is ticked.
    #[must_use]
    pub fn is_ticked(&self, at: ListAt, item: usize) -> bool {
        let list = self
            .ticked
            .get(at.group)
            .and_then(|group| group.get(at.list));
        let tick = list.and_then(|list| list.get(item));
        tick.copied().unwrap_or(false)
    }

    fn ticks(&mut self, at: ListAt) -> Result<&mut Vec<bool>, Refusal> {
        let group = self.ticked.get_mut(at.group);
        let list = group.and_then(|group| group.get_mut(at.list));
        list.ok_or(Refusal::NoSuchItem)
    }

    fn turn(&mut self, at: ListAt) -> Result<(), Refusal> {
        self.ticks(at)?;
        self.at = at;
        Ok(())
    }

    fn tick(&mut self, at: ListAt, item: usize, done: bool) -> Result<(), Refusal> {
        let list = self.lists().and_then(|lists| lists.list(at));
        let line = list.and_then(|list| list.items.get(item));
        if !matches!(line, Some(CheckItem::Check { .. })) {
            return Err(Refusal::NoSuchItem);
        }
        let tick = self.ticks(at)?.get_mut(item);
        *tick.ok_or(Refusal::NoSuchItem)? = done;
        Ok(())
    }

    /// Takes the file on the card, or that there is none.
    fn take(&mut self, file: Option<Box<CardLists>>) {
        if self.knows(file.as_deref()) {
            return;
        }
        self.file = file;
        let lists = self.lists();
        let groups = lists.map_or(&[][..], |lists| &lists.groups);
        let ticked = groups.iter().map(|group| {
            let lists = group.lists.iter();
            lists.map(|list| vec![false; list.items.len()]).collect()
        });
        let ticked = ticked.collect();
        let first = lists.map(|lists| lists.first);
        self.at = first.unwrap_or_default();
        self.ticked = ticked;
    }
}

impl Suite {
    /// Puts a new card in, which has the checklists of the aircraft on it: for a host that has
    /// no folder to stand for one.
    pub fn insert_new_card(&mut self) {
        let file = CardLists::on_new_card(&self.aircraft.checklists);
        self.checks.take(file.map(Box::new));
    }

    pub(super) fn check(&mut self, check: CheckCommand) -> Result<(), Refusal> {
        match check {
            CheckCommand::Turn(at) => self.checks.turn(at)?,
            CheckCommand::Item(at, item, done) => self.checks.tick(at, item, done)?,
            CheckCommand::Clear(at) => self.checks.ticks(at)?.fill(false),
            CheckCommand::ClearAll => {
                let lists = self.checks.ticked.iter_mut().flatten();
                lists.for_each(|list| list.fill(false));
            }
            CheckCommand::Card(file) => self.checks.take(file),
        }
        Ok(())
    }
}
