//! Writes the rims of the faces: every letter grown all round by a share of its height. And
//! the letters to stand on them, which are the face's own in fewer pieces.
//!
//! `cargo run --release -p sim-glass --example build_rims` reads the faces in `assets/faces`
//! and writes `assets/faces/rims`. A rim advances and kerns as its letters do, so a run of it
//! lies beneath the same run of them.

#[path = "build_rims/grown.rs"]
mod grown;

use std::error::Error;
use std::path::Path;

use indicate_instrument_glyphs::typeface::{
    FaceDef, GlyphDef, Kern, Shape, TextStyle, Typeface, encode_face, encoded_len,
};
use sim_glass::{CONDENSED, FaceId, RIMS};

type AnyError = Box<dyn Error>;
/// A character, its advance and the contours of its rim, in font units.
type Glyph = (char, u16, Vec<Vec<[i16; 2]>>);

fn main() -> Result<(), AnyError> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/faces");
    std::fs::create_dir_all(assets.join("rims"))?;
    for (letters, file) in [
        (FaceId::Bold, "b612-bold"),
        (FaceId::Condensed, "b612-bold"),
    ] {
        let bytes = std::fs::read(assets.join(format!("{file}.idtf")))?;
        let face = Typeface::parse(&bytes)?;
        let (name, condense) = match letters {
            FaceId::Condensed => ("b612-condensed", CONDENSED),
            _ => (file, 1.0),
        };
        for share in RIMS {
            let id = format!("{name}-rim-{:03.0}", share * 1_000.0);
            let rim = rim(&face, condense, share, &id)?;
            std::fs::write(assets.join(format!("rims/{id}.idtf")), rim)?;
        }
    }
    let bytes = std::fs::read(assets.join("b612-bold.idtf"))?;
    let letters = rim(&Typeface::parse(&bytes)?, 1.0, 0.0, "b612-bold-lean")?;
    std::fs::write(assets.join("rims/b612-bold-lean.idtf"), letters)?;
    Ok(())
}

/// The rim of `face` narrowed to `condense`, `share` of its height wide. Its glyphs are as
/// wide as those of the face at full width, for a table that narrows both alike.
fn rim(face: &Typeface<'_>, condense: f32, share: f32, id: &str) -> Result<Vec<u8>, AnyError> {
    let style = TextStyle {
        condense,
        ..TextStyle::REGULAR
    };
    let mut glyphs: Vec<Glyph> = Vec::new();
    for glyph in face.glyphs() {
        let contours = grown::contours(face, style, glyph.ch, f64::from(share))?;
        glyphs.push((glyph.ch, glyph.advance, contours));
    }
    let borrowed: Vec<Vec<&[[i16; 2]]>> = glyphs
        .iter()
        .map(|(_, _, contours)| contours.iter().map(Vec::as_slice).collect())
        .collect();
    let defs: Vec<GlyphDef<'_>> = glyphs
        .iter()
        .zip(&borrowed)
        .map(|((ch, advance, _), contours)| GlyphDef {
            ch: *ch,
            alternate: 0,
            advance: *advance,
            shape: Shape::Outline(contours),
        })
        .collect();
    let mut kerning = Vec::new();
    for (left, ..) in &glyphs {
        for (right, ..) in &glyphs {
            let adjust = face.kerning(*left, *right);
            if adjust != 0 {
                kerning.push(Kern {
                    left: *left,
                    right: *right,
                    adjust,
                });
            }
        }
    }
    let def = FaceDef {
        id,
        units_per_em: face.units_per_em(),
        cap_height: face.cap_height(),
        ascender: face.ascender(),
        descender: face.descender(),
        default_pen: 0,
        alternates: &[],
        glyphs: &defs,
        kerning: &kerning,
    };
    let mut bytes = vec![0; encoded_len(&def)];
    let written = encode_face(&def, &mut bytes)?;
    bytes.truncate(written);
    Ok(bytes)
}
