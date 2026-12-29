//! The pages with the plans in memory (190-01004-03 Rev. P, sec. 4.3.7 and 4.3.8).

use sim_glass::Theme;
use sim3x_navigator::{
    Beside, CatalogKey, CatalogLine, CatalogRow, CatalogTouch, Plan, PlanKey, PlanTouch, RouteKey,
    RowKind, StoredPlan, StoredRoute, Touch, WaypointKind,
};

use super::bench::Bench;
use super::ink;
use super::planning::{planning, press, press_word};
use super::route::{plan_of, text, waypoint};

/// The plans of fig. 4-63, by their ends and their names.
const PLANS: [([(&str, WaypointKind); 2], &str); 5] = {
    use WaypointKind::{Airport, User, Vor};
    [
        ([("KNQX", Airport), ("KBFM", Airport)], "KNQX / KBFM"),
        ([("KNQX", Airport), ("KBFM", Airport)], "KNQX / KBFM 2"),
        ([("KNQX", Airport), ("KFLL", Airport)], "KNQX / KFLL"),
        ([("KSEA", Airport), ("GEG", Vor)], "KSEA / GEG"),
        (
            [("CAMP42", User), ("KTTD -9999", Airport)],
            "CAMP42 / KTTD-9999 99",
        ),
    ]
};

/// Those from the one at `from` on.
pub(super) fn catalog(from: usize) -> sim3x_navigator::Catalog {
    let mut rows = PLANS.iter().zip(1_u32..).skip(from).map(|(plan, number)| {
        let (ends, name) = plan;
        CatalogRow {
            plan: StoredPlan {
                number,
                name: text(name),
            },
            ends: ends.map(|(ident, kind)| Some(waypoint(ident, kind))),
            can_invert: number != 4,
        }
    });
    sim3x_navigator::Catalog {
        used: PLANS.len(),
        from,
        rows: std::array::from_fn(|_| rows.next()),
        newest: Some(1),
        can_store: true,
        next: 6,
        listed: None,
    }
}

/// The list of one of them, which leads over one more point.
pub(super) fn route(number: u32) -> Option<StoredRoute> {
    let nth = usize::try_from(number).unwrap() - 1;
    let ([(from, begins), (to, ends)], name) = PLANS.get(nth)?;
    let point = |ident, kind| (ident, "", RowKind::Waypoint(kind));
    let between = point("CRG", WaypointKind::Vor);
    let legs = [point(*from, *begins), between, point(*to, *ends)];
    Some(StoredRoute {
        number,
        name: text(name),
        plan: Plan {
            active: None,
            airport: None,
            beside: Beside::Impossible,
            descent: None,
            ..plan_of(&legs, 0)
        },
    })
}

/// The list, moved down so many times.
fn listed(down: usize) -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    press_word(&mut bench, "Catalog", PlanTouch::Key(PlanKey::Catalog));
    for _ in 0..down {
        press(&mut bench, Touch::Down);
    }
    bench
}

pub(super) fn shots() -> Vec<(String, Bench)> {
    let mut stored = planning();
    press(&mut stored, Touch::Plan(PlanTouch::Menu));
    press(&mut stored, Touch::Plan(PlanTouch::Key(PlanKey::Store)));
    let shots = [("end", listed(3)), ("stored", stored)];
    let shots = shots.map(|(name, bench)| (format!("plan_catalog_{name}"), bench));
    shots.into_iter().collect()
}

/// Fig. 4-56 and 4-63.
#[test]
fn a_plan_stands_with_its_ends_and_its_name_on_its_key() {
    let mut bench = listed(0);
    let page = ink(&bench);
    for word in ["Flight Plan Catalog", "Departure", "Destination"] {
        assert!(page.says(word), "{word}");
    }
    assert!(page.says("Used: 5  Empty: 94"));
    let name = page.word("KNQX / KBFM 2").over;
    let ident = page.word("KFLL").over;
    assert!(ident.x > 270.0 && name.x < 120.0 && name.bottom() < ident.bottom());
    let plan = |line| PlanTouch::Catalog(CatalogTouch::Plan(line));
    press_word(&mut bench, "KNQX / KBFM 2", plan(1));
    let page = ink(&bench);
    assert!(page.says("KNQX / KBFM 2 - Route Options"));
    press(&mut bench, Touch::Back);
    press_word(&mut bench, "KFLL", plan(2));
    assert!(ink(&bench).says("KNQX / KFLL - Route Options"));
    // The key for one more stands behind the last.
    let mut bench = listed(3);
    assert!(ink(&bench).says(CatalogLine::CREATE));
    press_word(&mut bench, "GEG", plan(0));
    let page = ink(&bench);
    let named = page.words.iter().filter(|word| word.text == "Activate");
    let colours: Vec<_> = named.map(|word| word.colour).collect();
    assert_eq!(colours.len(), 2, "as it is, and turned round");
    assert_eq!(colours[0], Theme::WHITE);
    assert_ne!(colours[1], Theme::WHITE, "this one is flown one way only");
}

/// Fig. 4-58, 4-62, 4-65 and 4-68.
#[test]
fn what_is_asked_names_the_plan_that_it_is_about() {
    let route = |key| PlanTouch::Catalog(CatalogTouch::Route(key));
    let plan = PlanTouch::Catalog(CatalogTouch::Plan(1));
    for (key, words) in [
        (RouteKey::Copy, "Copy Flight Plan"),
        (RouteKey::Delete, "Delete Flight Plan"),
    ] {
        let mut bench = listed(0);
        press(&mut bench, Touch::Plan(plan));
        press_word(&mut bench, key.as_str(), route(key));
        let page = ink(&bench);
        assert!(page.says(words) && page.says("KNQX / KBFM 2?"), "{key:?}");
        press_word(&mut bench, "OK", PlanTouch::Catalog(CatalogTouch::Accept));
        assert!(ink(&bench).says("Departure"), "{key:?}");
    }
    let mut bench = listed(0);
    press(&mut bench, Touch::Plan(plan));
    press(&mut bench, Touch::Plan(route(RouteKey::Activate)));
    assert!(ink(&bench).says("Replace current active route?"));
    let mut bench = listed(0);
    press_word(&mut bench, "Menu", PlanTouch::Menu);
    assert!(ink(&bench).says("Flight Plan Catalog Menu"));
    let all = CatalogTouch::Key(CatalogKey::DeleteAll);
    press_word(&mut bench, "All", PlanTouch::Catalog(all));
    assert!(ink(&bench).says("Delete all flight plans?"));
}
