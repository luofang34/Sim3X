//! What the course needle follows: its source, its scale, its course, and what stands out
//! of the ordinary.

use sim_glass::{FlightCaps, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::suite::fms::{PlanSource, Steering};
use sim3x_avionics::suite::nav::NavSource;

use super::super::act::{Act, Entry, Popup};
use super::super::planning::Worked;
use super::super::style::outside;
use super::Scene;

/// Colour of the needle of `suite`'s source, and of all that belongs to it.
pub(in crate::unit) fn colour(suite: &Suite) -> Rgba8 {
    if suite.nav.source == NavSource::Gps {
        Theme::MAGENTA
    } else {
        Theme::GREEN
    }
}

/// The course beside the compass: the pilot's own while one is held or a receiver is
/// followed, that of the leg while there is guidance along it.
pub(super) fn course_deg(suite: &Suite) -> Option<f64> {
    match suite.nav.source {
        NavSource::Gps => suite.fms.obs_deg().or(suite.nav.cdi.course()),
        NavSource::Vloc(_) => Some(suite.nav.cdi.course_deg),
    }
}

/// What the course is called, and what touching it does.
pub(super) fn course_button(suite: &Suite) -> (&'static str, Act) {
    if suite.nav.source != NavSource::Gps {
        return ("CRS", Act::Enter(Entry::Course));
    }
    if suite.fms.obs_deg().is_some() {
        return ("OBS", Act::Enter(Entry::Obs(Worked::Active)));
    }
    // While the external navigator steers a course is held at its controls first.
    if suite.fms.leg.is_none() || suite.fms.source == PlanSource::Navigator {
        return ("CRS", Act::Nothing);
    }
    // Holding a course ends the sequence of the plan, so the pilot is asked first.
    let ask = Popup::Confirm {
        question: "Set OBS and hold?".to_owned(),
        act: Box::new(Act::Enter(Entry::Obs(Worked::Active))),
    };
    ("CRS", Act::Open(ask))
}

/// What the needle follows is called.
pub(crate) fn name(suite: &Suite) -> String {
    match suite.nav.source {
        NavSource::Gps => "GPS".to_owned(),
        NavSource::Vloc(receiver) => suite.receiver_name(receiver),
    }
}

/// The words in the four quarters of the compass.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let suite = scene.suite;
    let centre = scene.at.compass;
    let own = colour(suite);
    let (left, right) = (centre.x - 40.0, centre.x + 40.0);
    let (above, beneath, below) = (centre.y - 38.0, centre.y - 16.0, centre.y + 20.0);
    word(ui, left, above, &name(suite), own);
    if suite.nav.source != NavSource::Gps {
        return;
    }
    let internal = suite.fms.source == PlanSource::Internal;
    if let Some((told, colour)) = whose(suite) {
        word(ui, left, beneath, told, colour);
    }
    if suite.fms.is_suspended() {
        word(ui, right, below, "SUSP", Theme::YELLOW);
    } else if suite.fms.obs_deg().is_some() {
        word(ui, right, below, "OBS", Theme::YELLOW);
    }
    let scale = suite.fms.guidance.map(|guidance| guidance.full_scale_nm);
    let visual = if suite.fms.steering == Steering::Reverted {
        Theme::YELLOW
    } else {
        own
    };
    // That it is for flight by sight is told where another navigator is for more than that.
    let sight = if suite.aircraft.navigators.external {
        "VFR"
    } else {
        ""
    };
    match (internal, scale) {
        (true, Some(scale)) => {
            word(ui, right, above, &format!("{scale:.2}NM"), own);
            word(ui, right, beneath, sight, visual);
        }
        (true, None) => word(ui, right, above, sight, visual),
        (false, _) => {
            if scale.is_some() {
                word(ui, right, above, suite.fms.phase_name(), own);
            }
        }
    }
    across(ui, scene);
}

/// What is to be told of the navigator that steers: a position that is lost or that nobody
/// vouches for before all else, then that it is not the external one, then that this one has
/// a message for its crew.
fn whose(suite: &Suite) -> Option<(&'static str, Rgba8)> {
    let fix = match suite.fms.source {
        PlanSource::Navigator => suite.sensed.navigator.fix,
        PlanSource::Internal => suite.sensed.gps,
    };
    if fix.is_none_or(|fix| fix.integrity_lost) {
        return Some(("LOI", Theme::YELLOW));
    }
    match suite.fms.steering {
        Steering::Reverted => Some(("REV", Theme::YELLOW)),
        Steering::Internal => {
            let other = suite.aircraft.navigators.external;
            other.then_some(("INT", Theme::CYAN))
        }
        Steering::External => {
            let unread = suite.fms.navigator.unread;
            unread.then_some(("MSG", Theme::YELLOW))
        }
    }
}

/// How far off the course the aircraft is, once the needle can no longer show it.
fn across(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let cdi = &scene.suite.nav.cdi;
    let off_scale = cdi.right.is_some_and(|right| right.abs() > 1.0);
    let Some(across) = cdi.across_nm.filter(|_| off_scale) else {
        return;
    };
    let at = pt(scene.at.compass.x, scene.at.compass.y + 44.0);
    let text = format!("XTK {:.2} NM", across.abs());
    word(ui, at.x, at.y, &text, Theme::MAGENTA);
}

/// A word on the card itself: it has no plate, so a dark edge keeps it apart from what the
/// card lies on. The unit of a distance is lettered small.
fn word(ui: &mut Ui<'_, '_, Act>, x: f32, y: f32, text: &str, colour: Rgba8) {
    let style = outside(FlightCaps::MARK, colour).left();
    let unit = style.sized(FlightCaps::UNIT);
    let (figure, name) = match text.strip_suffix("NM") {
        Some(figure) => (figure, "NM"),
        None => (text, ""),
    };
    let wide = ui.canvas.width(style, figure);
    let left = x - (wide + ui.canvas.width(unit, name)) / 2.0;
    ui.canvas
        .edged_text(pt(left, y), style, Theme::BLACK, figure);
    if !name.is_empty() {
        // Both stand on one line.
        let y = y + (FlightCaps::MARK - FlightCaps::UNIT) / 2.0;
        ui.canvas
            .edged_text(pt(left + wide, y), unit, Theme::BLACK, name);
    }
}
