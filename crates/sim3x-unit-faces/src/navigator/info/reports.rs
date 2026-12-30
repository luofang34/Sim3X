//! Airport Info `WX Data` (METAR/TAF) and `NOTAMs` sub-pages.

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{NoticesView, WeatherInfoView};

use super::super::entries::frame;
use super::super::settings::title;
use crate::faces::bold;

const METAR_BOX: Rect = Rect::new(78.0, 34.0, 392.0, 98.0);
const TAF_BOX: Rect = Rect::new(78.0, 144.0, 392.0, 98.0);
const NOTICES_AREA: Rect = Rect::new(78.0, 34.0, 384.0, 206.0);
const NOTICE_H: f32 = 64.0;
const NOTICE_GAP: f32 = 7.0;

/// Draws METAR and TAF report cards for an airport.
pub(super) fn weather(canvas: &mut Canvas<'_>, view: &WeatherInfoView) {
    let heading = format!("{} Weather", view.airport.as_str());
    title(canvas, &heading);
    report_card(
        canvas,
        METAR_BOX,
        "METAR",
        view.weather.metar.as_ref().map(|text| text.as_str()),
        "No METAR Available",
    );
    report_card(
        canvas,
        TAF_BOX,
        "TAF",
        view.weather.forecast.as_ref().map(|text| text.as_str()),
        "No TAF Available",
    );
}

/// Draws scrollable NOTAM cards for an airport.
pub(super) fn notices(canvas: &mut Canvas<'_>, view: &NoticesView) {
    let heading = format!("{} NOTAMs", view.airport.as_str());
    title(canvas, &heading);
    if view.lines.iter().all(Option::is_none) {
        canvas.text(
            NOTICES_AREA.centre(),
            bold(PageCaps::TITLE, Theme::LABEL),
            "No Active NOTAMs",
        );
        return;
    }
    for (idx, line) in view.lines.iter().enumerate() {
        let Some(text) = line else { continue };
        let rect = Rect::new(
            NOTICES_AREA.x,
            NOTICES_AREA.y + idx as f32 * (NOTICE_H + NOTICE_GAP),
            NOTICES_AREA.w,
            NOTICE_H,
        );
        frame(canvas, rect);
        draw_wrapped(canvas, rect, text.as_str(), Theme::WHITE);
    }
}

fn report_card(canvas: &mut Canvas<'_>, rect: Rect, label: &str, body: Option<&str>, empty: &str) {
    frame(canvas, rect);
    canvas.text(
        pt(rect.x + 12.0, rect.y + 18.0),
        bold(PageCaps::LABEL, Theme::CYAN).left(),
        label,
    );
    match body {
        Some(text) if !text.is_empty() => {
            let body_rect = Rect::new(rect.x + 8.0, rect.y + 28.0, rect.w - 16.0, rect.h - 32.0);
            draw_wrapped(canvas, body_rect, text, Theme::WHITE);
        }
        _ => {
            canvas.text(
                pt(rect.centre().x, rect.centre().y + 10.0),
                bold(PageCaps::ROW, Theme::LABEL),
                empty,
            );
        }
    }
}

/// Splits `text` into up to two readable lines fitting inside `rect`.
fn draw_wrapped(canvas: &mut Canvas<'_>, rect: Rect, text: &str, colour: sim_glass::Rgba8) {
    let style = bold(PageCaps::LABEL, colour).left();
    let max_chars = 34_usize;
    if text.len() <= max_chars {
        canvas.text_fitted(
            pt(rect.x + 8.0, rect.centre().y),
            style,
            rect.w - 16.0,
            text,
        );
        return;
    }
    let split = text
        .get(..max_chars)
        .and_then(|head| head.rfind(' '))
        .unwrap_or(max_chars);
    let first = text.get(..split).unwrap_or(text).trim();
    let second = text.get(split..).unwrap_or_default().trim();
    canvas.text_fitted(
        pt(rect.x + 8.0, rect.y + rect.h * 0.34),
        style,
        rect.w - 16.0,
        first,
    );
    canvas.text_fitted(
        pt(rect.x + 8.0, rect.y + rect.h * 0.70),
        style,
        rect.w - 16.0,
        second,
    );
}
