//! The signs of the pages that the main menu leads to: in their titles and on its buttons.

use std::f32::consts::TAU;

use sim_glass::{Canvas, Point, Rgba8, Theme};

use super::super::act::Setup;
use super::spot::Spot;
use super::{configuration, menu, setup};

const BRASS: Rgba8 = Rgba8::rgb(226, 162, 44);
const POST: Rgba8 = Rgba8::rgb(168, 122, 102);
const COVER: Rgba8 = Rgba8::rgb(108, 100, 60);
const PAPER: Rgba8 = Rgba8::rgb(200, 224, 196);
const INK: Rgba8 = Rgba8::rgb(116, 152, 116);
const SEA: Rgba8 = Rgba8::rgb(20, 122, 172);
const LAND: Rgba8 = Rgba8::rgb(128, 182, 112);
const DISCS: [Rgba8; 2] = [Rgba8::rgb(52, 176, 218), Rgba8::rgb(108, 106, 188)];
const TOP_DISC: Rgba8 = Rgba8::rgb(0, 128, 170);

/// What stands before the title of a page and on the button that leads to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    /// A pair of scales.
    Scales,
    /// An open book.
    Book,
    /// The earth under a star.
    Track,
    /// A stack of discs.
    Discs,
    /// A list of three rows.
    List,
    /// Callipers and a wheel with teeth.
    Callipers,
    Toolbox,
    /// A radio by its number.
    Com(u8),
    /// A navigation receiver by its number.
    Nav(u8),
    Headset,
    /// The sweep of a radar.
    Sweep,
    /// The autopilot's letters.
    Autopilot,
    /// The navigator in the panel.
    Navigator,
    /// A pad with waypoints.
    Plans,
    /// A flight from the side.
    Profile,
    Watch,
    Flag,
    /// A list with its ticks.
    Checks,
    /// A mast that sends.
    Tower,
    Warning,
    Envelope,
    /// The crew alerts.
    Lamps,
    /// A cloth on a screen.
    Cloth,
    /// A scope with its trace: the pages of the configuration mode.
    Scope,
    /// An arrow that turns back.
    Return,
    /// A wrench before what a page of the setup is about.
    Setup(Setup),
}

/// Height of a sign before a title, pixels.
const BEFORE_TITLE: f32 = 30.0;

impl Sign {
    /// Its width before a title and how much larger or smaller than drawn it is there, and
    /// the same of it on a button.
    const fn look(self) -> [[f32; 2]; 2] {
        // These are drawn as they stand before a title, the others as on a button.
        let [wide, high] = match self {
            Self::Scales => return [[40.0, 1.0], [71.0, 1.78]],
            Self::Book => return [[36.0, 1.0], [67.0, 1.86]],
            Self::Track => return [[30.0, 1.0], [67.0, 2.2]],
            Self::Discs => return [[28.0, 1.0], [56.0, 2.0]],
            Self::List => return [[41.0, 1.0], [70.0, 1.7]],
            Self::Setup(page) => setup::size(page),
            Self::Callipers => [69.0, 58.0],
            Self::Toolbox => [63.0, 47.0],
            Self::Com(_) | Self::Nav(_) => [49.0, 49.0],
            Self::Headset => [54.0, 54.0],
            Self::Sweep => [87.0, 50.0],
            Self::Autopilot => [74.0, 35.0],
            Self::Navigator => [68.0, 42.0],
            Self::Plans => [44.0, 46.0],
            Self::Profile => [77.0, 38.0],
            Self::Watch => [48.0, 50.0],
            Self::Flag => [65.0, 65.0],
            Self::Checks => [36.0, 48.0],
            Self::Tower => [41.0, 70.0],
            Self::Warning => [64.0, 55.0],
            Self::Envelope => [56.0, 36.0],
            Self::Lamps => [52.0, 41.0],
            Self::Cloth => [66.0, 44.0],
            Self::Scope => [60.0, 60.0],
            Self::Return => [48.0, 33.0],
        };
        let share = BEFORE_TITLE / high;
        [[wide * share, share], [wide, 1.0]]
    }

    /// Its width before a title, pixels.
    pub(crate) const fn wide(self) -> f32 {
        let [[wide, _], _] = self.look();
        wide
    }
}

/// Draws `sign` round `at` as it stands before a title.
pub(crate) fn sign(c: &mut Canvas<'_>, at: Point, sign: Sign) {
    let [[_, scale], _] = sign.look();
    draw(c, Spot { at, scale }, sign);
}

/// Draws `sign` round `at` as it stands on a button.
pub(crate) fn picture(c: &mut Canvas<'_>, at: Point, sign: Sign) {
    let [_, [_, scale]] = sign.look();
    draw(c, Spot { at, scale }, sign);
}

fn draw(c: &mut Canvas<'_>, spot: Spot, sign: Sign) {
    match sign {
        Sign::Scales => scales(c, spot),
        Sign::Book => book(c, spot),
        Sign::Track => earth(c, spot),
        Sign::Discs => discs(c, spot),
        Sign::List => menu::list(c, spot),
        Sign::Callipers => menu::callipers(c, spot),
        Sign::Toolbox => menu::toolbox(c, spot),
        Sign::Com(number) => menu::com(c, spot, number),
        Sign::Nav(number) => menu::nav(c, spot, number),
        Sign::Headset => menu::headset(c, spot),
        Sign::Sweep => menu::sweep(c, spot),
        Sign::Autopilot => menu::letters(c, spot, [0.0, 0.0]),
        Sign::Navigator => menu::navigator(c, spot),
        Sign::Plans => menu::plans(c, spot),
        Sign::Profile => menu::profile(c, spot),
        Sign::Watch => menu::watch(c, spot),
        Sign::Flag => menu::flag(c, spot),
        Sign::Checks => menu::checks(c, spot),
        Sign::Tower => menu::tower(c, spot),
        Sign::Warning => menu::warning(c, spot),
        Sign::Envelope => menu::envelope(c, spot),
        Sign::Lamps => menu::lamps(c, spot),
        Sign::Cloth => menu::cloth(c, spot),
        Sign::Scope => configuration::scope(c, spot),
        Sign::Return => configuration::back(c, spot),
        Sign::Setup(page) => setup::draw(c, spot, page),
    }
}

fn scales(c: &mut Canvas<'_>, spot: Spot) {
    let thin = (0.8, Rgba8::rgb(132, 100, 48));
    for [x, beam, pan] in [[-14.0, -10.0, 4.0], [14.0, -14.0, 0.0]] {
        spot.line(c, thin, [[x - 5.5, pan], [x, beam], [x + 5.5, pan]]);
        let bowl = [
            [x - 6.0, pan],
            [x + 6.0, pan],
            [x + 3.0, pan + 3.0],
            [x - 3.0, pan + 3.0],
        ];
        spot.fill(c, BRASS, bowl);
        spot.disc(c, BRASS, [x, beam, 1.6]);
    }
    spot.line(c, (1.6, BRASS), [[-14.0, -10.0], [14.0, -14.0]]);
    spot.line(c, (3.4, POST), [[0.0, -13.5], [0.0, 13.0]]);
    spot.line(c, (2.8, POST), [[-8.5, 14.0], [8.5, 14.0]]);
}

fn book(c: &mut Canvas<'_>, spot: Spot) {
    let cover = [
        [-18.0, -7.0],
        [-7.0, -15.0],
        [3.0, -2.0],
        [13.5, -4.5],
        [18.0, 1.5],
        [8.5, 15.0],
        [-10.0, 9.5],
    ];
    spot.fill(c, COVER, cover);
    let left = [[-16.0, -7.5], [-7.0, -14.0], [2.5, -1.5], [-7.5, 6.5]];
    let right = [
        [2.5, -1.5],
        [13.0, -3.5],
        [16.5, 1.0],
        [8.0, 12.0],
        [-7.5, 6.5],
    ];
    spot.fill(c, PAPER, left);
    spot.fill(c, PAPER, right);
    for line in 1..5_u8 {
        let along = f32::from(line) / 5.0;
        let across = |[ax, ay]: [f32; 2], [bx, by]: [f32; 2]| {
            [ax + (bx - ax) * along, ay + (by - ay) * along]
        };
        let [far, near, spine, low] = left;
        spot.line(c, (0.9, INK), [across(far, low), across(near, spine)]);
        let [spine, far, _, near, low] = right;
        spot.line(c, (0.9, INK), [across(spine, low), across(far, near)]);
    }
}

fn earth(c: &mut Canvas<'_>, spot: Spot) {
    spot.disc(c, SEA, [0.0, 0.0, 15.0]);
    let lands = [
        [5.5, -8.5, 5.0],
        [9.5, -4.0, 4.0],
        [3.5, 1.0, 3.6],
        [-5.0, 6.0, 4.0],
        [10.5, 5.5, 2.4],
        [-1.0, -5.0, 2.2],
    ];
    for land in lands {
        spot.disc(c, LAND, land);
    }
    let star = [
        [-10.0, -15.0],
        [-8.9, -10.1],
        [-4.0, -9.0],
        [-8.9, -7.9],
        [-10.0, -3.0],
        [-11.1, -7.9],
        [-16.0, -9.0],
        [-11.1, -10.1],
    ];
    spot.fill(c, Theme::WHITE, star);
}

fn discs(c: &mut Canvas<'_>, spot: Spot) {
    const HALF: f32 = 14.0;
    const PLATE: f32 = 5.6;
    let oval = |y: f32| {
        core::array::from_fn::<[f32; 2], 24, _>(|place| {
            let (sin, cos) = (place as f32 / 24.0 * TAU).sin_cos();
            [cos * HALF, y + sin * 3.6]
        })
    };
    let [light, dark] = DISCS;
    // From the lowest up, each standing on the one beneath it.
    for (row, colour) in [dark, light, dark, light].into_iter().enumerate() {
        let top = 5.8 - row as f32 * PLATE;
        let side = [
            [-HALF, top],
            [HALF, top],
            [HALF, top + PLATE],
            [-HALF, top + PLATE],
        ];
        spot.fill(c, colour, oval(top + PLATE));
        spot.fill(c, colour, side);
        // What is written on it.
        for mark in 0..6_u8 {
            let x = -10.5 + f32::from(mark) * 4.2;
            let sag = 3.4 * (1.0 - (x / HALF) * (x / HALF)).sqrt();
            let lines = [[x, top + sag + 1.2], [x, top + sag + 4.4]];
            spot.line(c, (0.9, Rgba8::rgb(206, 230, 244)), lines);
        }
    }
    spot.fill(c, TOP_DISC, oval(-11.0));
}
