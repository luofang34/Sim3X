//! The map on the screen of the navigator: the ground that the engine of the simulator draws
//! beneath it, and the plan that lies on it.

use sim_maplibre::maplibre::io::resource_loader::SharedLoader;
use sim_maplibre::maplibre::io::source_client::{ByteRange, HttpClient, SourceFetchError};
use sim_maplibre::{CockpitDeviceTier, HostGpu, SharedMapRuntime};
use sim3x_navigator::{Action, HomeKey, Touch};

use super::*;

/// A server that has no tile: a map has a picture all the same.
#[derive(Clone)]
struct Empty;

#[async_trait::async_trait]
impl HttpClient for Empty {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        Err(SourceFetchError::not_found(url))
    }

    async fn fetch_range(&self, url: &str, _: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        Err(SourceFetchError::not_found(url))
    }
}

/// A cockpit in an app that has maps.
fn with_maps() -> Cockpit {
    let cockpit = Cockpit::new();
    let host = HostGpu {
        instance: cockpit.gpu.instance.clone(),
        adapter: cockpit.gpu.adapter.clone(),
        device: cockpit.gpu.device.clone(),
        queue: cockpit.gpu.queue.clone(),
    };
    let engine = SharedMapRuntime::new(
        host,
        CockpitDeviceTier::Desktop,
        wgpu::TextureFormat::Rgba8Unorm,
        Some(SharedLoader::new(Empty)),
    );
    Cockpit {
        engine: engine.ok(),
        ..cockpit
    }
}

fn touch(cockpit: &mut Cockpit, touch: Touch) {
    let unit = deck_mut(&mut cockpit.bench).units_mut().navigator_mut();
    unit.unwrap().act(Action::Touch(touch)).unwrap();
}

/// How many units have maps once the screens are drawn.
fn grounds(cockpit: &mut Cockpit) -> usize {
    cockpit.lit(&[NAVIGATOR]);
    cockpit.panel.units_with_maps()
}

/// The maps take memory of the graphics card, of which four cockpits need no more than there is.
#[test]
fn the_ground_beneath_the_navigator_is_there_only_while_its_map_is_shown() {
    let mut cockpit = with_maps();
    assert_eq!(grounds(&mut cockpit), 0);
    for _ in 0..2 {
        touch(&mut cockpit, Touch::Home(HomeKey::Map));
        assert_eq!(grounds(&mut cockpit), 1);
        touch(&mut cockpit, Touch::Back);
        assert_eq!(grounds(&mut cockpit), 0);
    }
    touch(&mut cockpit, Touch::Home(HomeKey::Map));
    assert_eq!(grounds(&mut cockpit), 1);
    cockpit.panel.drop_maps();
    assert_eq!(cockpit.panel.units_with_maps(), 0, "the app has others");
    assert_eq!(grounds(&mut cockpit), 1);
    let installation = &mut deck_mut(&mut cockpit.bench).installation;
    let lost = Failure::Navigator(NavigatorFailure::Lost);
    installation.failures.fail(lost);
    fly(&mut cockpit.bench, 1.0);
    assert_eq!(grounds(&mut cockpit), 0, "it is dark");
}

/// The display is not drawn here, and the simulator tells of the sources in its window.
#[test]
fn the_ground_beneath_the_navigator_is_credited_while_it_is_shown() {
    let mut cockpit = with_maps();
    cockpit.lit(&[NAVIGATOR]);
    assert!(cockpit.panel.credits().is_empty());
    touch(&mut cockpit, Touch::Home(HomeKey::Map));
    cockpit.lit(&[NAVIGATOR]);
    assert!(!cockpit.panel.credits().is_empty());
}

/// How many pixels of the navigator's picture have a colour that `is_it`.
fn count(cockpit: &mut Cockpit, is_it: fn([i32; 3]) -> bool) -> usize {
    let pixels = cockpit.pixels_of(NAVIGATOR);
    let colours = pixels.chunks(4).map(|pixel| {
        let [red, green, blue] = [pixel[0], pixel[1], pixel[2]];
        [red, green, blue].map(i32::from)
    });
    colours.filter(|colour| is_it(*colour)).count()
}

const fn is_magenta([red, green, blue]: [i32; 3]) -> bool {
    red > 200 && blue > 200 && green < 80
}

const fn is_red([red, green, blue]: [i32; 3]) -> bool {
    red > 200 && blue < 60 && green < 60
}

/// The leg to KBED goes from the aircraft to the edge of the map.
#[test]
fn the_plan_lies_on_the_map_of_the_navigator() {
    let mut cockpit = with_maps();
    touch(&mut cockpit, Touch::Home(HomeKey::Map));
    let bare = count(&mut cockpit, is_magenta);
    fly_direct(&mut cockpit);
    press(&mut cockpit.bench, "navigator.home");
    touch(&mut cockpit, Touch::Home(HomeKey::Map));
    let flown = count(&mut cockpit, is_magenta);
    assert!(flown > bare + 300, "{bare} {flown}");
}

/// Black ground must not pass for a plain without anything on it.
#[test]
fn where_nothing_draws_the_ground_the_map_of_the_navigator_is_crossed_out() {
    let mut drawn = with_maps();
    let mut lacking = Cockpit::new();
    let red = [&mut drawn, &mut lacking].map(|cockpit| {
        touch(cockpit, Touch::Home(HomeKey::Map));
        // Whether the ground can be drawn is known after the first picture.
        cockpit.lit(&[NAVIGATOR]);
        count(cockpit, is_red)
    });
    assert_eq!(red[0], 0);
    assert!(red[1] > 500, "{red:?}");
}
