//! Pictures of the display, for a person to compare with the pilot's guide.
//!
//! `SIM3X_FRAMES` names the folder with the frames `sim3x`'s own `write_frames` left there;
//! each gets its picture beside it, over the ground `write_frames` drew if there is one.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sim_glass::{
    Canvas, CanvasBuffers, FaceId, Faces, Keep, MapContent, Rect, SceneSlot, Text, Theme,
    UnitFrame, pt,
};
use sim_glass_maps::{GlassMaps, MapSources};
use sim_glass_view::{MapPicture, UnitView};
use sim_maplibre::{CockpitDeviceTier, HostGpu, HybridTileLoader, SharedMapRuntime};
use sim_render::HeadlessGpu;
use sim3x::face::{FACE_PX, Face};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::suite::afcs::{Armed, Director, Flashing, Lateral, Lost, Shown, Vertical};

use sim3x_panel::{Panel, pixels_blocking};

type Picture<'a> = (&'a HeadlessGpu, &'a mut UnitView);
pub(super) type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

fn picture(
    (gpu, view): Picture<'_>,
    frame: &UnitFrame,
    maps: &[MapPicture<'_>],
    size: [u32; 2],
    to: &Path,
) {
    let (device, queue) = (&gpu.device, &gpu.queue);
    let mut encoder = device.create_command_encoder(&Default::default());
    view.encode(device, queue, &mut encoder, frame, maps)
        .unwrap();
    queue.submit([encoder.finish()]);
    let rows = pixels_blocking((device, queue), view.screen(), size).unwrap();
    let [width, height] = size;
    image::save_buffer(to, &rows, width, height, image::ColorType::Rgba8).unwrap();
}

/// The picture whose rows of pixels are `rgba`.
pub(super) fn ground(
    (device, queue): Gpu<'_>,
    [width, height]: [u32; 2],
    rgba: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ground"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(4 * width),
        rows_per_image: None,
    };
    queue.write_texture(texture.as_image_copy(), rgba, layout, texture.size());
    texture.create_view(&Default::default())
}

/// The pictures there are for the maps of `frame`: `white` for those on a white ground, with
/// no tiles to draw on it, and what lies `ahead`.
fn maps_of<'a>(
    frame: &'a UnitFrame,
    white: &'a wgpu::TextureView,
    ahead: Option<&'a wgpu::TextureView>,
) -> Vec<MapPicture<'a>> {
    let maps = frame.sheets.iter().flat_map(|sheet| &sheet.maps);
    let drawn = maps.filter_map(|map| {
        let view = match &map.content {
            MapContent::TopDown(map) => map.detail.white.then_some(white),
            MapContent::Conformal(_) => ahead,
            MapContent::Chart(_) => None,
        };
        Some(MapPicture {
            id: &map.id,
            view: view?,
        })
    });
    drawn.collect()
}

#[test]
#[ignore = "writes pictures to look at"]
fn write_pictures() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    let device = &gpu.device;
    let size = sim3x::unit::SCREEN_PX;
    let faces = Faces::load().unwrap();
    let mut view = pollster::block_on(UnitView::new(device, faces, size)).unwrap();
    let gpu_of = (device, &gpu.queue);
    let white = ground(gpu_of, [1, 1], &[255; 4]);
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|kind| kind != "frame") {
            continue;
        }
        let frame: UnitFrame = postcard::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let ahead = std::fs::read(path.with_extension("ground"))
            .ok()
            .map(|bytes| {
                let (size, rgba): ([u32; 2], Vec<u8>) = postcard::from_bytes(&bytes).unwrap();
                ground(gpu_of, size, &rgba)
            });
        let maps = maps_of(&frame, &white, ahead.as_ref());
        let to = path.with_extension("png");
        picture((&gpu, &mut view), &frame, &maps, size, &to);
    }
}

/// Maps of the real ground, which keep their tiles in the folder `cache`.
fn real_maps(gpu: &HeadlessGpu, cache: PathBuf) -> GlassMaps {
    let sources = MapSources::real_world();
    let loader = HybridTileLoader::new(None, Some(cache))
        .with_ocean_drape(sources.endpoints.vector_tilejson.clone());
    let host = HostGpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let loader = Some(loader.into_shared_loader());
    let engine = SharedMapRuntime::new(host, CockpitDeviceTier::Desktop, format, loader).unwrap();
    GlassMaps::new(engine, sources).unwrap()
}

/// The pause between two frames: `SIM3X_PAUSE_MS`, as a slow machine makes it, or a short one.
fn pause() -> Duration {
    let asked = std::env::var("SIM3X_PAUSE_MS").ok();
    Duration::from_millis(asked.map_or(8, |ms| ms.parse().unwrap()))
}

/// The same frames over the real ground: `SIM_GLASS_MAPS_CACHE` names the folder its tiles
/// are kept in, and `SIM3X_ONLY` what the name of a frame must begin with.
#[test]
#[ignore = "writes pictures over tiles from the public servers"]
fn write_pictures_over_the_ground() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let cache = PathBuf::from(std::env::var_os("SIM_GLASS_MAPS_CACHE").unwrap());
    let only = std::env::var("SIM3X_ONLY").unwrap();
    let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    let size = sim3x::unit::SCREEN_PX;
    let faces = Faces::load().unwrap();
    let mut view = pollster::block_on(UnitView::new(&gpu.device, faces, size)).unwrap();
    let mut maps = real_maps(&gpu, cache);
    let started = Instant::now();
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let named = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(&only));
        if !named || path.extension().is_none_or(|kind| kind != "frame") {
            continue;
        }
        let frame: UnitFrame = postcard::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let until = started.elapsed() + Duration::from_secs(60);
        while started.elapsed() < until {
            maps.draw(started.elapsed(), &frame, 1.0).unwrap();
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            if maps.settled() {
                break;
            }
            std::thread::sleep(pause());
        }
        assert!(
            maps.settled(),
            "{} lacks some of its ground",
            path.display()
        );
        let to = path.with_extension("ground.png");
        picture((&gpu, &mut view), &frame, &maps.pictures(), size, &to);
    }
}

/// The panel over the coast and then, from one frame to the next, over the mountains and far
/// out at sea: as it is at once, and as it is when the ground has come. The folders and the
/// pause are those of [`write_pictures_over_the_ground`].
#[test]
#[ignore = "writes pictures over tiles from the public servers"]
fn write_the_ground_as_it_comes() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let cache = PathBuf::from(std::env::var_os("SIM_GLASS_MAPS_CACHE").unwrap());
    tracing_subscriber::fmt().with_test_writer().try_init().ok();
    let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    let mut panel = pollster::block_on(Panel::new(&gpu.device)).unwrap();
    panel.pass_startup();
    panel.use_maps(Some(real_maps(&gpu, cache)));
    let mut flier = Flier::touring();
    let coast = (flier.at, flier.altitude_ft);
    let mountains = (LatLon::new(38.75, -79.45), 6_500.0);
    let sea = (LatLon::new(37.0, -70.0), 3_000.0);
    let (device, queue) = (&gpu.device, &gpu.queue);
    let save = |panel: &Panel, name: &str| {
        let (screen, size) = panel.screen();
        let rows = pixels_blocking((device, queue), screen, size).unwrap();
        let to = folder.join(format!("{name}.png"));
        image::save_buffer(to, &rows, size[0], size[1], image::ColorType::Rgba8).unwrap();
    };
    for (name, (at, altitude_ft)) in [("coast", coast), ("mountains", mountains), ("sea", sea)] {
        (flier.at, flier.altitude_ft) = (at, altitude_ft);
        flier.fly(0.1);
        let shown = (&flier.suite, &flier.world as _);
        panel.draw((device, queue), shown);
        save(&panel, &format!("coming-{name}-0-at-once"));
        let (began, mut frames) = (Instant::now(), 1);
        while !panel.settled() && began.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(pause());
            panel.draw((device, queue), shown);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            frames += 1;
        }
        let took = began.elapsed();
        panel.draw((device, queue), shown);
        save(&panel, &format!("coming-{name}-1-whole"));
        let whole = panel.settled();
        tracing::info!(name, whole, ?took, frames, "drawn");
    }
}

#[test]
#[ignore = "writes a picture to look at"]
fn write_the_faces() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    let faces = Faces::load().unwrap();
    let mut view = pollster::block_on(UnitView::new(&gpu.device, faces, FACE_PX)).unwrap();
    let armed = Director {
        lateral: Lateral::Heading,
        lateral_armed: Some(Lateral::Localizer),
        vertical: Vertical::Altitude,
        vertical_armed: Armed {
            path: Some(Vertical::Glideslope),
            ..Armed::default()
        },
        ..Director::default()
    };
    // In the half second in which the light of the lost mode is on.
    let lost = Director {
        flashing: Flashing {
            lost_lateral: Some(Lost {
                mode: Lateral::Gps,
                since: Duration::from_millis(700),
            }),
            ..Flashing::default()
        },
        ..Director::default()
    };
    for (name, director) in [
        ("00-face", Director::default()),
        ("00-face-approach-armed", armed),
        ("00-face-navigation-lost", lost),
    ] {
        let shown = Shown {
            director: Some(director),
            is_engaged: true,
            ..Shown::default()
        };
        let scene = Face::new(faces).draw(&shown).unwrap().unwrap();
        let mut frame = UnitFrame {
            size: FACE_PX,
            brightness: 1.0,
            ..UnitFrame::default()
        };
        frame.sheets[0].scenes.push(scene);
        let to = folder.join(name).with_extension("png");
        picture((&gpu, &mut view), &frame, &[], FACE_PX, &to);
    }
}

/// The whole flight face, a line at a time.
const LETTERS: [&str; 4] = [
    "0123456789",
    "ABCDEFGHIJKLM",
    "NOPQRSTUVWXYZ",
    "-+/.,:%()_='\"!?<>#&*°",
];
/// Signs beside those one could take them for.
const ALIKE: &str = "5S 8B 0O 0D OD 2Z 1I 6G UV EF PR 56 38 68 89";
/// Words of the guide's page of the flight display, at the cap heights they have there.
const WORDS: [(&str, f32); 24] = [
    ("115", 23.0),
    ("40", 18.0),
    ("60", 18.0),
    ("15", 18.0),
    ("360", 18.0),
    ("24", 18.0),
    ("33", 18.0),
    ("129", 15.0),
    ("YD", 12.7),
    ("GPS", 12.7),
    ("VS", 12.7),
    ("ALTS", 12.7),
    ("TAS", 12.0),
    ("HDG", 12.0),
    ("CRS", 12.0),
    ("BARO MIN", 12.0),
    ("CAS MSG 1", 13.0),
    ("KMKC", 12.0),
    ("KOJC", 12.0),
    ("VFR", 12.5),
    ("PRESS TO RESET", 12.0),
    ("G UNITS", 12.0),
    ("RW24", 12.0),
    ("VLOC2", 13.0),
];

fn letters(c: &mut Canvas<'_>) {
    let flight = |size| Text::new(FaceId::Flight, size, Theme::WHITE).left();
    for (row, line) in LETTERS.iter().enumerate() {
        c.text(pt(20.0, 50.0 + 70.0 * row as f32), flight(44.0), line);
    }
    for (row, size) in [16.0, 13.0, 10.0, 7.5].into_iter().enumerate() {
        c.text(pt(20.0, 320.0 + 34.0 * row as f32), flight(size), ALIKE);
    }
    for (at, (word, size)) in WORDS.into_iter().enumerate() {
        let (column, row) = (at % 4, at / 4);
        let at = pt(660.0 + 155.0 * column as f32, 40.0 + 60.0 * row as f32);
        c.text(at, flight(size), word);
    }
}

#[test]
#[ignore = "writes a picture to look at"]
fn write_the_letters() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
    let faces = Faces::load().unwrap();
    let size = [1280, 450];
    let mut view = pollster::block_on(UnitView::new(&gpu.device, faces, size)).unwrap();
    let scene = SceneSlot {
        rect: Rect::new(0.0, 0.0, 1280.0, 450.0),
        scene: CanvasBuffers::new(faces).scene(letters).unwrap(),
        keep: Keep::Always,
    };
    let mut frame = UnitFrame {
        size,
        brightness: 1.0,
        ..UnitFrame::default()
    };
    frame.sheets[0].scenes.push(scene);
    let to = folder.join("00-letters.png");
    picture((&gpu, &mut view), &frame, &[], size, &to);
}
