//! Whatever the autopilot does, its words stay within their parts of the box.

use sim_glass::{CanvasBuffers, Faces};

use sim3x_avionics::suite::afcs::{ArmedDescent, Lateral};

use super::*;

const LATERAL: [Lateral; 10] = [
    Lateral::Roll,
    Lateral::Heading,
    Lateral::Track,
    Lateral::Gps,
    Lateral::Vor,
    Lateral::Localizer,
    Lateral::BackCourse,
    Lateral::Level,
    Lateral::Takeoff,
    Lateral::GoAround,
];
const VERTICAL: [Vertical; 13] = [
    Vertical::Pitch,
    Vertical::SelectedCapture,
    Vertical::ProfileCapture,
    Vertical::Altitude,
    Vertical::VerticalSpeed,
    Vertical::Airspeed,
    Vertical::Glide,
    Vertical::Profile,
    Vertical::Glidepath,
    Vertical::Glideslope,
    Vertical::Level,
    Vertical::Takeoff,
    Vertical::GoAround,
];

/// What the rows of the box beside a page came to.
struct Rows {
    /// The parts of the autopilot, of the lateral and of the vertical modes.
    parts: [Rect; 3],
    /// The size of the letters in each.
    sizes: [f32; 3],
    /// How many words, or numbers with their unit, stand in each.
    words: [usize; 3],
}

/// The box of `afcs` beside a page, whose words must not leave their parts.
fn rows(buffers: &mut CanvasBuffers, afcs: &Afcs) -> Rows {
    let at = Layout::new(Rect::new(0.0, 0.0, 562.0, 684.0));
    let mut told = told(afcs, SpeedUnit::Knots, 0.0);
    let mut parts = [Rect::new(0.0, 0.0, 0.0, 0.0); 3];
    let mut lettered = [(0.0, [0.0; 2]); 3];
    let mut hits = Vec::new();
    buffers
        .scene(|canvas| {
            let ui = &mut Ui::new(canvas, &mut hits, None);
            parts = arranged(ui, &at, false, &mut told);
            lettered = [0, 1, 2].map(|part| fit(ui, parts[part], &told[part]));
        })
        .unwrap();
    let whole = place(&at);
    let within = parts[0].x >= whole.x - 0.1 && parts[2].right() <= whole.right() + 0.1;
    assert!(within, "{parts:?} in {whole:?}");
    for ((part, pieces), (_, [from, to])) in parts.iter().zip(&told).zip(lettered) {
        if !pieces.is_empty() {
            assert!(from >= part.x + EDGE - 0.1, "begins at {from} in {part:?}");
            assert!(to <= part.right() - EDGE + 0.1, "ends at {to} in {part:?}");
        }
    }
    Rows {
        parts,
        sizes: lettered.map(|(size, _)| size),
        words: told.map(|pieces| pieces.len()),
    }
}

impl Rows {
    fn widths(&self) -> [f32; 3] {
        self.parts.map(|part| part.w)
    }
}

/// The parts of the box on pages 308 to 321 of the guide, 262 pixels together.
const FIGURES: [f32; 3] = [36.0, 108.0, 118.0];

/// The autopilot in `lateral` and `vertical` with its longest references.
fn director(lateral: Lateral, vertical: Vertical) -> Afcs {
    let mut afcs = Afcs::default();
    afcs.attitude_valid = true;
    afcs.servos_ready = true;
    afcs.engaged = true;
    afcs.director = true;
    afcs.lateral = lateral;
    afcs.vertical = vertical;
    afcs.reference.altitude_ft = 48_880.0;
    afcs.reference.vs_fpm = -2_000.0;
    afcs.reference.ias_kt = 188.0;
    afcs.flashing.reference_s = 5.0;
    afcs
}

#[test]
fn the_lateral_words_fit() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let courses = LATERAL.into_iter().filter(|mode| mode.navigates());
    for armed in courses.map(Some).chain([None]) {
        for lost in LATERAL {
            // A mode that was lost leaves the wings level.
            let mut afcs = director(Lateral::Roll, Vertical::Pitch);
            afcs.lateral_armed = armed;
            afcs.flashing.lost_lateral = Some((lost, 5.0));
            let [_, size, _] = rows(&mut buffers, &afcs).sizes;
            assert_eq!(size, FlightCaps::VALUE, "{armed:?} {lost:?}");
        }
    }
}

/// Pages 308 to 321: with no more than one mode armed beside the one that flies, the box is
/// as in the figures, and so are its letters.
#[test]
fn the_box_is_as_wide_as_in_the_figures_while_one_mode_is_armed() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    for lateral in LATERAL {
        for vertical in VERTICAL {
            let captures = [Vertical::SelectedCapture, Vertical::ProfileCapture];
            for armed in captures.map(Some).into_iter().chain([None]) {
                let mut afcs = director(lateral, vertical);
                afcs.altitude_armed = armed;
                let rows = rows(&mut buffers, &afcs);
                let what = format!("{lateral:?} {vertical:?} {armed:?}");
                assert_eq!(rows.sizes[2], FlightCaps::VALUE, "{what}");
                // An airspeed and the capture beside it have no figure.
                if rows.words[2] < 3 {
                    assert_eq!(rows.widths(), FIGURES, "{what}");
                }
            }
        }
    }
}

/// Page 314: after a reversion to the pitch the descent and the capture of the altitude are
/// armed again. No figure shows them beside a glidepath that waits as well: the box grows
/// about its middle, and is as before when they are gone.
#[test]
fn the_box_grows_for_modes_that_wait_and_its_letters_stay() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let mut afcs = director(Lateral::Heading, Vertical::Pitch);
    let before = rows(&mut buffers, &afcs);
    assert_eq!(before.widths(), FIGURES);
    afcs.lateral_armed = Some(Lateral::Gps);
    afcs.altitude_armed = Some(Vertical::ProfileCapture);
    afcs.descent_armed = Some(ArmedDescent::InScale);
    afcs.path_armed = Some(Vertical::Glidepath);
    let armed = rows(&mut buffers, &afcs);
    assert_eq!(armed.words, [1, 2, 4]);
    assert_eq!(armed.sizes, [FlightCaps::VALUE; 3]);
    let middle = |rows: &Rows| f32::midpoint(rows.parts[0].x, rows.parts[2].right());
    assert!(armed.widths().iter().sum::<f32>() > 290.0);
    assert!((middle(&armed) - middle(&before)).abs() < 0.1);
    afcs.descent_armed = None;
    afcs.path_armed = None;
    assert_eq!(rows(&mut buffers, &afcs).widths(), FIGURES);
}

#[test]
fn the_vertical_words_fit() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let altitudes = [Vertical::SelectedCapture, Vertical::ProfileCapture];
    let descents = [None, Some(ArmedDescent::InScale)];
    let paths = [None, Some(Vertical::Glidepath), Some(Vertical::Glideslope)];
    let armed = altitudes.into_iter().flat_map(|altitude| {
        descents
            .into_iter()
            .flat_map(move |descent| paths.map(|path| (altitude, descent, path)))
    });
    let armed: Vec<_> = armed.collect();
    for mode in VERTICAL {
        let lost = if mode == Vertical::Pitch {
            &VERTICAL[..]
        } else {
            &[]
        };
        for lost in lost.iter().copied().map(Some).chain([None]) {
            for &(altitude, descent, path) in &armed {
                let mut afcs = director(Lateral::Heading, mode);
                afcs.lateral_armed = Some(Lateral::Localizer);
                // Any mode but a path is lost with the air data, and the altitude with it.
                let guided = |mode: Vertical| mode == Vertical::Profile || mode.is_approach_path();
                let altitude = lost.is_none_or(guided).then_some(altitude);
                // The hold follows either capture (pages 308, 314).
                let captures = altitudes.contains(&mode);
                let hold = |altitude| {
                    if captures {
                        Vertical::Altitude
                    } else {
                        altitude
                    }
                };
                afcs.altitude_armed = altitude.map(hold);
                // What is flown or was just lost is not armed; a descent may be again.
                afcs.descent_armed = descent.filter(|_| mode != Vertical::Profile);
                afcs.path_armed = path.filter(|path| mode != *path && lost != Some(*path));
                afcs.flashing.lost_vertical = lost.map(|mode| (mode, 5.0));
                let rows = rows(&mut buffers, &afcs);
                let size = rows.sizes[2];
                let what = || format!("{lost:?} {mode:?} {altitude:?} {descent:?} {path:?}");
                // Smaller letters are only for the ten seconds after a loss, with a course
                // armed beside the heading.
                if lost.is_none() {
                    assert_eq!(size, FlightCaps::VALUE, "{}", what());
                } else {
                    assert!(size >= FlightCaps::LABEL, "{} in {size}", what());
                }
            }
        }
    }
}
