//! Whatever the autopilot does, its words stay within their parts of the box.

use core::time::Duration;

use sim_glass::{CanvasBuffers, Faces};

use sim3x_avionics::suite::afcs::{Lateral, Lost};

use super::*;

const LATERAL: [Lateral; 11] = [
    Lateral::Roll,
    Lateral::Heading,
    Lateral::Track,
    Lateral::Gps,
    Lateral::Vor,
    Lateral::VorApproach,
    Lateral::Localizer,
    Lateral::BackCourse,
    Lateral::Level,
    Lateral::Takeoff,
    Lateral::GoAround,
];
const VERTICAL: [Vertical; 13] = Vertical::ALL;

/// What the rows of the box beside a page came to.
struct Rows {
    /// The parts of the autopilot, of the lateral and of the vertical modes.
    parts: [Rect; 3],
    /// The size of the letters in each.
    sizes: [f32; 3],
    /// How many words, or numbers with their unit, stand in each.
    words: [usize; 3],
}

/// The box of `director` beside a page, whose words must not leave their parts.
fn rows(buffers: &mut CanvasBuffers, director: Director) -> Rows {
    let at = Layout::new(Rect::new(0.0, 0.0, 562.0, 684.0));
    let mut shown = Shown {
        director: Some(director),
        has_attitude: true,
        is_engaged: true,
        ..Shown::default()
    };
    shown.servos.are_ready = true;
    let mut told = told(&shown, SpeedUnit::Knots, 0.0);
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

/// The director in `lateral` and `vertical` with its longest references.
fn director(lateral: Lateral, vertical: Vertical) -> Director {
    let mut director = Director {
        lateral,
        vertical,
        ..Director::default()
    };
    director.reference = match vertical {
        Vertical::Altitude => Some(Reference::Altitude(48_880.0)),
        Vertical::VerticalSpeed => Some(Reference::VerticalSpeed(-2_000.0)),
        Vertical::Airspeed | Vertical::Glide => Some(Reference::Airspeed(188.0)),
        _ => None,
    };
    director.flashing.reference = Some(LOST_SINCE);
    director
}

/// How long ago a mode has lost what it followed: it still flashes.
const LOST_SINCE: Duration = Duration::from_secs(5);

const fn lost<M>(mode: M) -> Lost<M> {
    Lost {
        mode,
        since: LOST_SINCE,
    }
}

#[test]
fn the_lateral_words_fit() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let courses = LATERAL.into_iter().filter(|mode| mode.navigates());
    for armed in courses.map(Some).chain([None]) {
        for lost in LATERAL {
            // A mode that was lost leaves the wings level.
            let mut director = director(Lateral::Roll, Vertical::Pitch);
            director.lateral_armed = armed;
            director.flashing.lost_lateral = Some(self::lost(lost));
            let [_, size, _] = rows(&mut buffers, director).sizes;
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
            let captures = [Vertical::SelectedCapture, Vertical::DescentCapture];
            for armed in captures.map(Some).into_iter().chain([None]) {
                let mut director = director(lateral, vertical);
                director.vertical_armed.altitude = armed;
                let rows = rows(&mut buffers, director);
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
    let mut director = director(Lateral::Heading, Vertical::Pitch);
    let before = rows(&mut buffers, director);
    assert_eq!(before.widths(), FIGURES);
    director.lateral_armed = Some(Lateral::Gps);
    director.vertical_armed.altitude = Some(Vertical::DescentCapture);
    director.vertical_armed.descent = true;
    director.vertical_armed.path = Some(Vertical::Glidepath);
    let armed = rows(&mut buffers, director);
    assert_eq!(armed.words, [1, 2, 4]);
    assert_eq!(armed.sizes, [FlightCaps::VALUE; 3]);
    let middle = |rows: &Rows| f32::midpoint(rows.parts[0].x, rows.parts[2].right());
    assert!(armed.widths().iter().sum::<f32>() > 290.0);
    assert!((middle(&armed) - middle(&before)).abs() < 0.1);
    director.vertical_armed.descent = false;
    director.vertical_armed.path = None;
    assert_eq!(rows(&mut buffers, director).widths(), FIGURES);
}

#[test]
fn the_vertical_words_fit() {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let altitudes = [Vertical::SelectedCapture, Vertical::DescentCapture];
    let descents = [false, true];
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
                let mut director = director(Lateral::Heading, mode);
                director.lateral_armed = Some(Lateral::Localizer);
                // Any mode but a path is lost with the air data, and the altitude with it.
                let guided = |mode: Vertical| {
                    matches!(
                        mode,
                        Vertical::Descent | Vertical::Glidepath | Vertical::Glideslope
                    )
                };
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
                director.vertical_armed.altitude = altitude.map(hold);
                // What is flown or was just lost is not armed; a descent may be again.
                director.vertical_armed.descent = descent && mode != Vertical::Descent;
                director.vertical_armed.path =
                    path.filter(|path| mode != *path && lost != Some(*path));
                director.flashing.lost_vertical = lost.map(self::lost);
                let rows = rows(&mut buffers, director);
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
