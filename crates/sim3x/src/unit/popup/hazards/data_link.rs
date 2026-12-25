//! What the receiver of the data link says of itself, and how old each of its products is.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, Ui, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::sensed::{ReceiverState, TrafficService, WeatherProduct};

use super::super::super::View;
use super::super::super::act::Act;
use super::super::super::forms;
use super::super::super::style::bold;

/// How far down the page the first line about the receiver stands, and from one to the next.
const ABOUT: [f32; 2] = [64.5, 25.0];
/// The same for the products. The figure of the guide has them 28 pixels apart, and five
/// fewer than are broadcast now: the last must stay on the page.
const PRODUCTS: [f32; 2] = [257.5, 27.6];
/// How far down the line between them is.
const RULE_DOWN: f32 = 241.5;
/// Where the lines begin and end, from the left side and from the right one.
const ABOUT_ENDS: [f32; 2] = [25.0, 20.0];
const PRODUCT_ENDS: [f32; 2] = [36.5, 24.5];
/// Bars of the signal of the ground station, the size of one, and from one to the next.
const BARS: u8 = 4;
const BAR: [f32; 2] = [21.0, 15.0];
const BAR_APART: f32 = 24.0;
/// From the first letter of the title back to the middle of the mast.
const MAST: f32 = 15.0;

/// The products by the names this page has for them, in the order of the alphabet.
const LISTED: [(&str, WeatherProduct); 16] = [
    ("AIRMETs", WeatherProduct::Airmet),
    ("Center WX Advisories", WeatherProduct::CentreAdvisory),
    ("Cloud Tops", WeatherProduct::CloudTops),
    ("Icing", WeatherProduct::Icing),
    ("Lightning", WeatherProduct::Lightning),
    ("METARs", WeatherProduct::Metar),
    ("NEXRAD Radar (CONUS)", WeatherProduct::NationalRadar),
    ("NEXRAD Radar (Regional)", WeatherProduct::RegionalRadar),
    ("NOTAMs", WeatherProduct::Notam),
    ("PIREPs", WeatherProduct::PilotReport),
    ("SIGMETs", WeatherProduct::Sigmet),
    ("TAFs", WeatherProduct::Taf),
    ("Temperatures Aloft", WeatherProduct::Aloft),
    ("TFRs", WeatherProduct::FlightRestriction),
    ("Turbulence", WeatherProduct::Turbulence),
    ("Winds Aloft", WeatherProduct::Aloft),
];

/// Draws it over the whole of `page`.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, page: Rect) {
    let title = "Data Link Information";
    let body = ui.page(page, title, Act::Nothing);
    let half = ui.canvas.width(bold(PageCaps::TITLE, Theme::WHITE), title) / 2.0;
    let band = pt(page.centre().x, (page.y + body.y) / 2.0);
    mast(ui.canvas, pt(band.x - half - MAST, band.y));

    let suite = view.suite;
    let line = |[first, apart]: [f32; 2], [left, right]: [f32; 2], index: usize| {
        let middle = page.y + first + index as f32 * apart;
        let wide = page.w - left - right;
        Rect::new(page.x + left, middle - apart / 2.0, wide, apart)
    };
    let about = |index| line(ABOUT, ABOUT_ENDS, index);
    for (index, (name, value)) in receiver(suite).iter().enumerate() {
        fact(ui, about(index), name, value);
    }
    let pressure = about(3);
    fact(ui, pressure, "Pressure Altitude", "");
    let right = pt(pressure.right(), pressure.centre().y);
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    forms::measured(ui, right, style, (&pressure_altitude(suite), "FT"));
    let signal = about(4);
    fact(ui, signal, "Ground Uplink Signal", "");
    bars(ui.canvas, signal, strongest(suite));
    for (index, (name, value)) in traffic(suite).into_iter().enumerate() {
        fact(ui, about(5 + index), name, value);
    }
    let y = page.y + RULE_DOWN;
    ui.canvas
        .path(&[pt(page.x, y), pt(page.right(), y)], 1.0, forms::GROUP);
    let weather = suite.sensed.weather.as_ref();
    for (index, (name, product)) in LISTED.into_iter().enumerate() {
        let age = weather.and_then(|weather| weather.age_min(product));
        fact(ui, line(PRODUCTS, PRODUCT_ENDS, index), name, &aged(age));
    }
}

/// A name on the left and what it stands at on the right.
fn fact(ui: &mut Ui<'_, '_, Act>, cell: Rect, name: &str, value: &str) {
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let y = cell.centre().y;
    ui.canvas.text(pt(cell.x, y), style.left(), name);
    ui.canvas.text(pt(cell.right(), y), style.right(), value);
}

fn receiver(suite: &Suite) -> [(&'static str, String); 3] {
    let sensed = &suite.sensed;
    let status = match sensed.data_link.state {
        ReceiverState::Operating => "Connected",
        ReceiverState::Standby => "Standby",
        ReceiverState::Unavailable => "Unavailable",
        ReceiverState::Failed => "Not Connected",
    };
    // The navigator tells it where it is. Only where there is none has it an antenna for
    // satellites itself.
    let position = match sensed.navigator.fix {
        Some(_) if suite.aircraft.navigators.external => "Valid (External)",
        Some(_) => "Valid (Internal)",
        None => "Not Valid",
    };
    [
        ("Device", "ADS-B Transponder".to_owned()),
        ("Status", status.to_owned()),
        ("GPS Position", position.to_owned()),
    ]
}

fn pressure_altitude(suite: &Suite) -> String {
    let air = suite.sensed.air;
    air.map_or_else(
        || "_____".to_owned(),
        |air| format!("{:.0}", air.pressure_alt_ft),
    )
}

fn traffic(suite: &Suite) -> [(&'static str, &'static str); 2] {
    let service = suite.sensed.traffic_service();
    let given = |from| {
        if service >= from {
            "Enabled"
        } else {
            "Disabled"
        }
    };
    [
        ("TIS-B Traffic Data", given(TrafficService::Full)),
        ("Air-To-Air Traffic", given(TrafficService::AirToAir)),
    ]
}

/// How many bars the ground station that is heard best fills.
fn strongest(suite: &Suite) -> u8 {
    let link = &suite.sensed.data_link;
    let best = link.stations.iter().map(|station| station.signal);
    let best = best.max_by(f32::total_cmp);
    match best {
        // Something may be heard without the receiver telling from where.
        None => u8::from(link.uplink),
        Some(best) => (best * f32::from(BARS)).ceil().clamp(1.0, 4.0) as u8,
    }
}

fn bars(c: &mut Canvas<'_>, cell: Rect, filled: u8) {
    for bar in 0..BARS {
        let [w, h] = BAR;
        let right = cell.right() - 2.0 - f32::from(BARS - 1 - bar) * BAR_APART;
        let at = Rect::new(right - w, cell.centre().y - h / 2.0, w, h);
        if bar < filled {
            c.fill(at, Theme::GREEN);
        }
        c.frame(at, 1.0, Theme::WHITE);
    }
}

/// An age in hours and minutes, behind the present; dashes where nothing has come.
fn aged(age_min: Option<f64>) -> String {
    age_min.map_or_else(
        || "__:__".to_owned(),
        |age| {
            let minutes = age.max(0.0) as u32;
            format!("-{:02}:{:02}", minutes / 60, minutes % 60)
        },
    )
}

/// A mast with rays round its top, in a sign of 19 by 29 pixels.
fn mast(c: &mut Canvas<'_>, at: Point) {
    let to = |x: f32, y: f32| pt(at.x + x, at.y + y);
    let top = to(0.0, -7.0);
    c.path(&[to(-6.0, 12.0), top, to(6.0, 12.0)], 1.5, Theme::FRAME);
    let braces = [
        [to(-1.6, -1.5), to(3.3, 3.0)],
        [to(3.3, 3.0), to(-4.6, 7.5)],
        [to(-4.6, 7.5), to(6.0, 12.0)],
    ];
    for [from, end] in braces {
        c.line(from, end, 1.0, Theme::FRAME);
    }
    for ray in -3..=3_i8 {
        let angle = f32::from(ray) * std::f32::consts::FRAC_PI_4;
        let [near, far] = [3.0, 9.5].map(|far| polar(top, far, angle));
        c.line(near, far, 1.3, Theme::CYAN);
    }
}
