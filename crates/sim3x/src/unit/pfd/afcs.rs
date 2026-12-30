//! The autopilot's status box at the top of the flight instruments: what the autopilot
//! does, the lateral mode with the armed one at its left, the vertical mode with the armed
//! ones at its right.

use sim_glass::{
    Align, FaceId, FlightCaps, GroupId, LayerId, PageCaps, Point, Rect, Rgba8, Text, Theme, Ui, pt,
};

use sim3x_avionics::aircraft::SpeedUnit;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::afcs::{
    AfcsKey, AutopilotStatus, Director, Reference, Shown, Vertical, YawDamperStatus,
};
use sim3x_avionics::suite::mode_words::{lateral_word, vertical_word};

use super::super::act::{Act, Popup};
use super::super::style::{flash, flight};
use super::{Layout, Scene, framed};

#[cfg(test)]
mod tests;

/// Cap heights of a reference and of its unit. A figure keeps them, and its face, however
/// little room there is.
const DIGITS: f32 = FlightCaps::LABEL;
const UNIT: f32 = FlightCaps::FINE;

/// The letters of the words of a row, and the least room between two of them.
#[derive(Debug, Clone, Copy)]
struct Letters {
    face: FaceId,
    cap: f32,
    least_gap: f32,
}

/// The letters of the box, and those for a row that is too long in the ones before. The
/// narrow face comes before letters too low to be read at a glance.
const LETTERS: [Letters; 5] = [
    Letters {
        face: FaceId::Flight,
        cap: FlightCaps::VALUE,
        least_gap: CLOSE,
    },
    Letters {
        face: FaceId::Flight,
        cap: FlightCaps::MARK,
        least_gap: GAP,
    },
    Letters {
        face: FaceId::Flight,
        cap: FlightCaps::LABEL,
        least_gap: GAP,
    },
    Letters {
        face: FaceId::Condensed,
        cap: PageCaps::LABEL,
        least_gap: GAP,
    },
    Letters {
        face: FaceId::Condensed,
        cap: PageCaps::SMALL,
        least_gap: GAP / 2.0,
    },
];
/// Room between two words, and between the words and the ends of their part.
const GAP: f32 = 7.0;
const CLOSE: f32 = 4.5;
const EDGE: f32 = 4.0;
/// Room between the box and the tape at each side.
const BESIDE: f32 = 9.5;
/// Height of the box and the radius of its lower corners.
const TALL: f32 = 31.0;
const CORNER: f32 = 7.0;
/// How much of the view behind it the box takes away at its top and at its foot.
const DARKENS: [f32; 2] = [0.46, 0.76];
/// Where the lateral and the vertical modes begin, as parts of the box: with an autopilot
/// alone on the full screen, and where a yaw damper stands beside it.
const PARTS: [[f32; 2]; 2] = [[0.156, 0.50], [0.25, 0.60]];
/// The parts of the box of an autopilot alone beside a page, as pages 308 to 321 of the guide
/// have it, pixels.
const ALONE: [f32; 3] = [36.0, 108.0, 118.0];
/// Where the active and the armed mode stand in a part that has room for a place of each.
const PLACES: [f32; 2] = [0.25, 0.70];

/// A word of the box, on a plate of its own while it asks for attention.
struct Word<'a> {
    text: &'a str,
    letters: Rgba8,
    plate: Option<Rgba8>,
}

/// What stands in a part of the box.
enum Piece<'a> {
    Word(Word<'a>),
    /// What the vertical mode holds: the way it goes, the number and its unit.
    Held {
        up: Option<bool>,
        value: String,
        unit: &'static str,
    },
}

impl<'a> Word<'a> {
    const fn plain(text: &'a str, letters: Rgba8) -> Self {
        Self {
            text,
            letters,
            plate: None,
        }
    }

    /// Black or white letters on a plate that comes and goes; between, the letters stand in
    /// the plate's colour, so that the word can always be read.
    fn flashing(text: &'a str, letters: Rgba8, plate: Rgba8, now_s: f64) -> Self {
        if flash(now_s) {
            Self {
                text,
                letters,
                plate: Some(plate),
            }
        } else {
            Self::plain(text, plate)
        }
    }
}

/// Draws it: it hangs from the upper edge between the two tapes.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    if !scene.suite.aircraft.has_own_autopilot() {
        return;
    }
    let shown = &scene.suite.afcs.shown();
    let mut told = told(shown, scene.suite.aircraft.speed_unit, scene.now_s);
    let damped = scene.suite.aircraft.autopilot.fitted.yaw_damper;
    let parts = arranged(ui, &scene.at, damped, &mut told);
    let [left, middle, right] = parts;
    let bar = Rect::new(left.x, left.y, right.right() - left.x, left.h);
    ui.canvas.layer(LayerId::Annunciation);
    ground(ui, bar);
    ui.hit(bar, Act::Open(Popup::ModeController));
    if shown.disconnected.is_some() || shown.yaw_undamped.is_some() {
        ui.hit(left, Act::Send(Command::Afcs(AfcsKey::Acknowledge)));
    }
    let is_crossed = AutopilotStatus::from(shown) == AutopilotStatus::NoAutopilot;
    if is_crossed {
        crossed(ui, left.centre());
    }
    if is_crossed || told.iter().any(|pieces| !pieces.is_empty()) {
        for x in [middle.x, right.x] {
            let (top, bottom) = (pt(x, bar.y + 5.0), pt(x, bar.bottom() - 5.0));
            ui.canvas.line(top, bottom, 1.5, Theme::WHITE);
        }
    }
    for (part, pieces) in parts.into_iter().zip(&told) {
        fit(ui, part, pieces);
    }
}

/// Where the box may be.
fn place(at: &Layout) -> Rect {
    let gap = at.between_tapes();
    Rect::new(gap.x + BESIDE, at.area.y, gap.w - 2.0 * BESIDE, TALL)
}

/// What the three parts of the box tell.
fn told(shown: &Shown, unit: SpeedUnit, now_s: f64) -> [Vec<Piece<'static>>; 3] {
    let status = status(shown, now_s);
    match &shown.director {
        Some(director) => [
            status,
            lateral(director, now_s),
            vertical(director, unit, now_s),
        ],
        None => [status, Vec::new(), Vec::new()],
    }
}

/// The parts of the box for what is `told` in them. Where the armed modes have no room
/// beside the airspeed that is held, it gives way to them: it stands above its scale too.
fn arranged(
    ui: &mut Ui<'_, '_, Act>,
    at: &Layout,
    yaw_damper: bool,
    told: &mut [Vec<Piece<'_>>; 3],
) -> [Rect; 3] {
    let widest = place(at);
    let [letters, ..] = LETTERS;
    let mut parts_of = |told: &[Vec<Piece<'_>>; 3]| {
        let needs = told.each_ref().map(|pieces| letters.needs(ui, pieces));
        let parts = if yaw_damper || at.wide {
            parts(widest, yaw_damper)
        } else {
            alone(widest, needs)
        };
        let [.., vertical] = parts;
        let [.., needed] = needs;
        (parts, needed <= vertical.w)
    };
    let (parts, fits) = parts_of(told);
    if fits {
        return parts;
    }
    let [.., vertical] = told;
    vertical.retain(|piece| matches!(piece, Piece::Word(_)));
    parts_of(told).0
}

/// The box itself: only its lower corners are round.
fn ground(ui: &mut Ui<'_, '_, Act>, bar: Rect) {
    let window = Rect::new(bar.x - 1.0, bar.y, bar.w + 2.0, bar.h + 1.0);
    ui.canvas.clipped(window, |canvas| {
        let from_above = Rect::new(bar.x, bar.y - 2.0 * CORNER, bar.w, bar.h + 2.0 * CORNER);
        framed::darkened(canvas, (bar, from_above), CORNER, DARKENS);
        canvas.rounded(from_above, CORNER, None, Some((1.5, Theme::EDGE)));
    });
}

/// The parts beside a page where there is no yaw damper: as wide as in the figures, and wider
/// while the words need it, as far as the box may reach. Then the lateral modes keep just
/// what they need.
fn alone(widest: Rect, needs: [f32; 3]) -> [Rect; 3] {
    let [status, lateral, vertical] = ALONE;
    let [status, lateral, vertical] = [
        status.max(needs[0]),
        lateral.max(needs[1]),
        vertical.max(needs[2]),
    ];
    let lateral = lateral.min(widest.w - status - vertical).max(needs[1]);
    let vertical = vertical.min(widest.w - status - lateral);
    let from = widest.centre().x - (status + lateral + vertical) / 2.0;
    let part = |x: f32, wide: f32| Rect::new(from + x, widest.y, wide, widest.h);
    [
        part(0.0, status),
        part(status, lateral),
        part(status + lateral, vertical),
    ]
}

/// The parts of the autopilot, of the lateral and of the vertical modes.
fn parts(bar: Rect, yaw_damper: bool) -> [Rect; 3] {
    let [full, damped] = PARTS;
    let [lateral, vertical] = if yaw_damper { damped } else { full };
    let part =
        |from: f32, to: f32| Rect::new(bar.x + from * bar.w, bar.y, (to - from) * bar.w, bar.h);
    [
        part(0.0, lateral),
        part(lateral, vertical),
        part(vertical, 1.0),
    ]
}

/// What the autopilot itself does, at the left. Without one there is a cross in its place.
fn status(shown: &Shown, now_s: f64) -> Vec<Piece<'static>> {
    let (white, black) = (Theme::WHITE, Theme::BLACK);
    let autopilot = match AutopilotStatus::from(shown) {
        AutopilotStatus::Testing => Some(Word {
            text: "PFT",
            letters: black,
            plate: Some(white),
        }),
        AutopilotStatus::Failed => Some(Word::flashing("AP", white, Theme::RED, now_s)),
        AutopilotStatus::NoDirector => Some(Word::flashing("AFCS", white, Theme::RED, now_s)),
        AutopilotStatus::Disengaged => Some(Word::flashing("AP", black, Theme::YELLOW, now_s)),
        AutopilotStatus::NoAutopilot => return Vec::new(),
        AutopilotStatus::Engaged => Some(Word::plain("AP", Theme::GREEN)),
        AutopilotStatus::Off => None,
    };
    let yaw_damper = match YawDamperStatus::from(shown) {
        YawDamperStatus::Failed => Some(Word::flashing("YD", white, Theme::RED, now_s)),
        YawDamperStatus::Disengaged => Some(Word::flashing("YD", black, Theme::YELLOW, now_s)),
        YawDamperStatus::Engaged => Some(Word::plain("YD", Theme::GREEN)),
        YawDamperStatus::Off => None,
    };
    let words = [autopilot, yaw_damper].into_iter().flatten();
    words.map(Piece::Word).collect()
}

/// The director works without an autopilot to follow it.
fn crossed(ui: &mut Ui<'_, '_, Act>, at: Point) {
    ui.canvas
        .text(at, flight(FlightCaps::VALUE, Theme::YELLOW), "AP");
    let (half_w, half_h) = (16.0, 10.0);
    for slope in [-1.0, 1.0] {
        ui.canvas.line(
            pt(at.x - half_w, at.y - slope * half_h),
            pt(at.x + half_w, at.y + slope * half_h),
            2.5,
            Theme::RED,
        );
    }
}

/// The lateral modes, the armed one at the left.
fn lateral(director: &Director, now_s: f64) -> Vec<Piece<'static>> {
    let armed = director.lateral_armed;
    let armed = armed.map(|mode| Word::plain(lateral_word(mode), Theme::WHITE));
    let flashing = &director.flashing;
    let lost = flashing.lost_lateral;
    let lost = lost.map(|lost| lost_word(lateral_word(lost.mode), now_s));
    let came_by_itself = flashing.lateral.is_some();
    let active = active(lateral_word(director.lateral), came_by_itself, now_s);
    let words = [armed, lost, Some(active)].into_iter().flatten();
    words.map(Piece::Word).collect()
}

/// The vertical modes, the armed ones at the right.
fn vertical(director: &Director, unit: SpeedUnit, now_s: f64) -> Vec<Piece<'static>> {
    let flashing = &director.flashing;
    let lost = flashing.lost_vertical;
    let lost = lost.map(|lost| lost_word(vertical_word(lost.mode), now_s));
    let came_by_itself = flashing.vertical.is_some();
    let active = active(vertical_word(director.vertical), came_by_itself, now_s);
    let words = [lost, Some(active)].into_iter().flatten();
    let mut pieces: Vec<_> = words.map(Piece::Word).collect();
    let armed = director.vertical_armed;
    let nothing_armed = armed.modes().next().is_none();
    // The vertical speed gives way to what is armed ten seconds after it was changed. The
    // altitude has the place while nothing is armed, and the airspeed always.
    let shown = match director.vertical {
        Vertical::VerticalSpeed => flashing.reference.is_some(),
        Vertical::Altitude => nothing_armed,
        Vertical::Airspeed | Vertical::Glide => true,
        _ => false,
    };
    let held = director.reference.filter(|_| shown);
    pieces.extend(held.and_then(|held| self::held(held, unit)));
    if !shown || director.vertical == Vertical::Airspeed {
        let words = armed.modes().map(vertical_word);
        pieces.extend(words.map(|word| Piece::Word(Word::plain(word, Theme::WHITE))));
    }
    pieces
}

/// What the vertical mode holds. The pitch is not written.
fn held(held: Reference, speed: SpeedUnit) -> Option<Piece<'static>> {
    let (value, unit) = match held {
        Reference::Pitch(_) => return None,
        Reference::VerticalSpeed(fpm) => (format!("{:.0}", fpm.abs()), "FPM"),
        Reference::Airspeed(kt) => (format!("{:.0}", speed.of_kt(kt)), speed.label()),
        Reference::Altitude(ft) => (format!("{ft:.0}"), "FT"),
    };
    let up = match held {
        Reference::VerticalSpeed(fpm) if fpm != 0.0 => Some(fpm > 0.0),
        _ => None,
    };
    Some(Piece::Held { up, value, unit })
}

fn arrow(ui: &mut Ui<'_, '_, Act>, at: Point, up: bool) {
    let toward = if up { -1.0 } else { 1.0 };
    let tip = pt(at.x, at.y + toward * 5.5);
    let neck = at.y + toward * 1.0;
    ui.canvas.line(
        pt(at.x, at.y - toward * 5.5),
        pt(at.x, neck),
        2.0,
        Theme::GREEN,
    );
    let head = [tip, pt(at.x - 3.5, neck), pt(at.x + 3.5, neck)];
    ui.canvas.polygon(&head, Theme::GREEN);
}

/// A mode that flies; its plate flashes after it came by itself.
fn active(label: &str, came_by_itself: bool, now_s: f64) -> Word<'_> {
    if came_by_itself {
        Word::flashing(label, Theme::BLACK, Theme::GREEN, now_s)
    } else {
        Word::plain(label, Theme::GREEN)
    }
}

/// A mode that lost what it followed.
fn lost_word(label: &str, now_s: f64) -> Word<'_> {
    Word::flashing(label, Theme::BLACK, Theme::YELLOW, now_s)
}

/// Letters `pieces` in their part of the box. Two of them have a place each; more, or longer
/// ones, stand side by side about the middle, in smaller or narrower letters where the part
/// is too narrow. Returns the height of the letters and where they begin and end.
fn fit(ui: &mut Ui<'_, '_, Act>, part: Rect, pieces: &[Piece<'_>]) -> (f32, [f32; 2]) {
    let [mut letters, narrower @ ..] = LETTERS;
    let mut row = letters.row(ui, part, pieces);
    for next in narrower {
        let [from, to] = row.1;
        if from >= part.x + EDGE && to <= part.right() - EDGE {
            break;
        }
        letters = next;
        row = letters.row(ui, part, pieces);
    }
    let (starts, ends) = row;
    for (piece, x) in pieces.iter().zip(starts) {
        letters.letter(ui, pt(x, part.centre().y), piece);
    }
    (letters.cap, ends)
}

/// Where words of these `widths`, at least `least_gap` apart, begin, and where the row
/// begins and ends.
fn spread(part: Rect, widths: &[f32], least_gap: f32) -> (Vec<f32>, [f32; 2]) {
    if let [one, other] = widths {
        let [x, other_x] = PLACES.map(|place| part.x + place * part.w);
        let [from, other_from] = [x - one / 2.0, other_x - other / 2.0];
        let end = other_from + other;
        let apart = other_from - (from + one) >= GAP;
        if apart && from >= part.x + EDGE && end <= part.right() - EDGE {
            return (vec![from, other_from], [from, end]);
        }
    }
    let lettered = widths.iter().sum::<f32>();
    let gaps = widths.len().saturating_sub(1) as f32;
    let spare = part.w - 2.0 * EDGE - lettered;
    let gap = (spare / gaps.max(1.0)).min(GAP).max(least_gap);
    let whole = lettered + gap * gaps;
    let from = part.centre().x - whole / 2.0;
    let mut x = from;
    let starts = widths.iter().map(|wide| {
        let start = x;
        x += wide + gap;
        start
    });
    (starts.collect(), [from, from + whole])
}

/// The styles of a reference and of its unit.
fn figures() -> [Text; 2] {
    let digits = flight(DIGITS, Theme::GREEN).of(GroupId::ApTargets);
    [digits, flight(UNIT, Theme::GREEN)]
}

/// Width of the arrow before a vertical speed.
const ARROW_W: f32 = 9.0;

impl Letters {
    /// Where each of `pieces` begins, and where the row of them begins and ends.
    fn row(
        self,
        ui: &mut Ui<'_, '_, Act>,
        part: Rect,
        pieces: &[Piece<'_>],
    ) -> (Vec<f32>, [f32; 2]) {
        let widths = pieces.iter().map(|piece| self.width(ui, piece));
        let widths: Vec<f32> = widths.collect();
        spread(part, &widths, self.least_gap)
    }

    /// How wide a part has to be for the row of `pieces`, in whole pixels.
    fn needs(self, ui: &mut Ui<'_, '_, Act>, pieces: &[Piece<'_>]) -> f32 {
        let lettered = pieces.iter().map(|piece| self.width(ui, piece));
        let lettered: f32 = lettered.sum();
        let gaps = pieces.len().saturating_sub(1) as f32;
        (lettered + GAP * gaps + 2.0 * EDGE).ceil()
    }

    /// How wide `piece` is.
    fn width(self, ui: &mut Ui<'_, '_, Act>, piece: &Piece<'_>) -> f32 {
        match piece {
            Piece::Word(word) => {
                let style = Text::new(self.face, self.cap, word.letters);
                ui.canvas.width(style, word.text)
            }
            Piece::Held { up, value, unit } => {
                let [digits, small] = figures();
                let arrow = if up.is_some() { ARROW_W } else { 0.0 };
                arrow + ui.canvas.width(digits, value) + ui.canvas.width(small, unit)
            }
        }
    }

    /// Letters `piece` from `at` on.
    fn letter(self, ui: &mut Ui<'_, '_, Act>, at: Point, piece: &Piece<'_>) {
        match piece {
            Piece::Word(word) => {
                let style = Text::new(self.face, self.cap, word.letters).left();
                if let Some(plate) = word.plate {
                    let wide = ui.canvas.width(style, word.text);
                    let ground = Rect::new(at.x - 2.5, at.y - 11.5, wide + 5.0, 23.0);
                    ui.canvas.fill(ground, plate);
                }
                ui.canvas.text(at, style, word.text);
            }
            Piece::Held { up, value, unit } => {
                let mut x = at.x;
                if let Some(up) = *up {
                    arrow(ui, pt(x + 3.5, at.y), up);
                    x += ARROW_W;
                }
                let [digits, small] = figures();
                let runs: [(Text, &str); 2] = [(digits, value), (small, unit)];
                ui.canvas.runs(pt(x, at.y), Align::Left, &runs);
            }
        }
    }
}
