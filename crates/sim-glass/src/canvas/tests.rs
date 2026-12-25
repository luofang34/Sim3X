use indicate_instrument_scene::{Cmd, HAlign, LayerId, SceneCmds, validate_layers};

use std::f32::consts::TAU;

use super::*;
use crate::{Theme, polar, pt};

fn buffers() -> CanvasBuffers {
    CanvasBuffers::new(Faces::load().expect("the embedded faces read"))
}

#[test]
fn layers_drawn_out_of_order_join_in_paint_order() {
    let scene = buffers()
        .scene(|c| {
            c.layer(LayerId::Failure);
            c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::RED);
            c.layer(LayerId::Attitude);
            c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::SKY_LOW);
            c.layer(LayerId::Failure);
            c.line(pt(0.0, 0.0), pt(1.0, 1.0), 1.0, Theme::RED);
        })
        .expect("the scene fits");
    let report = validate_layers(&scene).expect("the envelope holds");
    assert!(report.contains(LayerId::Attitude) && report.contains(LayerId::Failure));
    assert!(!report.contains(LayerId::Tapes));
}

#[test]
fn a_restored_layer_sets_its_colour_again() {
    let scene = buffers()
        .scene(|c| {
            c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::RED);
            c.clipped(Rect::new(0.0, 0.0, 9.0, 9.0), |c| {
                c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::GREEN);
            });
            c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::GREEN);
        })
        .expect("the scene fits");
    let colours: Vec<Rgba8> = SceneCmds::new(&scene)
        .expect("the scene reads")
        .filter_map(|cmd| match cmd.expect("every command reads") {
            Cmd::FillColor { color } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(colours, [Theme::RED, Theme::GREEN, Theme::GREEN]);
}

#[test]
fn a_character_no_face_has_is_lettered_as_a_question() {
    let scene = buffers()
        .scene(|c| {
            c.text(
                pt(0.0, 0.0),
                Text::new(FaceId::Bold, 12.0, Theme::WHITE),
                "A\u{2603}B",
            );
        })
        .expect("the scene fits");
    let lettered = SceneCmds::new(&scene)
        .expect("the scene reads")
        .filter_map(Result::ok)
        .find_map(|cmd| match cmd {
            Cmd::Text { text, .. } => Some(text.to_owned()),
            _ => None,
        });
    assert_eq!(lettered.as_deref(), Some("A?B"));
}

#[test]
fn a_refused_command_fails_the_scene() {
    let refused = buffers().scene(|c| {
        for _ in 0..MAX_SCENE_BYTES {
            c.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Theme::RED);
        }
    });
    assert!(matches!(refused, Err(GlassError::Scene(_))));
}

#[test]
fn every_character_a_page_may_use_is_in_the_page_faces() {
    let faces = Faces::load().expect("the embedded faces read");
    for ch in (' '..='~').chain(['°', '±', '²', '×']) {
        assert!(faces.has(FaceId::Bold, ch), "{ch:?}");
        assert!(faces.has(FaceId::Regular, ch), "{ch:?}");
    }
    for ch in ('0'..='9').chain('A'..='Z').chain('a'..='z') {
        assert!(faces.has(FaceId::Flight, ch), "{ch:?}");
    }
}

/// Where the ink of each character of `scene` lies, `[left, top, right, bottom]`, with its
/// colour.
fn inked(scene: &[u8]) -> Vec<(Rgba8, [f32; 4])> {
    let faces = Faces::load().expect("the embedded faces read");
    let (mut slot, mut colour) = (0, Rgba8::rgb(0, 0, 0));
    let mut inked = Vec::new();
    for cmd in SceneCmds::new(scene).expect("the scene reads") {
        match cmd.expect("every command reads") {
            Cmd::Font { slot: face } => slot = face.0,
            Cmd::FillColor { color } => colour = color,
            Cmd::Text {
                x,
                size,
                anchor,
                text,
                ..
            } => {
                let table = faces.table();
                let face = table.face(slot);
                let whole = face.advance_width(size, text).expect("it is lettered");
                let left = match anchor.h {
                    HAlign::Left => x,
                    HAlign::Center => x - whole / 2.0,
                    HAlign::Right => x - whole,
                };
                face.layout(size, text, |glyph| {
                    let ink = face.glyph_ink(glyph, 0.0).expect("it has ink");
                    let sides = [left + ink.min_x, ink.min_y, left + ink.max_x, ink.max_y];
                    inked.push((colour, sides));
                })
                .expect("it is lettered");
            }
            _ => {}
        }
    }
    inked
}

#[test]
fn an_edge_reaches_past_each_character_as_far_on_all_sides() {
    let style = Text::new(FaceId::FlightBold, 13.0, Theme::WHITE);
    for style in [style.left(), style, style.right()] {
        let scene = buffers()
            .scene(|c| c.edged_text(pt(50.0, 20.0), style, Theme::BLACK, "105"))
            .expect("the scene fits");
        let inked = inked(&scene);
        let (edges, letters) = inked.split_at(3);
        assert!(letters.iter().all(|(colour, _)| *colour == Theme::WHITE));
        for ((colour, edge), (_, letter)) in edges.iter().zip(letters) {
            assert_eq!(*colour, Theme::BLACK);
            for (side, (edge, letter)) in edge.iter().zip(letter).enumerate() {
                let past = if side < 2 {
                    letter - edge
                } else {
                    edge - letter
                };
                assert!((past - 1.0).abs() < 0.1, "side {side}: {past}");
            }
        }
        // The number stands where it would without an edge.
        let bare = buffers().scene(|c| c.text(pt(50.0, 20.0), style, "105"));
        let bare = self::inked(&bare.expect("the scene fits"));
        for ((_, bare), (_, edged)) in bare.iter().zip(letters) {
            assert!((bare[0] - edged[0]).abs() < 0.01);
        }
    }
}

/// The coordinates of every shape of `scene`.
fn corners(scene: &[u8]) -> Vec<[f32; 2]> {
    let mut corners = Vec::new();
    for cmd in SceneCmds::new(scene).expect("the scene reads") {
        match cmd.expect("every command reads") {
            Cmd::Line { x1, y1, x2, y2 } => corners.extend([[x1, y1], [x2, y2]]),
            Cmd::Polyline { points } | Cmd::Polygon { points, .. } => corners.extend(points.iter()),
            _ => {}
        }
    }
    corners
}

#[test]
fn what_lies_far_outside_the_picture_is_cut_off_and_not_refused() {
    let far = 4.0e6;
    let scene = buffers()
        .scene(|c| {
            c.line(pt(-far, 100.0), pt(far, 100.0), 1.0, Theme::RED);
            c.path(
                &[pt(10.0, 0.0), pt(10.0, far), pt(20.0, far), pt(20.0, 0.0)],
                1.0,
                Theme::RED,
            );
            c.polygon(&[pt(-far, -far), pt(far, -far), pt(0.0, far)], Theme::RED);
            c.ring(pt(far, 0.0), far, 1.0, Theme::RED);
            c.disc(pt(0.0, 0.0), far, Theme::RED);
            c.line(pt(f32::NAN, 0.0), pt(1.0, 1.0), 1.0, Theme::RED);
            c.line(pt(far, far), pt(far, 2.0 * far), 1.0, Theme::RED);
        })
        .expect("nothing is refused");
    let corners = corners(&scene);
    let reach = reach::REACH + 1.0;
    assert!(
        corners.iter().flatten().all(|c| c.abs() <= reach),
        "{corners:?}"
    );
    assert!(corners.contains(&[-reach::REACH, 100.0]) && corners.contains(&[reach::REACH, 100.0]));
    assert!(corners.contains(&[10.0, 0.0]) && corners.contains(&[20.0, 0.0]));
}

#[test]
fn a_line_with_any_number_of_corners_is_drawn_whole() {
    let zigzag: Vec<Point> = (0..2_000_u16)
        .map(|at| pt(f32::from(at) * 0.5, f32::from(at % 2)))
        .collect();
    let scene = buffers().scene(|c| c.path(&zigzag, 1.0, Theme::RED));
    let scene = scene.expect("nothing is refused");
    let mut drawn: Vec<[f32; 2]> = Vec::new();
    for cmd in SceneCmds::new(&scene).expect("the scene reads") {
        if let Cmd::Polyline { points } = cmd.expect("every command reads") {
            let piece: Vec<_> = points.iter().collect();
            assert!((2..=reach::MOST_CORNERS).contains(&piece.len()));
            assert!(drawn.last().is_none_or(|end| Some(end) == piece.first()));
            drawn.pop();
            drawn.extend(piece);
        }
    }
    let whole: Vec<[f32; 2]> = zigzag.iter().map(|p| [p.x, p.y]).collect();
    assert_eq!(drawn, whole);
}

#[test]
fn a_polygon_with_too_many_corners_keeps_its_shape() {
    let round: Vec<Point> = (0..3_000_u16)
        .map(|at| polar(pt(100.0, 100.0), 80.0, f32::from(at) / 3_000.0 * TAU))
        .collect();
    let scene = buffers().scene(|c| c.polygon(&round, Theme::RED));
    let corners = corners(&scene.expect("nothing is refused"));
    assert!((400..=reach::MOST_CORNERS).contains(&corners.len()));
    let far = |[x, y]: &[f32; 2]| ((x - 100.0).hypot(y - 100.0) - 80.0).abs() > 0.01;
    assert!(!corners.iter().any(far));
}

#[test]
fn a_polygon_around_the_picture_still_covers_it() {
    let far = 4.0e6;
    let around = [pt(-far, -far), pt(far, -far), pt(far, far), pt(-far, far)];
    let cut = reach::polygon(&around);
    let area: f32 = cut
        .iter()
        .zip(cut.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f32>()
        / 2.0;
    assert!((area / (4.0 * reach::REACH * reach::REACH) - 1.0).abs() < 1e-3);
}

#[test]
fn letters_in_cells_stand_equally_far_apart_whatever_they_are() {
    let mut buffers = buffers();
    let mut places = |text: &str, turn: fn(Text) -> Text| {
        let style = turn(Text::new(FaceId::Flight, 8.2, Theme::WHITE).in_cells(9.0));
        let mut wide = 0.0;
        let scene = buffers
            .scene(|c| {
                wide = c.width(style, text);
                c.text(pt(100.0, 0.0), style, text);
            })
            .expect("the scene fits");
        let places = SceneCmds::new(&scene).expect("the scene reads");
        let places = places.filter_map(|cmd| match cmd.expect("every command reads") {
            Cmd::Text { x, anchor, .. } => Some((x, anchor.h)),
            _ => None,
        });
        (wide, places.collect::<Vec<_>>())
    };
    let middle = |x: f32| (x, HAlign::Center);
    for text in ["FT", "IN", "KT"] {
        let left = (18.0, vec![middle(104.5), middle(113.5)]);
        assert_eq!(places(text, Text::left), left, "{text}");
        let right = (18.0, vec![middle(86.5), middle(95.5)]);
        assert_eq!(places(text, Text::right), right, "{text}");
    }
    assert_eq!(places("MPH", |style| style).0, 27.0);
}

#[test]
fn a_rim_goes_into_the_cells_with_its_letters() {
    let style = Text::new(FaceId::Bold, 12.0, Theme::WHITE).in_cells(14.0);
    let scene = buffers()
        .scene(|c| c.rimmed_text(pt(100.0, 0.0), style, (1.5, Theme::BLACK), "HPA"))
        .expect("the scene fits");
    let mut slot = None;
    let (mut rims, mut letters) = (Vec::new(), Vec::new());
    for cmd in SceneCmds::new(&scene).expect("the scene reads") {
        match cmd.expect("every command reads") {
            Cmd::Font { slot: next } => slot = Some(next),
            Cmd::Text { x, text, .. } => {
                let rim = crate::is_rim(slot.expect("a face is set"));
                let to = if rim { &mut rims } else { &mut letters };
                to.push((x, text.to_owned()));
            }
            _ => {}
        }
    }
    let one = |x: f32, letter: &str| (x, letter.to_owned());
    assert_eq!(letters, [one(86.0, "H"), one(100.0, "P"), one(114.0, "A")]);
    assert_eq!(rims, letters);
}

/// Losing the edge of a word is no reason to lose the page it stands on.
#[test]
fn letters_of_a_face_without_rims_stand_without_one_and_the_page_stays() {
    let mut buffers = buffers();
    let lettered = |buffers: &mut CanvasBuffers, face: FaceId| -> Vec<String> {
        let style = Text::new(face, 12.0, Theme::WHITE);
        let scene = buffers
            .scene(|c| c.rimmed_text(pt(50.0, 20.0), style, (1.5, Theme::BLACK), "KTST"))
            .expect("the page stays");
        let commands = SceneCmds::new(&scene).expect("the scene reads");
        let words = commands.filter_map(|cmd| match cmd.expect("every command reads") {
            Cmd::Text { text, .. } => Some(text.to_owned()),
            _ => None,
        });
        words.collect()
    };
    assert_eq!(lettered(&mut buffers, FaceId::Bold), ["KTST", "KTST"]);
    assert_eq!(buffers.rimless(), None);
    assert_eq!(lettered(&mut buffers, FaceId::Regular), ["KTST"]);
    assert_eq!(buffers.rimless(), Some(FaceId::Regular));
}

#[test]
fn what_lies_beneath_the_red_of_a_lost_value_shows_through_it() {
    let field = Rect::new(0.0, 0.0, 100.0, 80.0);
    let painted = |look: Lost| {
        let scene = buffers()
            .scene(|c| {
                c.lost(field, look, |c| c.fill(field, Theme::WHITE));
                c.fill(field, Theme::WHITE);
            })
            .expect("the scene fits");
        let commands = SceneCmds::new(&scene).expect("the scene reads");
        let colours = commands.filter_map(|cmd| match cmd.expect("every command reads") {
            Cmd::FillColor { color } | Cmd::Stroke { color, .. } => Some(color),
            _ => None,
        });
        colours.collect::<Vec<_>>()
    };
    let [dark, light] = [Rgba8::rgb(64, 0, 0), Rgba8::rgb(255, 191, 191)];
    let after = [Theme::RED, Theme::WHITE];
    assert_eq!(
        painted(Lost::INSTRUMENT),
        [&[dark, light], &after[..]].concat()
    );
    let [dark, light] = [Rgba8::rgb(102, 0, 0), Rgba8::rgb(255, 153, 153)];
    assert_eq!(painted(Lost::GAUGE), [&[dark, light], &after[..]].concat());
    // On a map the ground is not black.
    let on_ground = painted(Lost::ON_GROUND);
    assert!(
        on_ground
            .first()
            .is_some_and(|red| red.a < 255 && red.r > red.g)
    );
}
