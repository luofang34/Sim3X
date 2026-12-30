//! The load as the power comes back.

use crate::suite::Suite;
use crate::suite::load::Load;

impl Suite {
    pub(in crate::suite) fn recall_load(&mut self, kept: Option<Load>) {
        let Some(mut load) = kept else { return };
        let empty = load.empty.take();
        if load.stations_lb.len() == self.load.stations_lb.len() {
            self.load = load;
        }
        let mass = &self.aircraft.mass;
        self.load.empty = empty.filter(|empty| mass.can_be_empty(*empty));
    }
}
