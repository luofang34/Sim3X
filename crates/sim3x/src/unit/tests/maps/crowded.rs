//! Maps with as much on them as there can be.

use sim_glass::{Keep, Point, Rgba8, Theme};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::demo::{World, swarm};
use sim3x_avionics::suite::settings::{Airways, AltitudeMode, Inset, MapType, Shown};

use super::super::album::set_map;
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::ink::Ink;
use super::super::painted::most_commands;
use crate::unit::act::Page;
use crate::unit::page::Bands;
use crate::unit::state::RANGES_NM;

fn among_a_crowd() -> Crew {
    let mut crew = Crew::aboard();
    let crowded = World::crowded(crew.flier.at);
    crew.flier.world.obstacles = crowded.obstacles;
    crew.flier.world.more = crowded.more;
    crew.flier.fault = swarm;
    // What was about before is forgotten.
    crew.pass(11.0);
    crew
}

/// No scene of the frame is near the most it can hold: 4096 commands in 65536 bytes.
fn fits(crew: &Crew) {
    let commands = most_commands(crew.frame());
    let scenes = crew.frame().sheets.iter().flat_map(|sheet| &sheet.scenes);
    let bytes = scenes.map(|slot| slot.scene.len()).max().unwrap();
    assert!(commands < 3_000, "{commands} commands");
    assert!(bytes < 48 * 1_024, "{bytes} bytes");
}

/// How much a mast matters by the colour of its sign.
fn rank(colour: Rgba8) -> u8 {
    match colour {
        Theme::RED => 2,
        Theme::WHITE | Theme::BLACK => 0,
        _ => 1,
    }
}

/// How many masts stand on the map. Each has a sign there, of its own colour or of one that
/// says more, no farther from it than the lines of a sign are wide.
fn masts(crew: &Crew) -> usize {
    let map = projection(crew);
    let bands = Bands::of(&crew.flier.suite).unwrap();
    let fills = Ink::of(crew.frame()).fills;
    // The dot at the foot of a sign has six corners.
    let dots = fills.iter().filter(|fill| fill.corners == 6);
    let dots: Vec<(Point, u8)> = dots.map(|fill| (fill.at, rank(fill.colour))).collect();
    let masts = crew.unit.cache.around.obstacles.iter();
    let masts = masts.map(|mast| (on_screen(&map, mast.at), mast.top_msl_ft));
    let shown = masts.filter(|(foot, _)| map.rect.inset(6.0).contains(*foot));
    let signed = shown.inspect(|(foot, top_ft)| {
        let least = bands.colour(*top_ft).map_or(0, rank);
        let is_its = |(at, says): &(Point, u8)| {
            let off = (at.x - foot.x).hypot(at.y + 1.0 - foot.y);
            off < 2.41 && *says >= least
        };
        assert!(dots.iter().any(is_its), "{top_ft} ft at {foot:?}");
    });
    signed.count()
}

#[test]
fn a_map_full_of_names_masts_and_aircraft_fits_in_its_scenes() {
    let mut crew = among_a_crowd();
    for map_type in [MapType::Vfr, MapType::Ifr] {
        set_map(&mut crew, |map| {
            map.map_type = map_type;
            map.layers.obstacles = true;
            (map.traffic.labels, map.traffic.idents) = (Shown::On, Shown::On);
            map.traffic.relative_vectors = true;
        });
        let mut most = [0; 2];
        for range in 0..RANGES_NM.len() {
            crew.unit.state.map.range = range;
            crew.pass(0.5);
            fits(&crew);
            let seen = ["SWARM", "N"].map(|told| crew.lettered(told));
            most = std::array::from_fn(|of| most[of].max(seen[of]));
        }
        let [aircraft, names] = most;
        assert_eq!(aircraft, 200);
        assert!(names > 108, "{names}, fewer than at the busiest places");
    }
}

#[test]
fn an_overfull_map_keeps_the_altitudes_of_its_airspaces_when_its_airways_go() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| {
        map.navaids.airways = Airways::Both;
        map.airspaces.labels = Shown::On;
    });
    crew.pass(0.5);
    let airways = crew.unit.cache.around.airways.iter();
    let airways: Vec<_> = airways.map(|leg| leg.route.clone()).collect();
    let told = |least: Keep| {
        let mut frame = crew.frame().clone();
        for sheet in &mut frame.sheets {
            sheet.scenes.retain(|slot| slot.keep >= least);
        }
        let ink = Ink::of(&frame);
        let names = airways.iter().map(|name| ink.count(name)).sum::<usize>();
        [names, ink.count("SFC")]
    };
    let [names, floors] = told(Keep::Least);
    assert!(names > 0 && floors > 0, "{names} {floors}");
    assert_eq!(told(Keep::Long), [0, floors]);
}

/// The most masts that stand on these maps over any airport of the country, a thousand feet
/// above it.
const FULLEST: [(Page, f64, usize); 2] = [(Page::Map, 3.0, 1_980), (Page::Terrain, 12.0, 8_018)];

#[test]
fn every_mast_has_its_sign_where_there_are_the_most() {
    let mut crew = among_a_crowd();
    for (page, nm, most) in FULLEST {
        crew.unit.state.show(page);
        let range = (0..RANGES_NM.len()).find(|range| {
            crew.unit.state.map.range = *range;
            crew.unit.state.map.scale_nm() == nm
        });
        crew.unit.state.map.range = range.unwrap();
        crew.pass(0.5);
        fits(&crew);
        let masts = masts(&crew);
        assert!(masts >= most, "{masts} at {nm} NM");
    }
}

#[test]
fn the_other_places_with_traffic_hold_as_many() {
    let mut crew = among_a_crowd();
    crew.flier.send(Command::Set(Setting::Hazards({
        let mut setup = crew.flier.suite.settings.hazards;
        setup.traffic.altitude = AltitudeMode::Unrestricted;
        (setup.traffic.idents, setup.traffic.relative_vectors) = (true, true);
        setup
    })));
    crew.flier.send(Command::Set(Setting::Pfd({
        let mut setup = crew.flier.suite.settings.pfd;
        setup.insets = [Inset::Traffic, Inset::Map];
        setup
    })));
    for page in [Page::Traffic, Page::Terrain, Page::Charts, Page::Map] {
        crew.unit.state.show(page);
        crew.pass(0.5);
        fits(&crew);
    }
}

/// Every shade of flat ground spans the whole of the side view.
#[test]
fn the_side_view_of_flat_ground_fits_in_its_scene() {
    let mut crew = Crew::aboard();
    crew.flier.world.hilly = false;
    set_map(&mut crew, |map| map.profile_view = true);
    for page in [Page::Terrain, Page::Map] {
        crew.unit.state.show(page);
        crew.pass(0.5);
        fits(&crew);
    }
}
