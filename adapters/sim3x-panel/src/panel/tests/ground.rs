//! What the panel shows of the ground ahead while its maps have it and while they do not.

use std::sync::Arc;

use maplibre::io::resource_loader::SharedLoader;
use maplibre::io::source_client::{ByteRange, HttpClient, SourceFetchError};
use sim_glass_maps::MapSources;
use sim_maplibre::{CockpitDeviceTier, HostGpu, SceneryEndpoints, SharedMapRuntime};

use super::*;

/// Longest the ground may take to be whole, as the display's guide allows it.
const LONGEST: Duration = Duration::from_secs(30);

/// A server of heights that knows one plain, 100 metres high.
#[derive(Clone)]
struct Plain(Arc<Vec<u8>>);

impl Plain {
    fn new() -> Self {
        let tile = image::RgbImage::from_pixel(256, 256, image::Rgb([128, 100, 0]));
        let mut png = std::io::Cursor::new(Vec::new());
        tile.write_to(&mut png, image::ImageFormat::Png).unwrap();
        Self(Arc::new(png.into_inner()))
    }
}

#[async_trait::async_trait]
impl HttpClient for Plain {
    async fn fetch(&self, _: &str) -> Result<Vec<u8>, SourceFetchError> {
        Ok(self.0.to_vec())
    }

    async fn fetch_range(&self, url: &str, _: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        Err(SourceFetchError::not_found(url))
    }
}

pub(super) fn maps(gpu: &HeadlessGpu) -> GlassMaps {
    let host = HostGpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    };
    let engine = SharedMapRuntime::new(
        host,
        CockpitDeviceTier::Desktop,
        wgpu::TextureFormat::Rgba8Unorm,
        Some(SharedLoader::new(Plain::new())),
    );
    let sources = MapSources {
        endpoints: SceneryEndpoints {
            dem_tiles: "https://plain.test/heights/{z}/{x}/{y}.png".to_owned(),
            dem_maxzoom: 14,
            ortho_tiles: String::new(),
            ortho_maxzoom: 0,
            vector_tilejson: None,
            nasr_airspace: None,
        },
        ..MapSources::catalog(14)
    };
    GlassMaps::new(engine.unwrap(), sources).unwrap()
}

/// The share of the ground between the attitude indicator and the compass that is brown.
fn brown(bench: &Bench) -> f64 {
    let seen = bench.seen();
    let [width, height] = bench.panel.screen().1;
    let across = width * 15 / 100..width * 48 / 100;
    let places =
        (height * 42 / 100..height * 52 / 100).flat_map(|y| across.clone().map(move |x| [x, y]));
    let [mut brown, mut all] = [0_u32; 2];
    for place in places {
        let [red, green, blue] = seen.at(place).map(i32::from);
        all += 1;
        brown += u32::from(red > green + 15 && green > blue + 15);
    }
    f64::from(brown) / f64::from(all)
}

/// Draws until every map has all its tiles, as `place` calls the moment.
pub(super) fn settle(bench: &mut Bench, place: &str) {
    let began = Instant::now();
    while !bench.panel.settled() {
        assert!(began.elapsed() < LONGEST, "{place}: never whole");
        bench.draw();
        let wait = wgpu::PollType::wait_indefinitely();
        bench.gpu.device.poll(wait).unwrap();
    }
    bench.draw();
}

/// Nothing in the picture of the maps tells that ground is missing in it: before its tiles
/// have come it shows a plain at the sea.
#[test]
fn the_ground_ahead_is_blue_over_brown_until_it_is_whole_and_again_after_a_jump() {
    let mut bench = Bench::new();
    let maps = maps(&bench.gpu);
    bench.panel.use_maps(Some(maps));
    for place in ["at first", "after a jump"] {
        bench.draw();
        let share = brown(&bench);
        assert!(share > 0.3, "{place}: {share} brown before the tiles");
        settle(&mut bench, place);
        let share = brown(&bench);
        assert!(share < 0.02, "{place}: {share} brown over whole ground");
        bench.flier.at = bench.flier.at.moved(0.0, 120.0);
        bench.flier.fly(0.1);
    }
}
