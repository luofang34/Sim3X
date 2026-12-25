//! Whether what is flown by shows on every colour the ground can have.

mod above;
mod ahead;
mod plan;

use std::time::Duration;

use sim_glass::{Faces, MapView, Rect, Rgba8, UnitFrame};
use sim_glass_view::{MapPicture, UnitView};
use sim_render::HeadlessGpu;
use sim3x::unit::{DisplayUnit, HostTerrain, SCREEN_PX};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::earth::LatLon;
use sim3x_panel::pixels_blocking;

use super::pictures;

/// Least contrast by which something shows.
const SHOWS: f64 = 3.0;
/// How far from where the bare ground ends there must be something that shows, pixels: a
/// light line begins beneath the pixel that its dark edge shares with the ground and two of
/// the edge alone.
const NEAR_PX: i32 = 3;

/// The two colours that the pilot's guide prints a thing in, its own and that of its edge or
/// of what it stands on, and the page.
#[derive(Debug, Clone, Copy)]
struct Printed {
    colours: [[u8; 3]; 2],
    page: u16,
}

impl Printed {
    /// The guide's own colours do not show on `ground` either.
    fn is_lost_on(&self, ground: [u8; 3]) -> bool {
        !self
            .colours
            .iter()
            .any(|colour| contrast(*colour, ground) >= SHOWS)
    }
}

fn luminance([r, g, b]: [u8; 3]) -> f64 {
    let [r, g, b] = [r, g, b].map(|part| (f64::from(part) / 255.0).powf(2.2));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The contrast of two colours, as the Web's rules for legible pages reckon it.
fn contrast(one: [u8; 3], other: [u8; 3]) -> f64 {
    let [one, other] = [one, other].map(luminance);
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// The colour of ground with a shade drawn over it: the display mixes light, not numbers.
fn shaded(under: Rgba8, shade: Rgba8) -> Rgba8 {
    let share = f64::from(shade.a) / 255.0;
    let mixed = |over: u8, under: u8| {
        let [over, under] = [over, under].map(|part| (f64::from(part) / 255.0).powf(2.2));
        let light = over * share + under * (1.0 - share);
        (light.powf(1.0 / 2.2) * 255.0).round() as u8
    };
    Rgba8::rgb(
        mixed(shade.r, under.r),
        mixed(shade.g, under.g),
        mixed(shade.b, under.b),
    )
}

/// A picture of the display over a ground of one colour.
struct Picture {
    rgba: Vec<u8>,
    ground: [u8; 3],
}

impl Picture {
    fn at(&self, [x, y]: [i32; 2]) -> [u8; 3] {
        let at = (y * SCREEN_PX[0] as i32 + x) as usize * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    /// Something is drawn there.
    fn drawn(&self, at: [i32; 2]) -> bool {
        let parts = self.at(at).into_iter().zip(self.ground);
        parts.into_iter().any(|(a, b)| a.abs_diff(b) > 24)
    }

    fn shows(&self, at: [i32; 2]) -> bool {
        contrast(self.at(at), self.ground) >= SHOWS
    }

    /// Where in `area` the bare ground ends and nothing `near`, in pixels, shows.
    fn lost(&self, area: Rect, near: i32) -> Vec<[i32; 2]> {
        let [left, right] = [area.x, area.right()].map(|x| x as i32);
        let [top, foot] = [area.y, area.bottom()].map(|y| y as i32);
        let places = (top..foot).flat_map(|y| (left..right).map(move |x| [x, y]));
        let lost = places.filter(|&[x, y]| {
            let beside = [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]];
            let begins = self.drawn([x, y]) && beside.iter().any(|at| !self.drawn(*at));
            let near = -near..=near;
            let mut near = near
                .clone()
                .flat_map(|dy| near.clone().map(move |dx| [dx, dy]));
            begins && !near.any(|[dx, dy]| self.shows([x + dx, y + dy]))
        });
        lost.collect()
    }
}

/// A display with a view of it.
struct Display {
    gpu: HeadlessGpu,
    view: UnitView,
    unit: DisplayUnit,
    flier: Flier,
    frames: u64,
}

impl Display {
    /// Whose host draws all the ground.
    fn new(flier: Flier) -> Self {
        let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
        let faces = Faces::load().unwrap();
        let view = pollster::block_on(UnitView::new(&gpu.device, faces, SCREEN_PX)).unwrap();
        let mut unit = DisplayUnit::new(faces);
        unit.pass_startup();
        unit.set_terrain(HostTerrain::Whole);
        Self {
            gpu,
            view,
            unit,
            flier,
            frames: 0,
        }
    }

    /// What it draws of the aircraft `at` a place, a moment after it got there.
    fn frame(&mut self, at: LatLon) -> UnitFrame {
        self.flier.at = at;
        self.flier.fly(0.1);
        self.frames += 1;
        let now = Duration::from_secs(5 + self.frames);
        let Flier { suite, world, .. } = &self.flier;
        self.unit.draw(suite, world, now).unwrap()
    }

    /// The picture of `frame` over a ground of one colour.
    fn picture(&mut self, frame: &UnitFrame, map: &MapView, ground: Rgba8) -> Picture {
        let gpu = (&self.gpu.device, &self.gpu.queue);
        let Rgba8 { r, g, b, .. } = ground;
        let flat = pictures::ground(gpu, [1, 1], &[r, g, b, 255]);
        let maps = [MapPicture {
            id: &map.id,
            view: &flat,
        }];
        let mut encoder = gpu.0.create_command_encoder(&Default::default());
        self.view
            .encode(gpu.0, gpu.1, &mut encoder, frame, &maps)
            .unwrap();
        gpu.1.submit([encoder.finish()]);
        Picture {
            rgba: pixels_blocking(gpu, self.view.screen(), SCREEN_PX).unwrap(),
            ground: [r, g, b],
        }
    }
}
