//! Labels for the flight-plan pages found by walking the screen.

use sim3x_navigator::{
    CatalogLine, CatalogView, DirectList, DirectView, Head, PlanLine, PlanListView, PlanPageView,
    PreviewOf, ProcedureKind, RowKind, SoughtView, WaypointKind,
};

/// What the rows over several legs are of in this list, if there is one.
fn head(page: &PlanListView) -> Option<&'static str> {
    page.lines.iter().find_map(|line| match line {
        Some(PlanLine::Head(line)) => Some(match line.head {
            Head::Airway { .. } => "list_airway",
            Head::Procedure(..) => "list_procedure",
        }),
        _ => None,
    })
}

/// The name of a page with the flight plan.
pub(super) fn kind_of_plan(page: &PlanPageView) -> String {
    let name = match page {
        PlanPageView::List(page) => match (head(page), page.lines[2]) {
            (Some(name), _) => name,
            (None, Some(PlanLine::Add)) => "list_down",
            (None, _) => "list",
        }
        .to_owned(),
        PlanPageView::Options(page) => match page.kind {
            RowKind::Waypoint(WaypointKind::Airport) => "options_airport",
            RowKind::Waypoint(_) => "options_waypoint",
            RowKind::Hold => "options_hold",
            RowKind::AlongTrack => "options_along",
            RowKind::Leg | RowKind::Airway { .. } | RowKind::Procedure(_) => "options_leg",
        }
        .to_owned(),
        PlanPageView::Menu(_) => "menu".to_owned(),
        PlanPageView::Asks(page) => page.words().to_owned(),
        PlanPageView::Ident(page) => format!(
            "keypad_{}{}{}",
            page.keys.name.len(),
            if page.found.is_some() { "_found" } else { "" },
            if page.has_several { "_several" } else { "" },
        ),
        PlanPageView::Several(_) => "several".to_owned(),
        PlanPageView::Find(page) => kind_of_sought(page),
        PlanPageView::Direct(page) => match page {
            DirectView::Waypoint { chosen: None, .. } => "direct_empty",
            DirectView::Waypoint { .. } => "direct_waypoint",
            DirectView::List(DirectList::Plan(_)) => "direct_of_plan",
            DirectView::List(DirectList::Nearest(_)) => "direct_nearest",
        }
        .to_owned(),
        PlanPageView::Parallel(_) => "parallel".to_owned(),
        PlanPageView::Columns(_) => "columns".to_owned(),
        PlanPageView::Hold(_) => "hold".to_owned(),
        PlanPageView::AirwayOptions(page) if page.is_collapsed => "options_airway_on".to_owned(),
        PlanPageView::AirwayOptions(_) => "options_airway".to_owned(),
        PlanPageView::Airway(page) => match (page.airway, page.exit) {
            (None, _) => "airway_empty",
            (_, None) => "airway_without_exit",
            _ => "airway",
        }
        .to_owned(),
        PlanPageView::AirwayList(page) => match page.of {
            None => "airways",
            Some(_) => "airway_exits",
        }
        .to_owned(),
        PlanPageView::Preview(page) => match page.of {
            PreviewOf::Plan => "preview",
            PreviewOf::Stored(_) => "preview_stored",
            PreviewOf::Waypoint(_) => "preview_waypoint",
            PreviewOf::Airway { .. } => "preview_airway",
            PreviewOf::Hold(..) => "preview_hold",
            PreviewOf::Procedure(_) => match page.procedure.map(|shown| shown.kind) {
                Some(ProcedureKind::Approach) => "preview_approach",
                Some(ProcedureKind::Arrival) => "preview_arrival",
                _ => "preview_departure",
            },
        }
        .to_owned(),
        PlanPageView::Catalog(page) => kind_of_catalog(page),
        PlanPageView::Number(number, _) => format!("number_{}", number.as_str()),
    };
    let signs = name
        .chars()
        .filter(|sign| sign.is_alphanumeric() || "_ ".contains(*sign));
    let name: String = signs.collect();
    format!("plan_{}", name.replace(' ', "_").to_lowercase())
}

/// The same for a page that finds a waypoint without its identifier.
fn kind_of_sought(page: &SoughtView) -> String {
    match page {
        SoughtView::Menu => "find".to_owned(),
        SoughtView::Words(page) => {
            let state = if page.entry.is_changed() {
                "_entered"
            } else {
                ""
            };
            let keys = page.keys.name.len();
            format!("find_by_{}_{keys}{state}", page.label())
        }
        SoughtView::List(page) => format!("find_{:?}", page.source),
    }
}

/// The same for a page with the plans in memory.
fn kind_of_catalog(page: &CatalogView) -> String {
    match page {
        CatalogView::List(page) if page.lines[2] == Some(CatalogLine::Create(true)) => {
            "catalog_down".to_owned()
        }
        CatalogView::List(_) => "catalog".to_owned(),
        CatalogView::Options(_) => "catalog_options".to_owned(),
        CatalogView::Menu(_) => "catalog_menu".to_owned(),
        CatalogView::Asks(question) => format!("catalog_{}", question.words()),
    }
}
