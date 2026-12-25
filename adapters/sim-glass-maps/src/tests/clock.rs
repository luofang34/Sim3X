//! Which maps count as shown and which are kept, whatever clock the host has.

use std::time::Duration;

use sim_glass::{Chart, MapDetail, MapView};

use super::{
    above,
    archive::{Sheet, WHITE},
    charts::{Directory, chart, maps_with, only_visual},
    frame_of,
    from_above::{RECT, projection},
    gpu, maps,
    world::World,
};
use crate::{GlassMaps, Pacing};

const PLACE: [f64; 4] = [39.16, -75.52, 8.0, 0.0];

fn plain(id: &str, [lat, lon, zoom, up]: [f64; 4]) -> MapView {
    MapView {
        id: id.to_owned(),
        ..above(RECT, projection([lat, lon, zoom, up]), MapDetail::default())
    }
}

fn draw(maps: &mut GlassMaps, now: Duration, views: &[MapView]) {
    let frame = frame_of(views.to_vec());
    maps.draw(now, &frame, 1.0).expect("the maps draw");
}

/// A host may draw two frames at one time, while its clock stands, or go back in time.
#[test]
fn a_page_turned_is_gone_though_the_clock_does_not_go_on() {
    let gpu = gpu();
    let directory = Directory::new("turned");
    let path = directory.file("turned.pmtiles");
    Sheet {
        zooms: [0, 8],
        reach: 1,
        paper: WHITE,
        ..Sheet::default()
    }
    .write(&path);
    let mut maps = maps_with(&gpu, "turned", only_visual(&path));
    let credited = |maps: &GlassMaps| maps.attribution().iter().any(|of| of.contains("FAA"));
    let page = chart(RECT, projection(PLACE), Chart::Visual, false);
    for next_s in [9, 9, 4] {
        draw(
            &mut maps,
            Duration::from_secs(9),
            std::slice::from_ref(&page),
        );
        assert!(credited(&maps));
        assert_eq!(maps.shown().count(), 1);
        draw(
            &mut maps,
            Duration::from_secs(next_s),
            &[plain("above", PLACE)],
        );
        assert!(!credited(&maps), "at {next_s} s");
        assert_eq!(maps.shown().count(), 1, "at {next_s} s");
    }
}

/// After a clock has gone back, a map is kept no longer than before.
#[test]
fn a_clock_that_goes_back_does_not_hold_the_maps_time_up() {
    let gpu = gpu();
    let world = World {
        name: "back",
        ..World::default()
    };
    let mut maps = maps(&gpu, world.loader(), world.sources()).with_pacing(Pacing {
        budget: Duration::from_secs(60),
        ..Pacing::default()
    });
    let [one, other] = ["one", "other"].map(|id| plain(id, PLACE));
    let seconds = Duration::from_secs;
    draw(&mut maps, seconds(5_000), &[one.clone(), other]);
    let kept = |maps: &GlassMaps| maps.pictures().len();
    for (now_s, held) in [(1, 2), (21, 2), (41, 1)] {
        draw(&mut maps, seconds(now_s), std::slice::from_ref(&one));
        assert_eq!(kept(&maps), held, "at {now_s} s");
    }
}
