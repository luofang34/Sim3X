//! What is seen when a picture cannot be drawn.

mod built_in;
mod dimmed;
mod failing;
mod ground;

use sim_render::HeadlessGpu;
use sim3x::face::Worked;
use sim3x_avionics::demo::Flier;

use super::*;
use crate::crew::CrewAction;
use crate::pixels_blocking;

/// The middle of the screen, where the two lines of the cross meet.
const MIDDLE: [u32; 2] = [SCREEN_PX[0] / 2, SCREEN_PX[1] / 2];

struct Seen {
    rows: Vec<u8>,
    width: u32,
}

impl Seen {
    fn at(&self, [x, y]: [u32; 2]) -> [u8; 3] {
        let first = ((y * self.width + x) * 4) as usize;
        self.rows[first..first + 3].try_into().unwrap()
    }
}

struct Bench {
    gpu: HeadlessGpu,
    panel: Panel,
    flier: Flier,
}

impl Bench {
    fn new() -> Self {
        let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
        let mut panel = pollster::block_on(Panel::new(&gpu.device)).unwrap();
        panel.pass_startup();
        Self {
            gpu,
            panel,
            flier: Flier::touring(),
        }
    }

    fn draw(&mut self) {
        let gpu = (&self.gpu.device, &self.gpu.queue);
        self.panel.draw(gpu, (&self.flier.suite, &self.flier.world));
    }

    fn seen(&self) -> Seen {
        let gpu = (&self.gpu.device, &self.gpu.queue);
        let (screen, size) = self.panel.screen();
        Seen {
            rows: pixels_blocking(gpu, screen, size).unwrap(),
            width: size[0],
        }
    }

    /// The bezel and the mode controller.
    fn face(&self) -> Vec<u8> {
        let gpu = (&self.gpu.device, &self.gpu.queue);
        let view = &self.panel.face_view;
        pixels_blocking(gpu, view.screen(), view.size()).unwrap()
    }
}

#[test]
fn a_screen_that_cannot_be_shown_is_crossed_out_and_comes_back() {
    let mut bench = Bench::new();
    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    let size = bench.panel.screen().1;
    let scaled = |[x, y]: [u32; 2]| [x * size[0] / SCREEN_PX[0], y * size[1] / SCREEN_PX[1]];
    let below = scaled([MIDDLE[0], SCREEN_PX[1] - 4]);
    let working = bench.seen();

    let mut unreadable = UnitFrame {
        size: SCREEN_PX,
        ..UnitFrame::default()
    };
    unreadable.sheets[0].scenes.push(SceneSlot {
        rect: sim_glass::Rect::new(0.0, 0.0, 100.0, 100.0),
        scene: vec![0xff; 8],
        keep: sim_glass::Keep::Always,
    });
    let gpu = (&bench.gpu.device, &bench.gpu.queue);
    let error = bench.panel.show(gpu, &unreadable).unwrap_err();
    let why = bench.panel.cross_out(gpu, error).unwrap_err();
    assert!(matches!(why, PanelError::Draw(_)), "{why}");
    let seen = bench.seen();
    let [red, green, blue] = seen.at(scaled(MIDDLE));
    assert!(red > 150 && green < 60 && blue < 60, "the cross");
    assert_eq!(seen.at(below), [0; 3], "and nothing of the old picture");

    let knob = sim_glass::UnitInput::Press(sim_glass::Knob::Left);
    let shown = (&bench.flier.suite, &bench.flier.world as _);
    let now = bench.panel.now();
    let turned = bench.panel.work(Some(Worked::Display(knob)), now, shown);
    assert_eq!(turned, Vec::<CrewAction>::new(), "nobody turns it unseen");

    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    assert!(
        bench.seen().rows == working.rows,
        "the next picture is whole"
    );
}

/// The crew passes no start-up page again and finds its page where it was.
#[test]
fn a_panel_goes_on_as_it_was_on_another_device() {
    let mut bench = Bench::new();
    let knob = sim_glass::UnitInput::Turn {
        knob: sim_glass::Knob::Right,
        ring: sim_glass::KnobRing::Outer,
        detents: 2,
    };
    bench.draw();
    let first = bench.seen();
    let shown = (&bench.flier.suite, &bench.flier.world as _);
    let now = bench.panel.now();
    bench.panel.work(Some(Worked::Display(knob)), now, shown);
    bench.draw();
    let before = bench.seen();
    let face = bench.face();
    assert!(before.rows != first.rows, "another page");

    bench.panel.use_maps(None);
    bench.gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    pollster::block_on(bench.panel.move_to(&bench.gpu.device)).unwrap();
    assert!(
        bench.panel.wants_maps(),
        "its maps were on the other device"
    );
    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    assert!(bench.seen().rows == before.rows, "the same page");
    assert!(bench.face() == face, "in the same bezel");
}
