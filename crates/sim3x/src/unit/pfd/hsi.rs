//! The horizontal situation indicator.

use sim_glass::{FlightCaps, GroupId, LayerId, Point, Rect, Rgba8, Theme, Ui, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{wrap_180, wrap_360};
use sim3x_avionics::suite::afcs::Lateral;

use super::super::act::{Act, Entry, Popup};
use super::super::style::{PLATE, PLATE_EDGE, compass, flight};
use super::airspeed::crossed;
use super::{Scene, framed, needles, plates, source, steering};

/// Radius of the compass card.
pub(super) const RADIUS: f32 = 134.5;
/// The marks of the card and the ring round the needle, duller than what they are read by.
pub(super) const MARKS: Rgba8 = Rgba8::rgb(192, 192, 192);
/// What the card and the sector over it darken the view with.
pub(super) const GROUND: Rgba8 = Rgba8::rgba(0, 0, 0, 104);
/// Half of the sector over the card in which the turn rate is read.
const TREND_DEG: f32 = 24.5;
/// Seconds ahead the turn-rate trend shows.
const TREND_S: f64 = 6.0;

/// The compass card and what turns with it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Card {
    pub(super) centre: Point,
    pub(super) up_deg: f64,
}

impl Card {
    /// Where the magnetic direction `deg` lies on a circle of `radius`.
    pub(super) fn at(&self, deg: f64, radius: f32) -> Point {
        polar(self.centre, radius, self.angle(deg))
    }

    /// The angle of `deg`, radians clockwise from straight up.
    pub(super) fn angle(&self, deg: f64) -> f32 {
        (wrap_180(deg - self.up_deg) as f32).to_radians()
    }
}

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let centre = scene.at.compass;
    let suite = scene.suite;
    ui.canvas.layer(LayerId::Tapes);
    ui.canvas.disc(centre, RADIUS, GROUND);
    // Without a heading the card is turned by the ground track. Without either it says
    // nothing about directions.
    let up_deg = heading(suite).or(moving_along(suite));
    let card = Card {
        centre,
        up_deg: up_deg.unwrap_or(0.0),
    };
    ui.hit(
        Rect::centred(centre, RADIUS * 1.6, RADIUS * 1.6),
        Act::Open(Popup::PfdOptions),
    );
    ticks(ui, &card);
    lubber_marks(ui, centre);
    if up_deg.is_none() {
        source::draw(ui, scene);
        aircraft(ui, centre);
        return;
    }
    letters(ui, &card);
    needles::bearings(ui, scene, &card);
    source::draw(ui, scene);
    track(ui, scene, &card);
    needles::preview(ui, scene, &card);
    needles::course(ui, scene, &card);
    turn_rate(ui, scene);
    bug(ui, scene, &card);
    turned_by_track(ui, scene);
    aircraft(ui, centre);
}

/// A mark with square ends, `along` the radius that points at `angle`.
pub(super) fn mark(
    ui: &mut Ui<'_, '_, Act>,
    centre: Point,
    angle: f32,
    along: [f32; 2],
    wide: f32,
    colour: Rgba8,
) {
    let [inner, outer] = along.map(|radius| polar(centre, radius, angle));
    let (dx, dy) = (angle.cos() * wide / 2.0, angle.sin() * wide / 2.0);
    let corners = [
        pt(inner.x - dx, inner.y - dy),
        pt(outer.x - dx, outer.y - dy),
        pt(outer.x + dx, outer.y + dy),
        pt(inner.x + dx, inner.y + dy),
    ];
    ui.canvas.polygon(&corners, colour);
}

/// The longer a mark, the rounder the direction it stands at.
fn ticks(ui: &mut Ui<'_, '_, Act>, card: &Card) {
    let outer = RADIUS - 3.0;
    for tick in 0..72_u8 {
        let long = match (tick % 6, tick % 2) {
            (0, _) => 21.5,
            (_, 0) => 12.0,
            _ => 5.0,
        };
        let deg = f64::from(tick) * 5.0;
        let along = [outer - long, outer];
        mark(ui, card.centre, card.angle(deg), along, 3.0, MARKS);
    }
}

fn letters(ui: &mut Ui<'_, '_, Act>, card: &Card) {
    let labels = [
        "N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33",
    ];
    for (index, label) in (0_u8..).zip(labels) {
        let deg = f64::from(index) * 30.0;
        ui.canvas.text(
            card.at(deg, RADIUS - 38.5),
            flight(FlightCaps::TAPE, Theme::WHITE).of(GroupId::Heading),
            label,
        );
    }
}

/// Marks on the glass each forty-five degrees round the card, but for the top, where the
/// heading is read, and the foot.
fn lubber_marks(ui: &mut Ui<'_, '_, Act>, centre: Point) {
    for step in [1.0_f32, 2.0, 3.0, 5.0, 6.0, 7.0] {
        let angle = step * std::f32::consts::FRAC_PI_4;
        let along = [RADIUS + 8.0, RADIUS + 21.5];
        mark(ui, centre, angle, along, 3.0, Theme::WHITE);
    }
}

/// The heading in six seconds at the present turn rate, on a sector over the card with marks
/// at half and at standard rate.
fn turn_rate(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let centre = scene.at.compass;
    let steps = 8_u8;
    let step = |step: u8| (2.0 * f32::from(step) / f32::from(steps) - 1.0) * TREND_DEG;
    let side = |radius: f32| {
        let angles = (0..=steps).map(move |at| step(at).to_radians());
        angles.map(move |angle| polar(centre, radius, angle))
    };
    let sector: Vec<_> = side(RADIUS + 20.0).chain(side(RADIUS).rev()).collect();
    ui.canvas.polygon(&sector, GROUND);
    // Nine and eighteen degrees in six seconds.
    for deg in [-18.0_f32, -9.0, 9.0, 18.0] {
        let along = [RADIUS + 3.0, RADIUS + 14.5];
        mark(ui, centre, deg.to_radians(), along, 2.0, MARKS);
    }
    let Some(attitude) = scene.suite.sensed.attitude else {
        return;
    };
    let ahead = attitude.turn_rate_dps * TREND_S;
    if ahead.abs() < 0.6 {
        return;
    }
    let shown = ahead.clamp(-24.0, 24.0) as f32;
    let sweep = shown.to_radians();
    ui.canvas
        .arc(centre, RADIUS, [0.0, sweep], 7.5, Theme::MAGENTA);
    if attitude.turn_rate_dps.abs() > 4.0 {
        let tip = polar(centre, RADIUS, sweep + shown.signum() * 0.07);
        let head = [
            tip,
            polar(centre, RADIUS + 9.0, sweep),
            polar(centre, RADIUS - 9.0, sweep),
        ];
        ui.canvas.polygon(&head, Theme::MAGENTA);
    }
}

/// The selected heading, or the selected track when that is what the director flies. The
/// pointer of the heading fits into its notch when the two are the same.
fn bug(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, card: &Card) {
    let angle = card.angle(scene.suite.selections.heading_deg);
    ui.canvas.placed(card.centre, angle, |c| {
        steering::bug(c, pt(0.0, -RADIUS), scene.suite.selections.gps_steering);
    });
}

fn heading(suite: &Suite) -> Option<f64> {
    suite.sensed.attitude?.heading_deg
}

/// The ground track. One who hardly moves has none.
fn moving_along(suite: &Suite) -> Option<f64> {
    let moving = suite.sensed.gps?.ground_speed_kt > 5.0;
    suite.flight.track_deg.filter(|_| moving)
}

/// The ground track: a dashed line out to a small triangle at the edge of the card. When it
/// turns the card for want of a heading, all of it is magenta, so that nobody takes the card
/// for one that shows the heading.
fn track(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, card: &Card) {
    let Some(track) = moving_along(scene.suite) else {
        return;
    };
    let alone = heading(scene.suite).is_none();
    let dash = if alone { Theme::MAGENTA } else { Theme::WHITE };
    ui.canvas.placed(card.centre, card.angle(track), |c| {
        c.line(pt(0.0, -19.0), pt(0.0, -RADIUS), 4.5, Theme::BLACK);
        for step in 0..12_u8 {
            let y = -21.75 - 9.5 * f32::from(step);
            c.line(pt(0.0, y), pt(0.0, y - 4.5), 1.8, dash);
        }
        let tip = [
            pt(0.0, -RADIUS - 0.5),
            pt(-7.8, -RADIUS - 9.0),
            pt(7.8, -RADIUS - 9.0),
        ];
        c.edged_polygon(&tip, Theme::MAGENTA, 1.0, Theme::BLACK);
    });
}

/// The figure of a track that turns the card. It has a plate, since the needle beneath it
/// is as magenta as it is.
fn turned_by_track(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let track = moving_along(scene.suite).filter(|_| heading(scene.suite).is_none());
    if let Some(track) = track {
        let text = format!("TRK {}°", compass(track));
        let at = pt(scene.at.compass.x, scene.at.compass.y - 66.0);
        let style = flight(FlightCaps::MARK, Theme::MAGENTA);
        let wide = ui.canvas.width(style, &text) + 8.0;
        let plate = Rect::centred(at, wide, FlightCaps::MARK + 6.0);
        // The needle has the same colour and may lie behind it.
        ui.canvas.rounded(plate, 3.0, Some(Theme::BLACK), None);
        ui.canvas.text(at, style, &text);
    }
}

fn aircraft(ui: &mut Ui<'_, '_, Act>, at: Point) {
    ui.canvas.layer(LayerId::Guidance);
    let half = [
        (2.0, -18.2),
        (3.1, -15.2),
        (3.1, -7.6),
        (17.8, -2.2),
        (17.8, 2.2),
        (3.1, 2.2),
        (3.1, 11.0),
        (7.8, 16.2),
        (7.8, 18.8),
    ];
    let right = half.iter().map(|(x, y)| pt(at.x + x, at.y + y));
    let left = half.iter().rev().map(|(x, y)| pt(at.x - x, at.y + y));
    let nose = pt(at.x, at.y - 19.3);
    let outline: Vec<_> = std::iter::once(nose).chain(right).chain(left).collect();
    ui.canvas.polygon(&outline, Theme::WHITE);
    ui.canvas.layer(LayerId::Tapes);
}

/// The heading over the lubber line, and the selections beside it. They stay when the
/// accelerometer takes the compass's place.
pub(super) fn readout(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    let centre = scene.at.compass;
    let suite = scene.suite;
    heading_box(ui, scene);
    let tracking = suite.afcs.director && suite.afcs.lateral == Lateral::Track;
    let y = centre.y - RADIUS - 31.5;
    let name = if tracking { "TRK" } else { "HDG" };
    let selected = format!("{}°", compass(suite.selections.heading_deg));
    let plate = Rect::new(centre.x - 156.5, y, 87.0, 30.0);
    let act = Act::Enter(Entry::Heading);
    selection(ui, plate, name, Some(&selected), Theme::CYAN, act);
    let course = source::course_deg(suite);
    let course = course.map(|deg| format!("{}°", compass(wrap_360(deg))));
    let plate = Rect::new(centre.x + 70.0, y, 87.0, 30.0);
    let (name, act) = source::course_button(suite);
    let colour = source::colour(suite);
    selection(ui, plate, name, course.as_deref(), colour, act);
}

/// The heading, or the cross that says there is none.
fn heading_box(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    ui.canvas.layer(LayerId::Annunciation);
    let (x, foot) = (scene.at.compass.x, scene.at.compass.y - RADIUS - 11.0);
    // The digits stand over the mark, so the degree sign makes the box broader on its side.
    let plate = Rect::new(x - 27.0, foot - 30.5, 62.0, 30.5);
    ui.canvas
        .rounded(plate, 4.0, Some(Theme::BLACK), Some((1.0, PLATE_EDGE)));
    let pointer = [
        pt(x - 8.5, foot - 0.5),
        pt(x, foot + 10.0),
        pt(x + 8.5, foot - 0.5),
    ];
    ui.canvas.polygon(&pointer, Theme::BLACK);
    ui.canvas.path(&pointer, 1.8, Theme::WHITE);
    let attitude = scene.suite.sensed.attitude;
    let Some(heading) = heading(scene.suite) else {
        return crossed(ui, plate, ("HDG", FlightCaps::TAPE));
    };
    let doubtful = attitude.is_some_and(|attitude| attitude.heading_doubtful);
    let colour = if doubtful {
        Theme::YELLOW
    } else {
        Theme::WHITE
    };
    let text = format!("{}°", compass(heading));
    let style = flight(FlightCaps::TAPE, colour).of(GroupId::Heading).left();
    let digits = ui.canvas.width(style, "000");
    let at = pt(x - digits / 2.0, plate.centre().y + 0.5);
    ui.canvas.text(at, style, &text);
    if doubtful {
        // The supplement names the caution and shows no place for it; here it stands before
        // the figure it is about.
        let before = Rect::centred(pt(plate.x - 21.0, plate.centre().y), 36.0, 18.0);
        plates::plate(ui, before, [Theme::YELLOW, Theme::BLACK], "HDG", 0.0);
    }
}

/// A selected value. Its plate has a frame while a finger can set it.
fn selection(
    ui: &mut Ui<'_, '_, Act>,
    plate: Rect,
    name: &str,
    value: Option<&str>,
    colour: Rgba8,
    act: Act,
) {
    if act == Act::Nothing {
        ui.canvas.rounded(plate, framed::CORNER, Some(PLATE), None);
    } else {
        framed::plate(ui.canvas, plate);
    }
    let y = plate.centre().y;
    let label = flight(FlightCaps::LABEL, Theme::WHITE).left();
    ui.canvas.text(pt(plate.x + 4.5, y), label, name);
    let style = flight(FlightCaps::VALUE, colour).right();
    let at = pt(plate.right() - 2.5, y);
    match value {
        Some(value) => ui.canvas.text(at, style.of(GroupId::Selections), value),
        None => ui.canvas.text(at, style, "___°"),
    }
    ui.hit(plate, act);
}
