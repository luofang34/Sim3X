//! Screen drawing for the Home-page Traffic, Terrain, Weather, and Services pages
//! (190-01004-03 Rev. P, sec. 9, 10, 11 and 13).

use sim_glass::{Canvas, PageCaps, Rect, Rgba8, Theme, pt};
use sim3x_navigator::{
    HazardsView, ServicesPageView, TerrainPageView, TrafficAlertKind, TrafficPageView,
    WeatherPageView, WxCategory,
};

use super::entries::{EDGE, frame};
use super::settings::title;
use crate::faces::bold;

/// Header banner below the page title.
const HEADER: Rect = Rect::new(78.0, 28.0, 392.0, 34.0);
/// Scrollable row area matching the navigator's 3-row list convention.
pub(super) const LIST: Rect = Rect::new(78.0, 68.0, 384.0, 174.0);
const ROW_H: f32 = 54.0;
const ROW_GAP: f32 = 6.0;

/// Draws the active hazard or service page.
pub(super) fn draw(canvas: &mut Canvas<'_>, page: &HazardsView) {
    match page {
        HazardsView::Traffic(view) => traffic(canvas, view),
        HazardsView::Terrain(view) => terrain(canvas, view),
        HazardsView::Weather(view) => weather(canvas, view),
        HazardsView::Services(view) => services(canvas, view),
    }
}

fn row_rect(index: usize) -> Rect {
    Rect::new(
        LIST.x,
        LIST.y + index as f32 * (ROW_H + ROW_GAP),
        LIST.w,
        ROW_H,
    )
}

fn header_bar(canvas: &mut Canvas<'_>, left: &str, right: &str, right_colour: Rgba8) {
    frame(canvas, HEADER);
    let y = HEADER.centre().y;
    canvas.text(
        pt(HEADER.x + 12.0, y),
        bold(PageCaps::LABEL, Theme::WHITE).left(),
        left,
    );
    canvas.text(
        pt(HEADER.right() - 12.0, y),
        bold(PageCaps::LABEL, right_colour).right(),
        right,
    );
}

fn empty_note(canvas: &mut Canvas<'_>, text: &str) {
    canvas.text(LIST.centre(), bold(PageCaps::TITLE, Theme::LABEL), text);
}

fn traffic(canvas: &mut Canvas<'_>, view: &TrafficPageView) {
    title(canvas, "Traffic");
    let link_colour = match view.link {
        sim3x_navigator::TrafficLink::None => Theme::YELLOW,
        sim3x_navigator::TrafficLink::Partial => Theme::CYAN,
        sim3x_navigator::TrafficLink::Full => Theme::GREEN,
    };
    let right = format!("{}  ({} tgts)", view.link.as_str(), view.count);
    header_bar(canvas, "Targets", &right, link_colour);
    if view.rows.iter().all(Option::is_none) {
        let msg = if view.link == sim3x_navigator::TrafficLink::None {
            "No Traffic Source"
        } else {
            "No Traffic"
        };
        empty_note(canvas, msg);
        return;
    }
    for (idx, entry) in view.rows.iter().enumerate() {
        let Some(entry) = entry else { continue };
        let rect = row_rect(idx);
        frame(canvas, rect);
        let y = rect.centre().y;
        let colour = match entry.alert {
            TrafficAlertKind::Normal => Theme::CYAN,
            TrafficAlertKind::Advisory => Theme::YELLOW,
            TrafficAlertKind::Alert => Theme::RED,
        };
        let badge = Rect::new(rect.x + 8.0, rect.y + 11.0, 12.0, 32.0);
        canvas.rounded(badge, 3.0, Some(colour), Some((EDGE, Theme::BLACK)));
        canvas.text(
            pt(rect.x + 28.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            entry.ident.as_str(),
        );
        let pos = match entry.bearing_deg {
            Some(deg) => format!("{deg:03}\u{b0}  {:.1} NM", entry.distance_nm),
            None => format!("{:.1} NM", entry.distance_nm),
        };
        canvas.text(
            pt(rect.x + 206.0, y),
            bold(PageCaps::LABEL, Theme::CYAN),
            &pos,
        );
        let alt = entry
            .relative_ft
            .map_or_else(|| "---".to_owned(), |ft| format!("{ft:+} ft"));
        let alt_right = if entry.climbing.is_some() {
            rect.right() - 28.0
        } else {
            rect.right() - 12.0
        };
        canvas.text(
            pt(alt_right, y),
            bold(PageCaps::LABEL, colour).right(),
            &alt,
        );
        if let Some(climbing) = entry.climbing {
            let ax = rect.right() - 16.0;
            let tri = if climbing {
                [
                    pt(ax, y - 7.0),
                    pt(ax - 5.0, y + 4.0),
                    pt(ax + 5.0, y + 4.0),
                ]
            } else {
                [
                    pt(ax, y + 7.0),
                    pt(ax - 5.0, y - 4.0),
                    pt(ax + 5.0, y - 4.0),
                ]
            };
            canvas.polygon(&tri, colour);
        }
    }
}

fn terrain(canvas: &mut Canvas<'_>, view: &TerrainPageView) {
    title(canvas, "Terrain");
    let agl = view
        .summary
        .above_ground_ft
        .map_or_else(|| "AGL ---".to_owned(), |ft| format!("AGL {ft:.0} ft"));
    let gnd = view
        .summary
        .ground_ft
        .map_or_else(|| "Elev ---".to_owned(), |ft| format!("Elev {ft:.0} ft"));
    let colour = if view.summary.is_failed {
        Theme::RED
    } else if view.summary.alert.is_some() {
        Theme::YELLOW
    } else {
        Theme::GREEN
    };
    header_bar(canvas, &agl, &gnd, colour);
    for (idx, row) in view.rows.iter().enumerate() {
        let Some((name, val)) = row else { continue };
        let rect = row_rect(idx);
        frame(canvas, rect);
        let y = rect.centre().y;
        canvas.text(
            pt(rect.x + 14.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            name.as_str(),
        );
        let shown = match name.as_str() {
            "MSA Around" => view
                .safe_around_ft
                .map_or_else(|| "---".to_owned(), |ft| format!("{ft:.0} ft")),
            "Clearance" => view
                .summary
                .above_ground_ft
                .map_or_else(|| "---".to_owned(), |ft| format!("{ft:.0} ft AGL")),
            _ => val.as_str().to_owned(),
        };
        let val_colour = if view.summary.is_failed && idx == 0 {
            Theme::RED
        } else if view.summary.alert.is_some() && idx == 0 {
            Theme::YELLOW
        } else {
            Theme::CYAN
        };
        canvas.text(
            pt(rect.right() - 14.0, y),
            bold(PageCaps::ROW, val_colour).right(),
            &shown,
        );
    }
}

fn weather(canvas: &mut Canvas<'_>, view: &WeatherPageView) {
    title(canvas, "Weather");
    let [metars, tfrs, sigmets, airmets, lightning] = view.counts;
    let left = format!("METAR {metars}  TFR {tfrs}  LTG {lightning}");
    let right = if !view.is_active {
        "Offline".to_owned()
    } else if view.has_radar {
        format!("RADAR  SIG {sigmets} AIR {airmets}")
    } else {
        format!("SIG {sigmets} AIR {airmets}")
    };
    let colour = if view.is_active {
        Theme::GREEN
    } else {
        Theme::YELLOW
    };
    header_bar(canvas, &left, &right, colour);
    if view.rows.iter().all(Option::is_none) {
        let msg = if view.is_active {
            "No METAR Reports"
        } else {
            "No Weather Link"
        };
        empty_note(canvas, msg);
        return;
    }
    for (idx, entry) in view.rows.iter().enumerate() {
        let Some(entry) = entry else { continue };
        let rect = row_rect(idx);
        frame(canvas, rect);
        let y = rect.centre().y;
        let cat_colour = match entry.category {
            WxCategory::Vfr => Theme::GREEN,
            WxCategory::Mvfr => Rgba8::rgb(72, 136, 240),
            WxCategory::Ifr => Theme::RED,
            WxCategory::Lifr => Theme::MAGENTA,
        };
        canvas.disc(pt(rect.x + 18.0, y), 7.0, cat_colour);
        canvas.text(
            pt(rect.x + 34.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            entry.ident.as_str(),
        );
        canvas.text(
            pt(rect.x + 122.0, y),
            bold(PageCaps::LABEL, cat_colour),
            entry.category.as_str(),
        );
        canvas.text(
            pt(rect.right() - 12.0, y),
            bold(PageCaps::LABEL, Theme::CYAN).right(),
            entry.summary.as_str(),
        );
    }
}

fn services(canvas: &mut Canvas<'_>, view: &ServicesPageView) {
    title(canvas, "Services");
    header_bar(canvas, "Service", "Status", Theme::CYAN);
    for (idx, line) in view.rows.iter().enumerate() {
        let Some(line) = line else { continue };
        let rect = row_rect(idx);
        frame(canvas, rect);
        let y = rect.centre().y;
        canvas.text(
            pt(rect.x + 14.0, y),
            bold(PageCaps::ROW, Theme::WHITE).left(),
            line.name,
        );
        let colour = if line.ok { Theme::GREEN } else { Theme::YELLOW };
        canvas.text(
            pt(rect.right() - 14.0, y),
            bold(PageCaps::ROW, colour).right(),
            line.status,
        );
    }
}
