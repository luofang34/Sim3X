//! The airspeed, the speeds that are flagged on it, and the ground speed beneath (sec. 2.1.1).

use avionics_scales::rolling::Counter;
use glass_instruments::Window;
use sim_glass::{Canvas, Point, Rect, Rgba8, Theme, pt};
use sim3x_standby::{AirView, Ground, Reference, Speeds, View};

use crate::faces::bold;

use super::{AIRSPEED, CENTRE, DULL, FOOT, SCREEN, boxed, failed, marks, stacked};

/// Pixels that a knot takes.
const PX_PER_KT: f32 = 8.0;
/// The scale begins here, and below it the airspeed is not known.
const ALIVE_KT: f64 = 30.0;
/// Where the scale rests while there is no airspeed, as that of the display does.
const RESTS_KT: f64 = 23.0;
/// The coloured strip, and how much of it the white takes beside the green.
const STRIP: f32 = 14.0;
const HALF: f32 = 6.0;
/// The upper half of the pointer with the window of the ones, and without it.
const POINTER: [[f32; 2]; 6] = [
    [123.0, 0.0],
    [108.6, 10.0],
    [108.6, 57.4],
    [76.0, 57.4],
    [76.0, 28.0],
    [8.6, 28.0],
];
const NO_FIGURES: [[f32; 2]; 4] = [[123.0, 0.0], [108.6, 10.0], [108.6, 28.0], [8.6, 28.0]];
/// What is seen of the ones, and how much of the others.
const ONES: Rect = Rect::new(77.5, 184.0, 29.6, 112.0);
const HIGHER: [f32; 2] = [30.0, 53.0];
/// The middles of the tens and the hundreds, the height of all figures, and the way from one to the
/// next.
const WHEELS: [f32; 2] = [61.0, 30.0];
const FIGURE: f32 = 28.0;
const PITCH: f32 = 48.0;
/// The trend beside the strip.
const TREND: f32 = 10.0;
/// The box of the ground speed.
const GROUND: Rect = Rect::new(0.0, FOOT, AIRSPEED.w, SCREEN[1] as f32 - FOOT);
/// The height of a line in the list of the references.
const LISTED: f32 = 30.0;

/// The value at the middle of the scale.
const fn shown(air: &AirView) -> f64 {
    air.ias_kt.max(RESTS_KT)
}

/// The tape with its colours, the trend and the references.
pub(super) fn scale(canvas: &mut Canvas<'_>, view: &View, air: &AirView) {
    let shown = shown(air);
    let y = |kt: f64| CENTRE.y - (kt - shown) as f32 * PX_PER_KT;
    canvas.clipped(AIRSPEED, |canvas| {
        if let Some(speeds) = &view.speeds {
            strip(canvas, speeds, &y);
        }
        ticks(canvas, shown as f32);
    });
    let unit = pt(7.0, 402.0);
    stacked(canvas, unit, bold(11.0, DULL), 20.0, ["K", "T"]);
    if air.ias_kt < ALIVE_KT {
        return listed(canvas, &view.references);
    }
    trend(canvas, air);
    for flag in view.references.iter().flatten() {
        let at = y(flag.kt);
        if (AIRSPEED.y..AIRSPEED.bottom()).contains(&at) {
            lettered(canvas, pt(AIRSPEED.right() + 1.0, at), flag.letter);
        }
    }
}

fn ticks(canvas: &mut Canvas<'_>, shown: f32) {
    let reach = CENTRE.y / PX_PER_KT + 5.0;
    let every = marks(5.0, Some(ALIVE_KT as f32)).between(shown - reach, shown + reach);
    for value in every.into_iter().flatten() {
        let at = CENTRE.y - (value - shown) * PX_PER_KT;
        let is_long = value % 10.0 == 0.0;
        let long = if is_long { 20.0 } else { 16.0 };
        let edge = AIRSPEED.right();
        canvas.fill(Rect::new(edge - long, at - 1.75, long, 3.5), Theme::WHITE);
        if is_long {
            let style = bold(24.0, Theme::WHITE);
            canvas.text(pt(62.0, at), style, &format!("{value:.0}"));
        }
    }
}

/// The colours of the speeds, whose heights `y` gives: red below the stall, white for the flaps,
/// green, yellow, and red and white stripes from the never exceed speed on.
fn strip(canvas: &mut Canvas<'_>, speeds: &Speeds, y: &impl Fn(f64) -> f32) {
    let left = AIRSPEED.right() - STRIP;
    let mut band = |[from, to]: [f64; 2], [x, wide]: [f32; 2], colour: Rgba8| {
        canvas.fill(Rect::new(left + x, y(to), wide, y(from) - y(to)), colour);
    };
    let whole = [0.0, STRIP];
    let (flaps, clean) = (speeds.stall_flaps_kt, speeds.stall_clean_kt);
    let (white, green) = (speeds.full_flaps_kt, speeds.rough_air_kt);
    // From far below the scale, which is not seen at its foot.
    band([-ALIVE_KT, flaps], whole, Theme::RED);
    band([flaps, white], whole, Theme::WHITE);
    band([clean, white], [0.0, STRIP - HALF], Theme::GREEN);
    band([white, green], whole, Theme::GREEN);
    band([green, speeds.never_exceed_kt], whole, Theme::YELLOW);
    let foot = y(speeds.never_exceed_kt).min(AIRSPEED.bottom());
    if foot > AIRSPEED.y {
        stripes(
            canvas,
            Rect::new(left, AIRSPEED.y, STRIP, foot - AIRSPEED.y),
        );
    }
}

/// White stripes on red, from the foot of `part` up.
fn stripes(canvas: &mut Canvas<'_>, part: Rect) {
    const APART: f32 = 24.0;
    canvas.fill(part, Theme::RED);
    canvas.clipped(part, |canvas| {
        let mut foot = part.bottom();
        while foot > part.y - APART {
            let stripe = [
                pt(part.x, foot),
                pt(part.right(), foot - 14.0),
                pt(part.right(), foot - 24.0),
                pt(part.x, foot - 10.0),
            ];
            canvas.polygon(&stripe, Theme::WHITE);
            foot -= APART;
        }
    });
}

/// The bar from the airspeed to what it will be in six seconds. At a steady speed there is none.
fn trend(canvas: &mut Canvas<'_>, air: &AirView) {
    if air.trend_kt.abs() < 1.0 {
        return;
    }
    let end = CENTRE.y - air.trend_kt as f32 * PX_PER_KT;
    let end = end.clamp(AIRSPEED.y, AIRSPEED.bottom());
    let (x, right) = (AIRSPEED.right(), AIRSPEED.right() + TREND);
    let (top, high) = (end.min(CENTRE.y), (end - CENTRE.y).abs());
    canvas.fill(Rect::new(x, top, TREND, high), Theme::MAGENTA);
    let edge = [
        pt(x, CENTRE.y),
        pt(right, CENTRE.y),
        pt(right, end),
        pt(x, end),
    ];
    canvas.path(&edge, 1.5, Theme::WHITE);
}

/// The flag of a reference, whose `tip` points at the scale.
fn lettered(canvas: &mut Canvas<'_>, tip: Point, letter: char) {
    let at = |right: f32, down: f32| pt(tip.x + right, tip.y + down);
    let flag = [
        at(0.0, 0.0),
        at(6.0, -10.0),
        at(28.0, -10.0),
        at(28.0, 10.0),
        at(6.0, 10.0),
    ];
    canvas.polygon(&flag, Theme::BLACK);
    let style = bold(12.0, Theme::CYAN);
    canvas.text(at(16.0, 0.0), style, letter.encode_utf8(&mut [0; 4]));
}

/// The references at the foot of the tape while there is no airspeed (sec. 2.1.1.1), the fastest
/// first. No figure shows them; with their values they are like the display's.
fn listed(canvas: &mut Canvas<'_>, references: &[Option<Reference>]) {
    let mut flags: Vec<_> = references.iter().flatten().collect();
    flags.sort_by(|one, other| one.kt.total_cmp(&other.kt));
    let mut y = AIRSPEED.bottom() - LISTED / 2.0 - 4.0;
    for flag in flags {
        let value = format!("{:.0}", flag.kt);
        let style = bold(17.0, Theme::CYAN).right();
        canvas.text(pt(72.0, y), style, &value);
        lettered(canvas, pt(80.0, y), flag.letter);
        y -= LISTED;
    }
}

/// The black pointer with the rolling figures: red from the never exceed speed on, and yellow
/// figures when the trend goes beyond it. Without an airspeed it has dashes, as on the display.
pub(super) fn pointer(canvas: &mut Canvas<'_>, view: &View, air: &AirView) {
    let limit = view.speeds.map_or(f64::INFINITY, |it| it.never_exceed_kt);
    let (ground, colour) = if air.ias_kt >= limit {
        (Theme::RED, Theme::WHITE)
    } else if air.ias_kt + air.trend_kt > limit {
        (Theme::BLACK, Theme::YELLOW)
    } else {
        (Theme::BLACK, Theme::WHITE)
    };
    let counter = Counter::<2>::of(air.ias_kt, 1.0, 10).filter(|_| air.ias_kt >= ALIVE_KT);
    let style = bold(FIGURE, colour);
    let Some(counter) = counter else {
        super::outlined(canvas, &NO_FIGURES, ground);
        return canvas.text(pt(60.0, CENTRE.y), style, "---");
    };
    super::outlined(canvas, &POINTER, ground);
    let window = |part: Rect, x: f32| Window {
        part,
        rest: pt(x, CENTRE.y),
        pitch: PITCH,
        style,
    };
    let ones = counter.lowest.map(|(one, above)| (one.to_string(), above));
    window(ONES, ONES.centre().x).roll(canvas, ones);
    super::fade(canvas, ONES, ground);
    for (x, wheel) in WHEELS.into_iter().zip(counter.higher) {
        let part = Rect::centred(pt(x, CENTRE.y), HIGHER[0], HIGHER[1]);
        window(part, x).roll(canvas, super::turning(wheel));
    }
}

/// The box with the speed over the ground.
pub(super) fn ground_speed(canvas: &mut Canvas<'_>, ground: Option<&Ground>) {
    boxed(canvas, GROUND);
    let y = GROUND.centre().y;
    let Some(ground) = ground else {
        let field = GROUND.inset(2.0);
        return failed::word(canvas, field, field.centre(), 16.0, "GS");
    };
    canvas.text(pt(9.0, y + 1.0), bold(12.4, DULL).left(), "GS");
    let style = bold(23.4, Theme::MAGENTA).right();
    let value = format!("{:.0}", ground.speed_kt);
    canvas.text(pt(111.0, y), style, &value);
    let unit = bold(9.0, Theme::MAGENTA);
    stacked(canvas, pt(120.0, y - 6.0), unit, 12.0, ["K", "T"]);
}
