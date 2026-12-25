//! Every page over the busiest places, where a scene is fullest.

use std::path::PathBuf;
use std::time::Duration;

use sim_glass::{Faces, Knob, KnobRing, UnitInput};
use sim_glass_view::UnitView;
use sim_render::HeadlessGpu;
use sim3x::unit::{DisplayUnit, SCREEN_PX};
use sim3x_avionics::demo::{Flier, World, swarm};
use sim3x_avionics::navdata::NavDb;
use sim3x_navdata::Sim3xNavDb;

/// The last three have the most obstacles around them.
const BUSY: [&str; 12] = [
    "KJFK", "KLAX", "KORD", "KATL", "KDFW", "KSFO", "KDCA", "KILG", "KPHX", "KSWW", "TT68", "16TX",
];
/// Pages the outer ring goes round.
const PAGES: usize = 11;
/// Steps from the closest range to the widest.
const RANGES: i32 = 30;

/// Bytes a scene may have here, three quarters of what a renderer takes.
const FULLEST: usize = 48 * 1_024;
/// Bytes the triangles of a sheet may have here, half of what the renderer takes: nothing is
/// to be left out anywhere.
const MOST_TRIANGLES: usize = 128 * 1_024 * 1_024;

struct Sweep {
    unit: DisplayUnit,
    view: UnitView,
    gpu: HeadlessGpu,
    db: Box<dyn NavDb>,
    flier: Flier,
    now: Duration,
    most_bytes: usize,
    most_triangles: usize,
}

impl Sweep {
    fn new(db: Box<dyn NavDb>) -> Self {
        let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
        let faces = Faces::load().unwrap();
        let size = SCREEN_PX.map(|px| px * 2);
        let mut unit = DisplayUnit::new(faces);
        unit.pass_startup();
        Self {
            unit,
            view: pollster::block_on(UnitView::new(&gpu.device, faces, size)).unwrap(),
            gpu,
            db,
            flier: Flier::touring(),
            now: Duration::from_secs(5),
            most_bytes: 0,
            most_triangles: 0,
        }
    }

    fn turn(&mut self, ring: KnobRing, detents: i32) {
        let input = UnitInput::Turn {
            knob: Knob::Right,
            ring,
            detents,
        };
        let asked = self
            .unit
            .handle(&input, &self.flier.suite, &*self.db, self.now);
        for command in asked {
            self.flier.send(command);
        }
    }

    /// Draws a frame as a display does, without the pictures beneath it.
    fn look(&mut self, of: &str) {
        self.now += Duration::from_millis(40);
        let frame = self
            .unit
            .draw(&self.flier.suite, &*self.db, self.now)
            .unwrap();
        assert_eq!(self.unit.refused(), None, "{of}");
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let mut encoder = device.create_command_encoder(&Default::default());
        let encoded = self.view.encode(device, queue, &mut encoder, &frame, &[]);
        assert!(encoded.is_ok(), "{of}: {encoded:?}");
        queue.submit([encoder.finish()]);
        let wait = wgpu::PollType::wait_indefinitely();
        device.poll(wait).unwrap();
        let scenes = frame.sheets.iter().flat_map(|sheet| &sheet.scenes);
        let fullest = scenes.map(|slot| slot.scene.len()).max();
        self.most_bytes = self.most_bytes.max(fullest.unwrap_or_default());
        self.most_triangles = self.most_triangles.max(self.view.symbol_bytes());
    }

    /// Looks at every page at every range from where the aircraft is.
    fn every_page(&mut self, place: &str) {
        [self.most_bytes, self.most_triangles] = [0; 2];
        self.turn(KnobRing::Outer, -(PAGES as i32));
        for page in 0..PAGES {
            self.turn(KnobRing::Inner, RANGES);
            for step in 0..=RANGES {
                self.look(&format!("{place} page {page} range {step}"));
                self.turn(KnobRing::Inner, -1);
            }
            self.turn(KnobRing::Outer, 1);
        }
        let most = [self.most_bytes, self.most_triangles];
        assert!(most[0] < FULLEST, "{place}: {most:?}");
        assert!(most[1] < MOST_TRIANGLES, "{place}: {most:?}");
    }
}

/// More names, masts and aircraft than at any of the places below.
#[test]
fn every_page_can_be_drawn_over_a_crowded_place() {
    let here = Flier::touring().at;
    let mut sweep = Sweep::new(Box::new(World::crowded(here)));
    sweep.flier.fault = swarm;
    sweep.flier.fly(3.0);
    sweep.every_page("a crowd");
}

#[test]
#[ignore = "needs the compiled databases"]
fn every_page_can_be_drawn_over_the_busiest_places() {
    let list = std::env::var_os("SIM3X_NAVDATA_DIRS").unwrap();
    let folders: Vec<PathBuf> = std::env::split_paths(&list).collect();
    let mut sweep = Sweep::new(Box::new(Sim3xNavDb::open(&folders)));
    for ident in BUSY {
        let place = sweep.db.airport(ident).unwrap().point;
        sweep.flier.at = place.at;
        sweep.flier.world.more = vec![place];
        sweep.flier.fly(3.0);
        sweep.every_page(ident);
    }
}
