//! The final paths of a whole cycle.

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::Flier;
use sim3x_avionics::navdata::{PathPoint, ProcedureHead, RunwayEnd};
use sim3x_avionics::suite::fms::{CourseWidth, FinalPath, PlanCommand};

use super::*;

/// An approach by satellite, with what its final path is made of.
struct Approach {
    /// Airport and key.
    name: String,
    airport: String,
    head: ProcedureHead,
    legs: Vec<ProcedureLeg>,
    runway: Option<RunwayEnd>,
    record: Option<PathPoint>,
}

impl Approach {
    fn path(&self, record: Option<&PathPoint>) -> FinalPath {
        let path = FinalPath::of(self.head.guidance, &self.legs, self.runway.as_ref(), record);
        path.unwrap_or_else(|| panic!("{} leads nowhere", self.name))
    }

    /// Altitude over its end, and angle, of the path that is flown.
    fn flown(&self) -> Option<[f64; 2]> {
        let descent = self.path(self.record.as_ref()).descent?;
        Some([descent.altitude_ft, descent.angle_deg])
    }

    /// Its path, and whether that guides, once the crew has loaded it aboard `suite`.
    fn loaded(&self, suite: &Suite, db: &Sim3xNavDb) -> (Option<FinalPath>, ApproachGuidance) {
        let mut suite = suite.clone();
        let load = PlanCommand::Load {
            airport: self.airport.clone(),
            key: self.head.key.clone(),
            transition: None,
            activate: false,
        };
        let done = suite.command(Command::Plan(load), db);
        assert_eq!(done, Ok(()), "{}", self.name);
        let approach = suite.fms.approach().expect(&self.name);
        (suite.fms.final_path, approach.guidance)
    }
}

/// Airports with approaches whose runways our files lack.
const WITHOUT_RUNWAYS: [&str; 4] = ["KNOW", "KNUQ", "KTTS", "KWAL"];

fn satellite_approaches(db: &Sim3xNavDb) -> Vec<Approach> {
    let mut approaches = Vec::new();
    let surveyed = db.airports.records().iter();
    let surveyed = surveyed.map(|airport| airport.ids.primary.to_string());
    for ident in surveyed.chain(WITHOUT_RUNWAYS.map(String::from)) {
        let ends: Vec<RunwayEnd> = db
            .airport(&ident)
            .into_iter()
            .flat_map(|airport| airport.runways)
            .flat_map(|runway| runway.ends)
            .collect();
        let heads = db.procedures(&ident).into_iter();
        let named = |head: &ProcedureHead| {
            let titles = ["RNAV", "GPS", "COPTER RNAV"];
            titles.iter().any(|title| head.title.starts_with(title))
        };
        for head in heads.filter(|head| head.kind == ProcedureKind::Approach && named(head)) {
            let runway = head.runway.as_deref();
            approaches.push(Approach {
                name: format!("{ident} {}", head.key),
                airport: ident.clone(),
                legs: db.procedure(&ident, &head.key, None),
                runway: ends
                    .iter()
                    .find(|end| {
                        Some(end.ident.trim_start_matches('0'))
                            == runway.map(|it| it.trim_start_matches('0'))
                    })
                    .cloned(),
                record: db.path_point(&ident, &head.key),
                head,
            });
        }
    }
    approaches
}

/// Those of the cycle 2613 whose path point is more than two feet off the published leg, and
/// how far, feet. The first is damaged: a digit of its height is in the wrong place.
const APART: [(&str, f64); 10] = [
    ("KEZZ R17", -936.0),
    ("PFYU R22", -16.1),
    ("KLWS R26-Y", 8.3),
    ("PAMK R20", -5.6),
    ("Y19 R13", 4.9),
    ("KBFL R30R", -4.4),
    ("KMOP R27", -3.1),
    ("KRUE R07", -2.8),
    ("KDMO R36", 2.6),
    ("KPEO R01", 2.2),
];

/// The path point of an LPV approach and the leg to its missed approach point are published
/// apart, and lead down the same path. The runways are those of the airports, whose thresholds
/// can lie elsewhere in another cycle.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn path_points_and_legs_lead_down_the_same_paths() {
    let db = open();
    let [text, airports] = [coverage::PROCEDURES, coverage::AIRPORTS].map(|of| cycle_of(&db, of));
    assert_eq!(
        text, airports,
        "procedures and airports have to be of one cycle"
    );
    let approaches = satellite_approaches(&db);
    let is_lpv = |approach: &&Approach| approach.head.guidance == ApproachGuidance::Lpv;
    let compared: Vec<_> = approaches.iter().filter(is_lpv).collect();
    for approach in &compared {
        let name = &approach.name;
        let record = approach.record.as_ref().expect(name);
        let legs = approach.path(None);
        let angle_deg = legs.descent.map(|descent| descent.angle_deg);
        assert_eq!(angle_deg, record.angle_deg, "{name}");
        let over_the_threshold = legs.height_ft(legs.out_nm(record.threshold));
        let off_ft = record.elevation_ft + record.crossing_ft - over_the_threshold.expect(name);
        match APART.iter().find(|(apart, _)| apart == name) {
            Some((_, wanted)) => assert!((off_ft - wanted).abs() < 0.5, "{name}: {off_ft}"),
            None => assert!(off_ft.abs() < 2.0, "{name}: {off_ft}"),
        }
        // Only of the damaged one the legs are flown.
        let flown = approach.path(Some(record));
        let is_damaged = name == "KEZZ R17";
        assert_eq!(flown.width.is_none(), is_damaged, "{name}");
        let is_usual = |width: CourseWidth| (1.4..3.4).contains(&width.opens_deg);
        assert!(
            flown.width.is_none_or(is_usual),
            "{name}: {:?}",
            flown.width
        );
        // The published runways come from another file, and one lies 300 feet beside its path.
        let turned_deg = (legs.course_deg - flown.course_deg + 540.0) % 360.0 - 180.0;
        let across = flown.end.about(legs.end, legs.course_deg).across_nm;
        assert!(turned_deg.abs() < 0.3 && across.abs() < 0.06, "{name}");
    }
    tracing::info!(compared = compared.len(), "path points");
    assert!(compared.len() > 4_185);
}

#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn every_glidepath_that_is_announced_is_published() {
    let db = open();
    let approaches = satellite_approaches(&db);
    let suite = Flier::touring().suite;
    for approach in &approaches {
        let path = approach.path(approach.record.as_ref());
        let loaded = approach.loaded(&suite, &db);
        assert_eq!(
            loaded,
            (Some(path), approach.head.guidance),
            "{}",
            approach.name
        );
        let flown = approach.flown();
        if approach.head.guidance.has_glidepath() {
            assert!(flown.is_some(), "{} has a path", approach.name);
        } else {
            assert_eq!(flown, None, "{} has none", approach.name);
        }
    }
    tracing::info!(all = approaches.len(), "satellite approaches");
}

/// What the records of some approaches have, read from them by eye.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn paths_are_as_steep_and_as_high_as_published() {
    use ApproachGuidance::{Lnav, LnavPlusV, LpPlusV, Lpv};
    let db = open();
    let approaches = satellite_approaches(&db);
    let find = |name: &str| {
        let mut all = approaches.iter();
        all.find(|approach| approach.name == name).expect(name)
    };
    // The altitude is that over the missed approach point.
    for (name, guidance, angle_deg, altitude_ft) in [
        ("KENV R08", Lpv, 5.68, 4_290.0),
        ("KSEA R34RY", Lpv, 2.75, 407.0),
        // A runway below the level of the sea.
        ("KTRM R30", Lpv, 3.0, -86.0),
        // Its path point is 936 feet too low.
        ("KEZZ R17", Lpv, 3.0, 1_080.0),
        // To a point before the runway, and to no runway.
        ("W99 R31-Z", LpPlusV, 3.76, 1_191.0),
        ("KHJO RNV-B", LnavPlusV, 3.0, 760.0),
    ] {
        let approach = find(name);
        assert_eq!(approach.head.guidance, guidance, "{name}");
        let path = approach.path(approach.record.as_ref());
        let is_point = |leg: &&ProcedureLeg| leg.leg.role == FixRole::MissedApproachPoint;
        let point = approach.legs.iter().find(is_point).expect(name);
        let at = point.leg.fix().expect(name).at;
        let height_ft = path.height_ft(path.out_nm(at)).expect(name);
        assert!((height_ft - altitude_ft).abs() < 1.5, "{name}: {height_ft}");
        let angle = path.descent.expect(name).angle_deg;
        assert!((angle - angle_deg).abs() < 1e-9, "{name}: {angle}");
        let has_width = name != "KEZZ R17";
        let is_recorded = approach.record.is_some() && has_width;
        assert_eq!(path.width.is_some(), is_recorded, "{name}");
    }
    let steep = find("KENV R08").record.expect("a path point");
    assert!((steep.crossing_ft - 60.0).abs() < 0.1, "{steep:?}");
    for name in [
        "12D R26", "KBAX R22", "PAKV R03", "26N P06", "E45 P27", "KFOT P11", "KJAQ P01", "KPTV P30",
    ] {
        let approach = find(name);
        assert_eq!(
            (approach.head.guidance, approach.flown()),
            (Lnav, None),
            "{name}"
        );
    }
}
