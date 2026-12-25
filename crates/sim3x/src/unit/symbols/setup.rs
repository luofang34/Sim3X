//! The signs of the setup's pages: a wrench before what is set up. They are drawn as large as
//! they stand on the buttons.

use sim_glass::{Canvas, Rgba8, Theme};

use super::super::act::Setup;
use super::spot::Spot;

const STEEL: Rgba8 = Rgba8::rgb(190, 190, 192);
const DARK: Rgba8 = Rgba8::rgb(84, 88, 92);
const GOLD: Rgba8 = Rgba8::rgb(214, 154, 40);
const DIAL: Rgba8 = Rgba8::rgb(230, 243, 248);
const POINTS: Rgba8 = Rgba8::rgb(104, 48, 140);
const NEEDLE: Rgba8 = Rgba8::rgb(250, 118, 12);
const HANDS: Rgba8 = Rgba8::rgb(36, 84, 120);
const SEA: Rgba8 = Rgba8::rgb(0, 28, 48);
const NET: Rgba8 = Rgba8::rgb(0, 120, 150);
const LAND: Rgba8 = Rgba8::rgb(146, 200, 92);
const SKY: Rgba8 = Rgba8::rgb(0, 160, 210);
const GROUND: Rgba8 = Rgba8::rgb(118, 72, 32);
const LINK: [Rgba8; 2] = [Rgba8::rgb(72, 184, 246), Rgba8::rgb(24, 116, 178)];

/// Width and height of the sign of `page`, pixels.
pub(super) const fn size(page: Setup) -> [f32; 2] {
    match page {
        Setup::DataBar | Setup::Units => [90.0, 56.0],
        Setup::Display => [88.0, 55.0],
        Setup::Sound => [69.0, 62.0],
        Setup::Time => [92.0, 63.0],
        Setup::Map => [88.0, 58.0],
        Setup::Position => [76.0, 58.0],
        Setup::Alarms => [92.0, 61.0],
        Setup::Airspace => [74.0, 56.0],
        Setup::Devices | Setup::PairedDevices => [87.0, 71.0],
        Setup::Pfd | Setup::Engine => [80.0, 54.0],
        Setup::Autopilot => [72.0, 53.0],
        Setup::Director => [75.0, 52.0],
        Setup::Transponder => [90.0, 58.0],
        Setup::Navigation => [84.0, 56.0],
        Setup::Keyboard => [88.0, 52.0],
    }
}

/// Draws the sign of `page` round `spot`.
pub(super) fn draw(c: &mut Canvas<'_>, spot: Spot, page: Setup) {
    // Where the wrench has the middle of its ring.
    let ring = match page {
        Setup::DataBar => bar(c, spot),
        Setup::Display => screen(c, spot),
        Setup::Sound => loudspeaker(c, spot),
        Setup::Units => rules(c, spot),
        Setup::Time => clock(c, spot),
        Setup::Map => globe(c, spot),
        Setup::Position => compass(c, spot),
        Setup::Alarms => bell(c, spot),
        Setup::Airspace => airspace(c, spot),
        Setup::Devices | Setup::PairedDevices => link(c, spot),
        Setup::Pfd | Setup::Engine => instruments(c, spot),
        Setup::Autopilot => autopilot(c, spot),
        Setup::Director => director(c, spot),
        Setup::Transponder => reply(c, spot),
        Setup::Navigation => course(c, spot),
        Setup::Keyboard => keys(c, spot),
    };
    wrench(c, spot, ring);
}

/// A wrench with the middle of its ring at `ring`. What lies beneath shows between its jaws.
fn wrench(c: &mut Canvas<'_>, spot: Spot, [x, y]: [f32; 2]) {
    const SMALL: f32 = 8.6;
    const SHAFT: f32 = 9.4;
    /// The jaws: how far their middle line is from the middle, how thick they are, and where
    /// they begin and how far they go round, degrees.
    const JAWS: [f32; 2] = [7.4, 6.8];
    const ROUND: [f32; 2] = [88.0, 274.0];
    let [reach, thick] = JAWS;
    let jaws = [x + 33.0, y - 25.0, reach];
    let shaft = [[x, y], [x + 30.0, y - 22.7]];
    spot.line(c, (SHAFT + 3.0, Theme::BLACK), shaft);
    spot.disc(c, Theme::BLACK, [x, y, SMALL + 1.5]);
    spot.arc(c, (thick + 3.0, Theme::BLACK), jaws, ROUND);
    spot.line(c, (SHAFT, STEEL), shaft);
    spot.arc(c, (thick, STEEL), jaws, ROUND);
    spot.line(c, (2.4, Rgba8::rgb(222, 222, 224)), shaft);
    spot.disc(c, STEEL, [x, y, SMALL]);
    spot.disc(c, Theme::BLACK, [x, y, SMALL * 0.46]);
}

/// A bar of data over the two halves of the glass.
fn bar(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.plate(c, DARK, [-28.0, -18.5, 46.0, 28.0]);
    spot.plate(c, Rgba8::rgb(40, 42, 44), [-27.0, -17.5, 45.0, 27.0]);
    spot.plate(c, Rgba8::rgb(0, 84, 40), [-27.0, -13.0, 9.8, 27.0]);
    spot.plate(c, Theme::MAGENTA, [4.6, -17.5, 30.0, -13.0]);
    [-36.3, 6.3]
}

/// A screen with coloured stripes.
fn screen(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.plate(c, DARK, [-24.2, -23.0, 44.4, 28.2]);
    spot.plate(c, Rgba8::rgb(16, 18, 20), [-21.6, -20.4, 41.8, 19.6]);
    let stripes = [Theme::CYAN, Theme::MAGENTA, Theme::YELLOW];
    for (row, colour) in stripes.iter().cycle().take(6).enumerate() {
        let y = -17.4 + row as f32 * 6.0;
        spot.plate(c, *colour, [-20.0, y, 37.7, y + 6.0]);
    }
    for x in [-14.0, -8.0, 28.0, 34.0] {
        spot.disc(c, STEEL, [x, 23.8, 1.4]);
    }
    [-34.0, 9.8]
}

fn loudspeaker(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.oval(c, DARK, [-5.0, 4.0], [7.0, 14.0]);
    let cone = [[0.0, -4.0], [22.0, -28.0], [22.0, 30.0], [0.0, 12.0]];
    spot.fill(c, Rgba8::rgb(130, 134, 138), cone);
    let light = [[1.0, 0.0], [21.0, -4.0], [21.0, 8.0], [1.0, 7.0]];
    spot.fill(c, DIAL, light);
    spot.oval(c, STEEL, [24.5, 0.8], [9.0, 31.0]);
    spot.oval(c, DARK, [25.5, 0.8], [6.6, 26.0]);
    spot.oval(c, STEEL, [26.5, 0.8], [3.4, 12.0]);
    [-25.6, 6.4]
}

/// A rule and a measuring tape.
fn rules(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.plate(c, DIAL, [-12.6, -26.0, -1.0, 30.0]);
    for row in 0..9_u8 {
        let y = -22.0 + f32::from(row) * 6.0;
        spot.line(c, (0.9, DARK), [[-6.0, y], [-1.0, y]]);
    }
    spot.plate(c, STEEL, [10.0, -14.0, 42.0, 18.6]);
    spot.disc(c, STEEL, [28.0, -7.0, 13.8]);
    spot.disc(c, DARK, [28.0, 2.0, 11.6]);
    spot.disc(c, DIAL, [28.0, 2.0, 10.0]);
    spot.line(c, (4.0, STEEL), [[28.0, -6.0], [28.0, 10.0]]);
    spot.plate(c, Rgba8::rgb(200, 24, 36), [12.0, -17.0, 18.0, -13.0]);
    let tape = [[8.0, 10.0], [11.0, 16.0], [-25.0, 28.0], [-29.0, 21.0]];
    spot.fill(c, Rgba8::rgb(240, 184, 24), tape);
    for mark in 0..6_u8 {
        let along = f32::from(mark) * 5.6;
        let from = [2.0 - along, 12.6 + along * 0.31];
        spot.line(c, (0.9, DARK), [from, [from[0] + 1.0, from[1] + 2.6]]);
    }
    [-33.4, 7.2]
}

/// A calendar and the face of a clock.
fn clock(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    const BLUE: Rgba8 = Rgba8::rgb(24, 88, 156);
    spot.plate(c, BLUE, [-38.0, -32.5, 20.0, 14.0]);
    spot.plate(c, Theme::WHITE, [-36.6, -31.0, 18.6, 12.6]);
    for step in 0..7_u8 {
        let x = -36.6 + f32::from(step) * 9.2;
        spot.line(c, (1.0, BLUE), [[x, -23.0], [x, 12.6]]);
    }
    for step in 0..5_u8 {
        let y = -23.0 + f32::from(step) * 8.9;
        spot.line(c, (1.0, BLUE), [[-36.6, y], [18.6, y]]);
    }
    let [x, y] = [19.0, 3.6];
    spot.disc(c, Theme::BLACK, [x, y, 28.0]);
    spot.disc(c, GOLD, [x, y, 26.8]);
    spot.disc(c, Theme::WHITE, [x, y, 21.8]);
    for hour in 0..12_u8 {
        let (sin, cos) = (f32::from(hour) * 30.0).to_radians().sin_cos();
        let [near, far] = [17.6, 20.0].map(|out| [x + sin * out, y - cos * out]);
        spot.line(c, (1.0, HANDS), [near, far]);
    }
    spot.line(c, (2.0, HANDS), [[x, y], [x - 12.0, y - 16.0]]);
    spot.line(c, (2.6, HANDS), [[x, y], [x + 5.6, y - 12.0]]);
    spot.line(c, (2.0, NEEDLE), [[x, y], [x - 2.6, y + 14.0]]);
    spot.disc(c, NEEDLE, [x, y, 2.8]);
    [-37.6, 5.0]
}

/// The whole earth, flattened, with its land.
fn globe(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.oval(c, NET, [9.0, 2.3], [35.4, 26.4]);
    spot.oval(c, SEA, [9.0, 2.3], [34.4, 25.4]);
    for half in [12.0, 24.0] {
        for turned in [-1.0, 1.0] {
            let line = core::array::from_fn::<[f32; 2], 9, _>(|step| {
                let (sin, cos) = (step as f32 * 22.5 - 90.0).to_radians().sin_cos();
                [9.0 + turned * half * cos, 2.3 + 25.4 * sin]
            });
            spot.line(c, (0.9, NET), line);
        }
    }
    let africa = [
        [4.6, -4.0],
        [14.0, -7.0],
        [20.6, 1.0],
        [16.0, 7.0],
        [12.6, 18.0],
        [8.0, 17.0],
        [8.6, 7.0],
        [2.0, 3.0],
    ];
    let north = [
        [4.0, -19.0],
        [16.0, -22.6],
        [32.0, -15.0],
        [41.0, -3.0],
        [34.0, 2.0],
        [28.0, -5.0],
        [18.0, -8.6],
        [6.0, -9.0],
    ];
    let south = [
        [-14.0, 6.6],
        [-6.0, 5.0],
        [0.6, 10.0],
        [-3.0, 19.6],
        [-8.0, 22.0],
        [-12.6, 15.0],
    ];
    let west = [
        [-22.0, -4.0],
        [-10.0, -16.0],
        [-3.0, -13.0],
        [-9.0, 0.0],
        [-20.0, 4.0],
    ];
    spot.fill(c, LAND, africa);
    spot.fill(c, LAND, north);
    spot.fill(c, LAND, south);
    spot.fill(c, LAND, west);
    spot.oval(c, LAND, [34.0, 11.0], [5.0, 4.6]);
    [-34.0, 7.2]
}

/// A compass rose with its needle.
fn compass(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    let [x, y] = [10.5, 0.6];
    spot.disc(c, GOLD, [x, y, 27.6]);
    spot.disc(c, DIAL, [x, y, 23.0]);
    // Its letters E, S and W are strokes, for before a title they are smaller than any
    // lettering.
    for row in [-4.2, 0.0, 4.2] {
        spot.line(c, (1.7, POINTS), [[x + 13.4, y + row], [x + 18.2, y + row]]);
    }
    spot.line(c, (1.7, POINTS), [[x + 13.4, y - 5.0], [x + 13.4, y + 5.0]]);
    let south = [
        [x + 2.6, y + 12.0],
        [x - 0.6, y + 11.0],
        [x - 2.8, y + 13.0],
        [x + 2.8, y + 17.2],
        [x + 0.4, y + 19.6],
        [x - 2.8, y + 18.8],
    ];
    spot.line(c, (1.7, POINTS), south);
    let west = [
        [x - 20.0, y - 4.0],
        [x - 17.4, y + 5.0],
        [x - 15.0, y - 3.0],
        [x - 12.6, y + 5.0],
        [x - 10.0, y - 4.0],
    ];
    spot.line(c, (1.7, POINTS), west);
    for side in [-1.0, 1.0] {
        let [near, far] = [11.4, 14.4].map(|along| [x + side * along, y + along]);
        spot.line(c, (1.4, POINTS), [near, far]);
    }
    let needle = [[x + 1.2, y - 4.2], [x + 14.8, y - 11.8], [x + 4.2, y + 0.8]];
    spot.fill(c, NEEDLE, needle);
    spot.disc(c, GOLD, [x, y, 3.6]);
    [-29.0, 8.0]
}

/// A bell with its hammer striking.
fn bell(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    let struck = [
        [33.0, -32.0],
        [36.0, -21.0],
        [44.0, -28.0],
        [42.0, -17.6],
        [53.0, -16.0],
        [43.6, -10.0],
        [49.6, -2.0],
        [39.6, -5.0],
        [40.6, 5.6],
        [32.0, -4.0],
    ];
    spot.fill(c, Rgba8::rgb(158, 240, 20), struck);
    spot.plate(c, STEEL, [-15.0, 17.0, 14.0, 28.6]);
    spot.disc(c, Rgba8::rgb(150, 98, 12), [-2.6, -1.4, 25.0]);
    spot.disc(c, Rgba8::rgb(232, 164, 20), [-2.6, -1.4, 22.6]);
    spot.disc(c, Rgba8::rgb(150, 98, 12), [-2.6, -1.4, 3.4]);
    spot.disc(c, Rgba8::rgb(232, 164, 20), [-2.6, -1.4, 2.2]);
    let arm = [[30.6, -10.0], [30.6, 6.0], [24.6, 16.6], [16.0, 23.6]];
    spot.line(c, (3.4, STEEL), arm);
    spot.disc(c, DIAL, [30.6, -10.0, 6.0]);
    [-37.6, 7.0]
}

/// Rings of airspace, the widest on top, with the sign of a warning.
fn airspace(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    // Each has its half width, its top and its foot.
    let tiers = [[17.8, 13.0, 26.0], [21.6, -2.0, 12.0], [26.0, -20.0, -3.6]];
    for [half, top, foot] in tiers {
        let shape = [
            [10.8 - half, top],
            [10.8 + half, top],
            [10.8 + half, foot],
            [10.8 - half, foot],
        ];
        spot.fill(c, Theme::BLACK, shape);
        let round = [
            [10.8 - half, top],
            [10.8 - half, foot],
            [10.8 - half * 0.6, foot + 2.4],
            [10.8 + half * 0.6, foot + 2.4],
            [10.8 + half, foot],
            [10.8 + half, top],
        ];
        spot.line(c, (1.8, Theme::CYAN), round);
    }
    spot.oval(c, Theme::CYAN, [10.8, -20.4], [26.9, 4.6]);
    spot.oval(c, Theme::BLACK, [10.8, -20.4], [25.1, 2.9]);
    let stroke = [[5.0, -18.0], [16.6, -18.0], [13.4, 7.6], [8.2, 7.6]];
    spot.fill(c, Rgba8::rgb(250, 170, 40), stroke);
    spot.disc(c, Rgba8::rgb(250, 128, 48), [10.8, 16.4, 5.4]);
    [-28.0, 9.0]
}

/// The radio link to the crew's own devices.
fn link(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    let [x, y] = [24.0, 5.3];
    let [edge, ground] = LINK;
    spot.oval(c, edge, [x, y], [19.1, 29.2]);
    spot.oval(c, ground, [x, y], [17.2, 26.3]);
    let rune = [
        [x - 10.6, y - 10.0],
        [x + 10.6, y + 11.0],
        [x, y + 20.6],
        [x, y - 20.6],
        [x + 10.6, y - 11.0],
        [x - 10.6, y + 10.0],
    ];
    spot.line(c, (3.7, Theme::WHITE), rune);
    [-34.0, 0.6]
}

/// The flight instruments.
fn instruments(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    const TAPE: Rgba8 = Rgba8::rgb(48, 44, 40);
    spot.plate(c, Rgba8::rgb(0, 84, 180), [-35.6, -18.0, 40.0, -8.0]);
    spot.plate(c, SKY, [-35.6, -8.0, 40.0, 1.2]);
    spot.plate(c, GROUND, [-35.6, 1.2, 40.0, 27.4]);
    for x in [-19.6, 19.0] {
        spot.plate(c, TAPE, [x, -16.0, x + 6.6, 17.6]);
    }
    let symbol = [[-6.0, 3.4], [2.2, 0.8], [10.4, 3.4]];
    spot.line(c, (2.0, Theme::YELLOW), symbol);
    spot.disc(c, TAPE, [2.4, 14.4, 10.6]);
    spot.arc(c, (1.4, Theme::WHITE), [2.4, 14.4, 6.6], [0.0, 359.0]);
    spot.line(c, (1.4, Theme::WHITE), [[2.4, 11.4], [2.4, 17.4]]);
    [-32.0, 5.8]
}

/// The autopilot by its letters.
fn autopilot(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    super::menu::letters(c, spot, [-0.4, 9.8]);
    [-26.6, 3.6]
}

/// The bars of the flight director over the horizon.
fn director(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.plate(c, SKY, [-17.0, -23.6, 37.2, 0.4]);
    spot.plate(c, DIAL, [-17.0, 0.0, 37.2, 1.4]);
    spot.plate(c, GROUND, [-17.0, 1.4, 37.2, 24.0]);
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32| [10.0 + side * x, y];
        let bar = [at(1.6, 2.0), at(25.0, 7.0), at(25.0, 13.0), at(18.0, 13.0)];
        spot.fill(c, Theme::MAGENTA, bar);
        let symbol = [at(1.2, 3.0), at(18.0, 13.0), at(12.0, 13.0)];
        spot.fill(c, Theme::YELLOW, symbol);
    }
    for (half, y) in [(3.0, -5.0), (5.6, -11.0), (3.0, 11.0), (6.0, 16.6)] {
        spot.line(c, (1.0, DIAL), [[10.0 - half, y], [10.0 + half, y]]);
    }
    [-29.0, 7.4]
}

/// What the transponder answers to.
fn reply(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    let beside = Spot {
        at: spot.to(12.0, 3.0),
        scale: spot.scale * 0.8,
    };
    super::menu::sweep(c, beside);
    [-34.0, 9.0]
}

/// A course through two waypoints.
fn course(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    let way = [[-14.0, 22.0], [14.0, 2.0], [40.0, 16.0]];
    spot.line(c, (3.4, Theme::MAGENTA), way);
    for [x, y] in way {
        spot.disc(c, Theme::WHITE, [x, y, 4.6]);
    }
    [-34.0, 5.0]
}

/// A keyboard.
fn keys(c: &mut Canvas<'_>, spot: Spot) -> [f32; 2] {
    spot.plate(c, STEEL, [-24.0, -9.0, 44.0, 24.0]);
    spot.plate(c, DARK, [-22.4, -7.4, 42.4, 22.4]);
    for row in 0..3_u8 {
        for key in 0..8_u8 {
            let [x, y] = [-20.4 + f32::from(key) * 7.8, -5.2 + f32::from(row) * 7.6];
            spot.plate(c, DIAL, [x, y, x + 6.0, y + 5.4]);
        }
    }
    spot.plate(c, DIAL, [-8.0, 17.6, 28.0, 20.8]);
    [-34.0, 7.0]
}
