//! Setting up a descent.

use sim_glass::{PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::command::{Command, VnavCommand};
use sim3x_avionics::suite::fms::PlanLeg;
use sim3x_avionics::suite::vnav::{VnavProfile, route};

use super::super::View;
use super::super::act::{Act, Entry, ListId, NumberFor};
use super::super::fields::enroute;
use super::super::forms::{self, Row};
use super::super::style::{bold, distance};

/// Draws the window.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let inside = ui.window(window, "Vertical Navigation", Some(Act::Nothing));
    let suite = view.suite;
    let points: Vec<_> = route(&suite.fms)
        .iter()
        .filter_map(PlanLeg::ends_at)
        .collect();
    let Some(first) = VnavProfile::first(&suite.fms) else {
        forms::nothing(ui, inside, "No active flight plan");
        return;
    };
    let elevation = points.last().and_then(|last| last.elevation_ft);
    let profile = suite.vnav.profile.clone().unwrap_or(first);
    let waypoints = points
        .iter()
        .map(|p| {
            let changed = VnavProfile {
                waypoint: p.ident.clone(),
                // Only a waypoint of known elevation can be flown above.
                above_waypoint: profile.above_waypoint && p.elevation_ft.is_some(),
                ..profile.clone()
            };
            (p.ident.clone(), set_close(changed))
        })
        .collect();
    let chosen = points.iter().position(|p| p.ident == profile.waypoint);
    let high = chosen.and_then(|at| points.get(at)?.elevation_ft);
    let after = profile.before_nm.is_sign_negative();
    let typed = |name, value: String, what| Row::typed(name, value, Entry::Number(what));
    let by = format!("{}nm", distance(profile.before_nm.abs()));
    let rate = format!("{:.0}fpm", profile.rate_fpm);
    let height = format!("{:.0}ft", profile.altitude_ft);
    let above = usize::from(profile.above_waypoint);
    let rows = [
        Row::choice("Waypoint", chosen.unwrap_or(0), waypoints),
        typed("Profile", rate, NumberFor::VnavRate),
        typed("Altitude", height, NumberFor::VnavAltitude),
        Row::choice("Reference", above, references(&profile, high.is_some())),
        typed("By", by, NumberFor::VnavBefore),
        Row::choice("Before / After", usize::from(after), sides(&profile)),
        messages(view),
    ];
    let (form, foot) = inside.split_bottom(120.0);
    forms::form(ui, view.state, ListId::Popup, form, &rows);
    summary(ui, view, foot, elevation);
}

fn messages(view: &View<'_>) -> Row {
    let on = view.suite.vnav.messages;
    let turn = Act::Send(Command::Vnav(VnavCommand::Messages(!on)));
    Row::switch("VNAV Messages", on, turn)
}

/// The window's menu, while there is a descent of the pilot's own.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let suite = view.suite;
    if suite.vnav.profile.is_none() {
        return Vec::new();
    }
    let row =
        |name: &str, command| Row::Button(name.to_owned(), Act::SendClose(Command::Vnav(command)));
    let mut rows = Vec::new();
    if suite.vnav.path.is_some() {
        rows.push(row("Capture VNAV Profile", VnavCommand::Capture));
    }
    rows.push(row("Cancel VNAV Profile", VnavCommand::Set(None)));
    rows
}

fn set_close(profile: VnavProfile) -> Act {
    Act::SendClose(Command::Vnav(VnavCommand::Set(Some(profile))))
}

/// What the altitude is counted from: above the waypoint only when its elevation is `known`.
fn references(profile: &VnavProfile, known: bool) -> Vec<(String, Act)> {
    let reference = |name: &str, above_waypoint| {
        let changed = VnavProfile {
            above_waypoint,
            ..profile.clone()
        };
        (name.to_owned(), set_close(changed))
    };
    let mut references = vec![reference("MSL", false)];
    if known {
        references.push(reference("Above WPT", true));
    }
    references
}

/// The sides of the waypoint the altitude can be reached on.
fn sides(profile: &VnavProfile) -> Vec<(String, Act)> {
    let side = |name: &str, sign: f64| {
        let changed = VnavProfile {
            before_nm: profile.before_nm.copysign(sign),
            ..profile.clone()
        };
        (name.to_owned(), set_close(changed))
    };
    vec![side("Before", 1.0), side("After", -1.0)]
}

/// Where the descent starts and what it needs.
fn summary(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, elevation_ft: Option<f64>) {
    let Some(path) = view.suite.vnav.path else {
        if let Some(elevation) = elevation_ft {
            let words = format!("Destination elevation {elevation:.0}ft");
            ui.canvas
                .text(area.centre(), bold(PageCaps::LABEL, Theme::LABEL), &words);
        }
        return;
    };
    let begins = path.to_descent_s.filter(|s| *s > 0.0);
    let begins = begins.map_or_else(
        || "Descent under way".to_owned(),
        |s| format!("Descent begins in {}", enroute(s)),
    );
    let lines = [
        format!("Target {:.0}ft MSL", path.target_ft),
        begins,
        format!("Required {:.0}fpm", path.required_fpm),
    ];
    for (index, line) in (0_u8..).zip(lines) {
        let at = pt(area.centre().x, area.y + 28.0 + f32::from(index) * 28.0);
        ui.canvas
            .text(at, bold(PageCaps::ROW, Theme::MAGENTA), &line);
    }
}
