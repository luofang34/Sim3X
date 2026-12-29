//! What the flight deck shares with whoever holds it, and what outlives its power.

use std::cell::{Cell, RefCell};
#[cfg(not(target_arch = "wasm32"))]
use std::error::Error;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use avionics_memory::{MemoryError, MemoryFile, Remembered};
use sim_avionics_bay::Ground;
use sim_geo::Geodetic;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::Aircraft;
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::fms::Catalog;
use sim3x_avionics::suite::memory::Memory;
use sim3x_navdata::{Parts, Sim3xNavDb};
#[cfg(not(target_arch = "wasm32"))]
use sim3x_panel::Storage;
use sim3x_stack::{Kept, Stack};
#[cfg(not(target_arch = "wasm32"))]
use tracing::{info, warn};

use crate::{Keeps, Options};

/// Everything around one flight deck that a rewind leaves alone.
#[derive(Debug, Default)]
pub(crate) struct Aboard {
    pub(crate) options: Options,
    /// The buttons the crew holds on the yoke, whichever panel shows them.
    yoke: Cell<Yoke>,
    /// Those pressed since the last step, though they may have been let go again.
    pressed: Cell<Yoke>,
    /// The pilot holds the push-to-talk key.
    talks: Cell<bool>,
    database: RefCell<Option<Arc<Sim3xNavDb>>>,
    /// The time at which a unit last came on, in seconds from 1970.
    #[cfg(not(target_arch = "wasm32"))]
    known_utc_s: Cell<Option<i64>>,
    /// Where the navigation data and the charts are, those installed from the card first.
    #[cfg(not(target_arch = "wasm32"))]
    directories: RefCell<Vec<PathBuf>>,
    /// What the last unit knew when its power went.
    memory: RefCell<Option<Box<Memory>>>,
    /// What the units beside it knew then.
    kept: Cell<Kept>,
    /// The plans that the navigator among them had then.
    plans: RefCell<Catalog>,
    /// The disk has been looked at for a memory and a card.
    #[cfg(not(target_arch = "wasm32"))]
    opened: Cell<bool>,
    #[cfg(not(target_arch = "wasm32"))]
    storage: RefCell<Option<Storage>>,
    /// The memory of the units beside the display, on the same disk.
    #[cfg(not(target_arch = "wasm32"))]
    units: RefCell<Option<MemoryFile<Kept>>>,
    /// The navigator's plans have a file of their own. A full catalogue is megabytes, which would
    /// be written with every frequency otherwise, while a frame waits.
    #[cfg(not(target_arch = "wasm32"))]
    plans_file: RefCell<Option<MemoryFile<Catalog>>>,
}

impl Aboard {
    pub(crate) fn with(options: Options) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    /// The buttons the crew holds on the yoke now.
    pub(crate) const fn yoke(&self) -> Yoke {
        self.yoke.get()
    }

    /// The crew holds these buttons on the yoke from now on.
    pub(crate) fn hold(&self, yoke: Yoke) {
        self.yoke.set(yoke);
        self.pressed.set(both(yoke, self.pressed.get()));
    }

    /// Whether the pilot holds the push-to-talk key.
    pub(crate) const fn talks(&self) -> bool {
        self.talks.get()
    }

    /// The pilot holds the push-to-talk key from now on, or no longer.
    pub(crate) fn talk(&self, held: bool) {
        self.talks.set(held);
    }

    /// Whoever held the buttons is gone, and what was pressed last goes too.
    pub(crate) fn leave_yoke(&self) {
        self.yoke.set(Yoke::default());
        self.pressed.set(Yoke::default());
        self.talks.set(false);
    }

    /// The buttons held now or pressed since this was asked last.
    pub(crate) fn take_pressed(&self) -> Yoke {
        both(self.yoke.get(), self.pressed.take())
    }

    /// The navigation data, read when a unit is first switched on. Which airports are in force
    /// is known for sure once the time of the flight is; see [`learn_time`](Self::learn_time).
    pub(crate) fn database(&self, ground: &Ground) -> Arc<Sim3xNavDb> {
        let known = self.database.borrow().clone();
        known.unwrap_or_else(|| self.read_database(ground))
    }

    /// Reads the navigation data as it is on the disk now.
    pub(crate) fn read_database(&self, ground: &Ground) -> Arc<Sim3xNavDb> {
        let ground = ground.clone();
        // The ground of the simulated world, which the wheels stand on, and never the
        // imagery a display shows.
        let height_ft = move |at: LatLon| {
            let place = Geodetic::from_degrees(at.lat_deg, at.lon_deg, 0.0);
            Some(ground.height_msl_m(&place)? * FEET_PER_METRE)
        };
        let parts = self.published().with_terrain(height_ft);
        let database = Arc::new(Sim3xNavDb::from_parts_that_read(parts));
        *self.database.borrow_mut() = Some(Arc::clone(&database));
        database
    }

    /// The navigation data this disk has; the airports built in where it has none.
    #[cfg(not(target_arch = "wasm32"))]
    fn published(&self) -> Parts {
        self.open_blocking();
        let data = self.options.data.clone();
        let installed = self.with_storage(|storage| storage.databases_blocking(data.clone()));
        let directories = installed.unwrap_or(data);
        let parts = if directories.is_empty() {
            warn!("no navigation data on this disk; the panel knows only the built-in airports");
            Parts::default()
        } else {
            let known = self.known_utc_s.get();
            known.map_or_else(
                || Parts::find(&directories),
                |utc_s| Parts::find_on(&directories, utc_s),
            )
        };
        *self.directories.borrow_mut() = directories;
        parts
    }

    /// A page has no disk, and knows the airports built in.
    #[cfg(target_arch = "wasm32")]
    fn published(&self) -> Parts {
        Parts::default()
    }

    /// A unit has come on at `utc_s`, in seconds from 1970. Returns whether other airports are in
    /// force then than those `in_use`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn learn_time(&self, utc_s: i64, in_use: &Sim3xNavDb) -> bool {
        self.known_utc_s.set(Some(utc_s));
        Parts::has_other_airports(&self.directories.borrow(), utc_s, in_use)
    }

    /// A page has the airports built in, on any day.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn learn_time(&self, _utc_s: i64, _in_use: &Sim3xNavDb) -> bool {
        false
    }

    /// Where the navigation data and the charts are that the avionics fly with.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn directories(&self) -> Vec<PathBuf> {
        self.directories.borrow().clone()
    }

    /// The avionics of `aircraft` as they are when their power comes on.
    pub(crate) fn wake(&self, aircraft: Aircraft) -> Suite {
        #[cfg(not(target_arch = "wasm32"))]
        self.open_blocking();
        let memory = self.memory.borrow().as_deref().cloned();
        let mut suite = match memory {
            Some(memory) => Suite::remembering(aircraft, memory),
            None => Suite::new(aircraft),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .with_storage(|storage| storage.powered_on(&suite))
            .is_some()
        {
            return suite;
        }
        suite.insert_new_card();
        suite
    }

    /// What the units beside the display knew when their power went last.
    pub(crate) const fn kept(&self) -> Kept {
        self.kept.get()
    }

    /// The plans that the navigator beside the display had then.
    pub(crate) fn plans(&self) -> Catalog {
        self.plans.borrow().clone()
    }

    /// Keeps what `suite` remembers as its power goes, and what the `units` beside it do.
    pub(crate) fn put_to_sleep(&self, suite: &Suite, units: &Stack) {
        if self.options.keeps == Keeps::Nothing {
            return;
        }
        let kept = units.kept().or(self.kept.get());
        self.kept.set(kept);
        if let Some(plans) = units.stored_plans() {
            *self.plans.borrow_mut() = plans.beside(&suite.fms.user_points);
        }
        let memory = suite.memory();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = self.units.borrow_mut().as_mut() {
            tell(file.keep_blocking(kept));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = self.plans_file.borrow_mut().as_mut() {
            tell(file.keep_blocking(self.plans()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(storage) = self.storage.borrow_mut().as_mut() {
            storage.keep_blocking(memory.clone());
        }
        *self.memory.borrow_mut() = Some(Box::new(memory));
    }

    /// Writes down now and then what the `units` beside the display with this `suite` keep.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn keep_units_blocking(&self, suite: &Suite, units: &Stack) {
        let now = Instant::now();
        if let Some(file) = self.units.borrow_mut().as_mut() {
            tell(file.step_blocking(now, || units.kept().or(self.kept.get())));
        }
        if let (Some(file), Some(plans)) =
            (self.plans_file.borrow_mut().as_mut(), units.stored_plans())
        {
            let crew = &suite.fms.user_points;
            tell(file.step_blocking(now, || plans.beside(crew)));
        }
    }

    /// Looks at the disk for a memory and a card, once.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_blocking(&self) {
        if let Keeps::In(folder) = &self.options.keeps
            && !self.opened.replace(true)
        {
            self.open_folder_blocking(folder);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_folder_blocking(&self, folder: &Path) {
        match Storage::open_blocking(folder) {
            Ok(mut storage) => {
                info!(folder = %folder.display(), "the panel keeps its memory and its card");
                *self.memory.borrow_mut() = storage.memory_blocking().map(Box::new);
                *self.storage.borrow_mut() = Some(storage);
                let mut units = MemoryFile::in_folder(folder, "units");
                if let Some(read) = units.read_blocking() {
                    self.kept.set(what_is_left(read));
                }
                *self.units.borrow_mut() = Some(units);
                let mut plans = MemoryFile::in_folder(folder, "navigator_plans");
                if let Some(read) = plans.read_blocking() {
                    *self.plans.borrow_mut() = what_is_left(read);
                }
                *self.plans_file.borrow_mut() = Some(plans);
            }
            Err(error) => warn!(%error, "the panel forgets when the program ends, and has no card"),
        }
    }

    /// Does `work` with the memory and the card on this computer's disk, if it has them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn with_storage<T>(&self, work: impl FnOnce(&mut Storage) -> T) -> Option<T> {
        self.storage.borrow_mut().as_mut().map(work)
    }
}

/// What the units have kept, as it was `read`. Tells of what is lost of it.
#[cfg(not(target_arch = "wasm32"))]
fn what_is_left<T>(read: Remembered<T>) -> T {
    if let Some(damage) = &read.damage {
        let (error, lost) = (damage as &dyn Error, read.lost.join(", "));
        warn!(
            error,
            lost, "units begin with what the display knows of them"
        );
    }
    read.memory
}

/// Tells of a memory of the units that was not kept.
#[cfg(not(target_arch = "wasm32"))]
fn tell(kept: Result<(), MemoryError>) {
    if let Err(error) = kept {
        let error = &error as &dyn Error;
        warn!(error, "what the units remember is not kept");
    }
}

/// What is held `later` or was `earlier`. Of the two ways of the trim switch the later counts.
pub(crate) const fn both(later: Yoke, earlier: Yoke) -> Yoke {
    Yoke {
        disconnect: later.disconnect || earlier.disconnect,
        trim: if later.trim == 0 {
            earlier.trim
        } else {
            later.trim
        },
    }
}
