//! The altitude and what the altimeter is set to (sec. 2.1.3).

use avionics_base::readings::{AltimeterSetting, PressureUnit};
use avionics_scales::rolling::Counter;
use glass_instruments::Window;
use sim_glass::{Align, Canvas, Point, Rect, Rgba8, Theme, pt};
use sim3x_standby::{AirView, AltitudeBug};

use crate::faces::bold;

use super::{ALTITUDE, CENTRE, DULL, FOOT, SCREEN, boxed, marks, stacked};

/// Pixels that a foot takes.
const PX_PER_FT: f32 = 1.2;
/// The right end of the figures on the tape.
const FIGURES: f32 = 578.0;
/// The line between the scale and that of the vertical speed.
const LINE: f32 = 595.0;
/// The upper half of the pointer with the window of the tens, and without it.
const POINTER: [[f32; 2]; 6] = [
    [477.0, 0.0],
    [491.0, 10.0],
    [491.0, 28.0],
    [571.0, 28.0],
    [571.0, 49.0],
    [625.0, 49.0],
];
const NO_FIGURES: [[f32; 2]; 4] = [[477.0, 0.0], [491.0, 10.0], [491.0, 28.0], [625.0, 28.0]];
/// What is seen of the tens, and how much of the others.
const TENS: Rect = Rect::new(572.5, 192.0, 51.0, 96.0);
const HIGHER: [f32; 2] = [24.0, 53.0];
/// The step of the lowest wheel, feet, and how many it has.
const STEP_FT: f64 = 20.0;
const STEPS: u8 = 5;
/// The middles of the hundreds, the thousands and the ten thousands, and how high they are.
const WHEELS: [(f32, f32); 3] = [(560.0, 23.0), (537.0, 28.0), (512.0, 28.0)];
/// The box of the selected altitude above the tape, and the small bug in it.
const SELECTED: Rect = Rect::new(ALTITUDE.x, 0.0, ALTITUDE.w, 37.0);
const SMALL_BUG: f32 = 474.0;
/// The bug on the tape: its width, half its height, and how deep it is cut.
const BUG: [f32; 3] = [20.0, 25.0, 9.0];
/// The box of the altimeter setting.
const SETTING: Rect = Rect::new(ALTITUDE.x, FOOT, ALTITUDE.w, SCREEN[1] as f32 - FOOT);

/// The tape, with the bug where the selected altitude is on it. Beyond its ends the bug stands at the
/// end.
pub(super) fn scale(canvas: &mut Canvas<'_>, air: &AirView, bug: Option<&AltitudeBug>) {
    let selected = bug.map(|bug| bug.feet);
    let shown = air.altitude_ft as f32;
    canvas.fill(
        Rect::new(LINE, ALTITUDE.y, 2.0, ALTITUDE.h),
        Theme::with_alpha(Theme::BLACK, 90),
    );
    let reach = CENTRE.y / PX_PER_FT + 20.0;
    canvas.clipped(ALTITUDE, |canvas| {
        let every = marks(20.0, None).between(shown - reach, shown + reach);
        for value in every.into_iter().flatten() {
            let y = CENTRE.y - (value - shown) * PX_PER_FT;
            let is_long = value % 100.0 == 0.0;
            let long = if is_long { 20.0 } else { 12.0 };
            canvas.fill(Rect::new(ALTITUDE.x, y - 1.75, long, 3.5), DULL);
            if is_long {
                let feet = value as i32;
                let is_selected = selected == Some(feet);
                let colour = if is_selected {
                    Theme::CYAN
                } else {
                    Theme::WHITE
                };
                figures(canvas, y, feet, colour);
            }
        }
        if let Some(feet) = selected {
            let y = CENTRE.y - (feet as f32 - shown) * PX_PER_FT;
            let y = y.clamp(SELECTED.bottom(), ALTITUDE.bottom());
            bug_mark(canvas, pt(ALTITUDE.x, y), BUG, Theme::CYAN);
        }
    });
}

/// The sign of a bug on an altitude: its left end at `at`, and cut from the right.
fn bug_mark(canvas: &mut Canvas<'_>, at: Point, [wide, half, cut]: [f32; 3], colour: Rgba8) {
    let corner = |right: f32, down: f32| pt(at.x + right, at.y + down);
    let sign = [
        corner(0.0, -half),
        corner(wide, -half),
        corner(wide, -half * 0.6),
        corner(wide - cut, 0.0),
        corner(wide, half * 0.6),
        corner(wide, half),
        corner(0.0, half),
    ];
    canvas.edged_polygon(&sign, colour, 2.0, Theme::BLACK);
}

/// The box with the selected altitude (sec. 2.1.3), which is yellow when the aircraft has left it, and
/// comes and goes while it flashes (sec. 2.1.3.2).
pub(super) fn selected(canvas: &mut Canvas<'_>, bug: &AltitudeBug) {
    boxed(canvas, SELECTED);
    let colour = if bug.was_left {
        Theme::YELLOW
    } else {
        Theme::CYAN
    };
    let y = SELECTED.centre().y;
    bug_mark(canvas, pt(SMALL_BUG, y), [13.0, 13.0, 6.0], colour);
    if !bug.is_lit {
        return;
    }
    let style = bold(24.0, colour).right();
    canvas.text(pt(608.0, y), style, &bug.feet.to_string());
    let unit = bold(9.0, colour);
    stacked(canvas, pt(616.0, y - 6.0), unit, 12.0, ["F", "T"]);
}

/// An altitude on the tape, its thousands higher than the rest.
fn figures(canvas: &mut Canvas<'_>, y: f32, feet: i32, colour: Rgba8) {
    let sign = if feet < 0 { "-" } else { "" };
    let feet = feet.unsigned_abs();
    let (high, low) = if feet < 1_000 {
        (sign.to_owned(), format!("{feet}"))
    } else {
        (
            format!("{sign}{}", feet / 1_000),
            format!("{:03}", feet % 1_000),
        )
    };
    let runs = [
        (bold(23.0, colour), high.as_str()),
        (bold(19.0, colour), low.as_str()),
    ];
    canvas.runs(pt(FIGURES, y), Align::Right, &runs);
}

/// The black pointer with the rolling figures. An altitude that has more of them than the pointer has
/// room for is dashes.
pub(super) fn pointer(canvas: &mut Canvas<'_>, air: &AirView) {
    let counter = Counter::<3>::of(air.altitude_ft, STEP_FT, STEPS);
    let Some(counter) = counter else {
        super::outlined(canvas, &NO_FIGURES, Theme::BLACK);
        let at = pt(548.0, CENTRE.y);
        return canvas.text(at, bold(28.0, Theme::WHITE), "-----");
    };
    super::outlined(canvas, &POINTER, Theme::BLACK);
    let window = Window {
        part: TENS,
        rest: TENS.centre(),
        pitch: 37.0,
        style: bold(25.0, Theme::WHITE),
    };
    let steps = counter.lowest.map(|(figure, above)| {
        let feet = f64::from(figure) * STEP_FT;
        (format!("{feet:02.0}"), above)
    });
    window.roll(canvas, steps);
    super::fade(canvas, TENS, Theme::BLACK);
    // The sign stands before the first figure.
    let mut needs_sign = air.altitude_ft <= -STEP_FT / 2.0;
    for ((x, size), wheel) in WHEELS.into_iter().zip(counter.higher) {
        let at = pt(x, CENTRE.y);
        let style = bold(size, Theme::WHITE);
        let is_empty = |(figure, above): &(Option<u8>, f64)| figure.is_none() || above.abs() >= 1.0;
        if needs_sign && wheel.iter().all(is_empty) {
            needs_sign = false;
            canvas.text(at, style, "-");
        }
        let window = Window {
            part: Rect::centred(at, HIGHER[0], HIGHER[1]),
            rest: at,
            pitch: 40.0,
            style,
        };
        window.roll(canvas, super::turning(wheel));
    }
}

/// The box with what the altimeter is set to, which this unit takes in inches of mercury: black on
/// cyan while the display sets it (190-02472-02 Rev. 10, sec. 8.17).
pub(super) fn setting(canvas: &mut Canvas<'_>, setting: AltimeterSetting, is_followed: bool) {
    boxed(canvas, SETTING);
    let ink = if is_followed {
        canvas.fill(SETTING.inset(2.0), Theme::CYAN);
        Theme::BLACK
    } else {
        canvas.frame(SETTING.inset(3.5), 3.0, Theme::CYAN);
        Theme::CYAN
    };
    let AltimeterSetting::InchesOfMercury { hundredths } = setting.in_unit(PressureUnit::Inches)
    else {
        return;
    };
    let (y, text) = (
        SETTING.centre().y,
        format!("{}.{:02}", hundredths / 100, hundredths % 100),
    );
    canvas.text(pt(604.0, y), bold(23.4, ink).right(), &text);
    let unit = pt(615.0, y - 6.0);
    stacked(canvas, unit, bold(9.0, ink), 12.0, ["I", "N"]);
}
