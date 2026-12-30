//! Weight and balance: the graph of the envelope, and what each station carries.

mod beside;
mod configuration;

use sim_glass::{Align, ButtonLook, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::{Station, StationKind};
use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::load::{Balance, LoadCommand};

use super::super::super::View;
use super::super::super::act::{Act, Entry, ListId, NumberFor, Popup};
use super::super::super::forms::{self, Row};
use super::super::super::style::{LB_PER_KG, bold, signed};
pub(super) use configuration::draw as configuration;

/// Height of a line about a station, and of what is above and beneath them all.
const LINE: f32 = 22.0;
const AROUND: f32 = 25.0;
/// The most lines of the grid along either side of the graph, and the least room between two
/// of them up it.
const GRID: f64 = 12.0;
const LINES_APART: f32 = 22.0;
/// Room between two figures along the graph.
const FIGURES_APART: f32 = 12.0;
/// How far the lines of the grid reach past the first of those that cross them.
const TAIL: f32 = 9.5;
/// From the middle of the category's name to the right side of the graph.
const NAMED: f32 = 117.0;
/// A window this wide has the stations beside the graph.
const WIDE: f32 = 800.0;
/// The ground of a category within the widest one, the strokes over it, and how far apart
/// they are.
const GROUND: Rgba8 = Rgba8::rgb(28, 46, 22);
const STROKES: Rgba8 = Rgba8::rgb(118, 146, 108);
const STROKES_APART: f32 = 4.0;
/// How far a station is from the sides of its panel, the first of them beneath its top,
/// and the last above its foot, pixels.
const ASIDE: f32 = 11.0;
const DOWN: f32 = 34.0;
const FOOT: f32 = 6.0;

/// The weights as the pilot has set them up.
#[derive(Clone, Copy)]
struct Scale {
    per_lb: f64,
    unit: &'static str,
}

impl Scale {
    fn new(suite: &Suite) -> Self {
        if suite.settings.units.kilograms {
            Self {
                per_lb: 1.0 / LB_PER_KG,
                unit: "kg",
            }
        } else {
            Self {
                per_lb: 1.0,
                unit: "lbs",
            }
        }
    }

    fn weight(self, lb: Option<f64>) -> String {
        let lb = written(lb.map(|lb| lb * self.per_lb), |lb| format!("{lb:.1}"));
        format!("{lb} {}", self.unit)
    }

    /// A moment, in the unit of weight times inches.
    fn moment(self, lb_in: Option<f64>) -> String {
        written(lb_in, |lb_in| format!("{:+.0}", lb_in * self.per_lb))
    }
}

/// `value` as `write` has it, or dashes for one that is not known.
fn written(value: Option<f64>, write: impl Fn(f64) -> String) -> String {
    value.map_or_else(|| "___".to_owned(), write)
}

/// Draws the panel with the graph over that with the stations, or beside it where there is
/// room.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, body: Rect) {
    ui.canvas.fill(body, Theme::BENEATH);
    let wide = body.w > WIDE;
    let area = Rect::new(body.x + 9.0, body.y + 8.0, body.w - 10.0, body.h - 20.0);
    let [upper, lower] = if wide {
        [0, 1].map(|index| area.cell([2, 1], [index, 0], 6.0))
    } else {
        [0, 1].map(|index| area.cell([1, 2], [0, index], 6.0))
    };
    let suite = view.suite;
    let fuel_gal = suite.engine.fuel_remaining();
    let balance = suite.load.balance(&suite.aircraft, fuel_gal);
    let name = if suite.load.by_moment {
        "Weight vs Moment"
    } else {
        "Weight vs CG"
    };
    let name = if wide {
        name.to_owned()
    } else {
        format!("Loading - {name}")
    };
    let inside = ui.window(upper, &name, None);
    told(ui, suite, inside, balance);
    let plot = Rect::new(
        inside.x + 62.0,
        inside.y + 68.0,
        inside.w - 76.5,
        inside.h - 85.5,
    );
    graph(ui, suite, plot, (suite.load.by_moment, balance));
    let name = if wide { "Stations" } else { "Station" };
    ui.window(lower, name, None);
    if wide {
        beside::stations(ui, view, lower, fuel_gal);
    } else {
        stations(ui, view, lower, fuel_gal);
    }
}

/// The empty aircraft, then every station with its arm, its limit and what it carries.
fn stations(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, panel: Rect, fuel_gal: Option<f64>) {
    let suite = view.suite;
    let layout = &suite.aircraft.mass;
    let scale = Scale::new(suite);
    let by_moment = suite.load.by_moment;
    let told = if by_moment { 4_u8 } else { 3 };
    let tall = LINE * f32::from(told) + AROUND;
    // The bar that tells how much is in sight stands beside the frames.
    let area = panel.part(
        [ASIDE, DOWN],
        [panel.w - ASIDE - 5.0, panel.h - DOWN - FOOT],
    );
    let place = (ListId::Popup, area, tall);
    let count = layout.stations.len() + 1;
    forms::list(ui, view.state, place, count, |ui, line, cell| {
        let wide = panel.w - 2.0 * ASIDE;
        let cell = Rect::new(area.x, cell.y + 4.0, wide, cell.h - 8.0);
        ui.canvas.frame(cell, 1.0, Theme::RULE);
        let Some(index) = line.checked_sub(1) else {
            let empty = suite.load.empty_aircraft(layout);
            let mut told = vec![
                "Aircraft Empty".to_owned(),
                format!("Arm {:.2}", empty.arm_in),
            ];
            if by_moment {
                told.push(format!("Moment {}", scale.moment(Some(empty.moment()))));
            }
            told.push(format!("Weight {}", scale.weight(Some(empty.weight_lb))));
            lines(ui, cell, Theme::WHITE, &told);
            return;
        };
        let Some(station) = layout.stations.get(index) else {
            return;
        };
        let Carried {
            lb,
            most,
            held,
            entry,
        } = Carried::at(suite, index, station, fuel_gal);
        let ink = if lb.is_none_or(|lb| station.holds(lb)) {
            Theme::WHITE
        } else {
            Theme::YELLOW
        };
        let mut told = vec![station.name.clone(), format!("Arm {:.2}", station.arm_in)];
        if by_moment {
            let moment = lb.map(|lb| lb * station.arm_in);
            told.push(format!("Moment {}", scale.moment(moment)));
        }
        told.push(format!("Max {most}"));
        lines(ui, cell, ink, &told);
        let middle = pt(cell.right() - 75.0, cell.centre().y);
        let button = Rect::centred(middle, 140.0, cell.h - 2.0);
        // What it carries stays as it is lettered always.
        ui.button(button, &held, ButtonLook::default(), Act::Enter(entry));
    });
}

/// What a station carries, as it is written there.
struct Carried {
    /// What it carries, as far as it is known.
    lb: Option<f64>,
    /// The most it may carry.
    most: String,
    held: String,
    /// What is typed to change it.
    entry: Entry,
}

impl Carried {
    fn at(suite: &Suite, index: usize, station: &Station, fuel_gal: Option<f64>) -> Self {
        let lb = suite.load.weight_at(index, &suite.aircraft, fuel_gal);
        let scale = Scale::new(suite);
        let per_gal = suite.aircraft.fuel_lb_per_gal;
        let fuel = station.kind == StationKind::Fuel;
        let amount = |lb: Option<f64>| {
            if fuel {
                let gal = written(lb.map(|lb| lb / per_gal), |gal| format!("{gal:.1}"));
                format!("{gal} gal")
            } else {
                scale.weight(lb)
            }
        };
        let number = if fuel {
            NumberFor::LoadedFuel
        } else {
            NumberFor::Station(index)
        };
        Self {
            lb,
            most: amount(Some(station.max_lb)),
            // On a button the unit follows without a space.
            held: amount(lb).replace(' ', ""),
            entry: Entry::Number(number),
        }
    }
}

fn lines(ui: &mut Ui<'_, '_, Act>, cell: Rect, ink: Rgba8, told: &[String]) {
    for (row, text) in told.iter().enumerate() {
        let at = pt(cell.x + 5.0, cell.y + 13.3 + LINE * row as f32);
        let style = bold(PageCaps::ROW, ink).left();
        ui.canvas.text_fitted(at, style, cell.w - 180.0, text);
    }
}

/// An axis of the graph: what it spans, and how far apart the lines of its grid are.
#[derive(Clone, Copy)]
struct Axis {
    low: f64,
    high: f64,
    step: f64,
}

impl Axis {
    /// An axis that reaches past all of `values` on both sides, in at most `lines` steps.
    fn over(values: impl Iterator<Item = f64>, lines: f64) -> Self {
        let [low, high] = values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
            [low.min(v), high.max(v)]
        });
        let span = (high - low).max(1e-3);
        let ten = 10_f64.powf((span / lines).log10().floor());
        let past = |part: f64| {
            let step = part * ten;
            Self {
                low: ((low / step).ceil() - 1.0) * step,
                high: ((high / step).floor() + 1.0) * step,
                step,
            }
        };
        let fits = |axis: &Self| (axis.high - axis.low) / axis.step <= lines + 0.5;
        let steps = [1.0, 2.0, 5.0, 10.0, 20.0].map(past);
        steps.into_iter().find(fits).unwrap_or_else(|| past(50.0))
    }

    /// Where the lines of the grid cross it, both ends included.
    fn marks(self) -> impl DoubleEndedIterator<Item = f64> {
        let count = ((self.high - self.low) / self.step).round() as u32;
        (0..=count).map(move |index| self.low + f64::from(index) * self.step)
    }

    fn share(self, value: f64) -> f32 {
        ((value - self.low) / (self.high - self.low)) as f32
    }
}

/// The envelope over arms, or over moments, with the balance in it, if there is one.
fn graph(
    ui: &mut Ui<'_, '_, Act>,
    suite: &Suite,
    plot: Rect,
    (by_moment, balance): (bool, Option<Balance>),
) {
    let scale = Scale::new(suite);
    let layout = &suite.aircraft.mass;
    let across = |balance: Balance| {
        if by_moment {
            balance.moment() * scale.per_lb
        } else {
            balance.arm_in
        }
    };
    let corner = |[arm_in, weight_lb]: [f64; 2]| {
        let corner = Balance { weight_lb, arm_in };
        [across(corner), weight_lb * scale.per_lb]
    };
    let shapes: Vec<Vec<[f64; 2]>> = layout
        .categories
        .iter()
        .map(|category| category.envelope.iter().copied().map(corner).collect())
        .collect();
    let corners: Vec<[f64; 2]> = shapes.iter().flatten().copied().collect();
    let most = corners.iter().map(|[x, _]| *x).fold(0.0, f64::max);
    let figure = ui
        .canvas
        .width(bold(PageCaps::LABEL, Theme::LABEL), &format!("{most:.0}"));
    let fits = f64::from(plot.w / (figure + FIGURES_APART)).floor();
    let xs = Axis::over(corners.iter().map(|[x, _]| *x), fits.clamp(2.0, GRID));
    let lines = f64::from(plot.h / LINES_APART).floor();
    let ys = Axis::over(corners.iter().map(|[_, y]| *y), lines.clamp(2.0, GRID));
    let place = |[x, y]: [f64; 2]| {
        pt(
            plot.x + plot.w * xs.share(x).clamp(0.0, 1.0),
            plot.bottom() - plot.h * ys.share(y).clamp(0.0, 1.0),
        )
    };
    grid(ui, plot, [xs, ys]);
    for (index, shape) in shapes.iter().enumerate() {
        let outline: Vec<Point> = shape.iter().copied().map(place).collect();
        if index > 0 {
            strokes(ui, &outline);
        }
        ui.canvas.outline(&outline, 1.5, Theme::WHITE);
    }
    let Some(balance) = balance else {
        return;
    };
    let ink = if layout.category(balance).is_some() {
        Theme::CYAN
    } else {
        Theme::RED
    };
    if let Some(empty) = by_moment.then(|| without_fuel(suite, balance)).flatten() {
        let at = place([across(empty), empty.weight_lb * scale.per_lb]);
        let mark = [(0.0, -4.0), (4.0, 3.0), (-4.0, 3.0)].map(|(x, y)| pt(at.x + x, at.y + y));
        ui.canvas.polygon(&mark, Theme::WHITE);
    }
    let at = place([across(balance), balance.weight_lb * scale.per_lb]);
    for (radius, colour) in [(6.0, Theme::BLACK), (4.7, ink), (1.4, Theme::BLACK)] {
        ui.canvas.disc(at, radius, colour);
    }
}

/// The weight and where it is over the graph, and the category that holds them.
fn told(ui: &mut Ui<'_, '_, Act>, suite: &Suite, area: Rect, balance: Option<Balance>) {
    let scale = Scale::new(suite);
    let (words, _) = area.split_top(50.0);
    let second = if suite.load.by_moment {
        ("Moment", scale.moment(balance.map(Balance::moment)))
    } else {
        let arm_in = balance.map(|balance| balance.arm_in);
        ("CG", written(arm_in, |arm_in| format!("{arm_in:+.1}")))
    };
    let weight = scale.weight(balance.map(|balance| balance.weight_lb));
    let totals = [("Weight", weight.replace(' ', "")), second];
    for (row, (name, value)) in (0_u8..).zip(totals) {
        let y = words.y + 10.0 + f32::from(row) * 22.0;
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        ui.canvas.text(pt(words.x - 3.0, y), style, name);
        ui.canvas.text(pt(words.x + 77.0, y), style, &value);
    }
    // Of a weight that is not known nobody can say what holds it.
    let Some(balance) = balance else { return };
    let category = suite.aircraft.mass.category(balance);
    let (named, colour) = category.map_or(("Out Of Range", Theme::RED), |category| {
        (category.name.as_str(), Theme::WHITE)
    });
    let at = pt(words.right() - NAMED, words.y + 28.0);
    ui.canvas.text(at, bold(PageCaps::LABEL, colour), named);
}

/// What is left of `balance` once the fuel is burnt, while it is known how much there is.
fn without_fuel(suite: &Suite, balance: Balance) -> Option<Balance> {
    let fuel_gal = suite.engine.fuel_remaining();
    let mut stations = suite.aircraft.mass.stations.iter().enumerate();
    let all = [balance.weight_lb, balance.moment()];
    let [weight_lb, moment] = stations.try_fold(all, |[weight, moment], (index, station)| {
        if station.kind != StationKind::Fuel {
            return Some([weight, moment]);
        }
        let lb = suite.load.weight_at(index, &suite.aircraft, fuel_gal)?;
        Some([weight - lb, moment - lb * station.arm_in])
    })?;
    Some(Balance {
        weight_lb,
        arm_in: moment / weight_lb.max(1.0),
    })
}

/// Fills `outline` with slanting strokes that let the grid be seen.
fn strokes(ui: &mut Ui<'_, '_, Act>, outline: &[Point]) {
    ui.canvas.polygon(outline, GROUND);
    // A stroke is where x - y is the same all along it.
    let along = |at: &Point| at.x - at.y;
    let least = outline.iter().map(along).fold(f32::INFINITY, f32::min);
    let most = outline.iter().map(along).fold(f32::NEG_INFINITY, f32::max);
    let count = ((most - least) / STROKES_APART).max(0.0) as u16;
    for index in 1..=count {
        let sum = least + f32::from(index) * STROKES_APART;
        let next = outline.iter().cycle().skip(1);
        let edges = outline.iter().zip(next);
        let mut ends: Vec<Point> = edges
            .filter(|(a, b)| (along(a) > sum) != (along(b) > sum))
            .map(|(a, b)| {
                let part = (sum - along(a)) / (along(b) - along(a));
                pt(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part)
            })
            .collect();
        ends.sort_by(|a, b| a.x.total_cmp(&b.x));
        let (pairs, _) = ends.as_chunks::<2>();
        for [from, to] in pairs {
            ui.canvas.line(*from, *to, 1.0, STROKES);
        }
    }
}

/// The lines of the grid with their figures. The graph is open at its right side and its foot,
/// where a figure would be cut by the window or run into those beneath.
fn grid(ui: &mut Ui<'_, '_, Act>, plot: Rect, [xs, ys]: [Axis; 2]) {
    let style = bold(PageCaps::LABEL, Theme::LABEL);
    let written = |step: f64, value: f64| {
        let figures = usize::from(step < 1.0);
        signed(format!("{value:.figures$}"))
    };
    for value in xs.marks().rev().skip(1) {
        let x = plot.x + plot.w * xs.share(value);
        let ends = [pt(x, plot.y), pt(x, plot.bottom())];
        ui.canvas.line(ends[0], ends[1], 1.0, Theme::RULE);
        let at = pt(x, plot.bottom() + 16.0);
        ui.canvas.text(at, style, &written(xs.step, value));
    }
    for value in ys.marks().skip(1) {
        let y = plot.bottom() - plot.h * ys.share(value);
        let (left, right) = (pt(plot.x - TAIL, y), pt(plot.right(), y));
        ui.canvas.line(left, right, 1.0, Theme::RULE);
        let value = written(ys.step, value);
        let at = pt(plot.x - TAIL - 10.0, y);
        ui.canvas.runs(at, Align::Right, &[(style, &value)]);
    }
}

/// The menu.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let suite = view.suite;
    let empty = Act::Send(Command::Load(LoadCommand::Empty));
    let sure = Popup::asking("Empty the aircraft?", empty);
    let mut units = suite.settings.units;
    units.kilograms = !units.kilograms;
    let weights = if units.kilograms {
        "Show Kilograms"
    } else {
        "Show Pounds"
    };
    let by_moment = !suite.load.by_moment;
    let graph = if by_moment {
        "Show Weight vs Moment"
    } else {
        "Show Weight vs CG"
    };
    vec![
        Row::Button("Empty Aircraft".to_owned(), Act::Instead(sure)),
        Row::Button(
            weights.to_owned(),
            Act::SendClose(Command::Set(Setting::Units(units))),
        ),
        Row::Button(
            graph.to_owned(),
            Act::SendClose(Command::Load(LoadCommand::ByMoment(by_moment))),
        ),
    ]
}
