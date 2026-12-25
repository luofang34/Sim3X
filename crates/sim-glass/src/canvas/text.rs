//! Lettering: where a run sits, what it is made of, and the claim a numeral carries.

use indicate_instrument_scene::{Anchor, FaceSlot, HAlign, Rgba8, VAlign};
use indicate_instrument_state::GroupId;

use super::Canvas;
use crate::{FaceId, GlassError, Point};

/// Which part of a run its point names, across.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    /// The left end.
    Left,
    /// The middle.
    #[default]
    Centre,
    /// The right end.
    Right,
}

/// How a run is lettered. The point a run is drawn at is on its middle line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Text {
    /// The face.
    pub face: FaceId,
    /// The cap height, pixels.
    pub size: f32,
    /// The colour.
    pub colour: Rgba8,
    /// Which part of the run its point names.
    pub align: Align,
    /// The state group a numeral reports. A panel that is held to Indicate's provenance
    /// rules claims every numeral; a page's text claims nothing.
    pub group: Option<GroupId>,
    /// The width of the cell in whose middle each letter stands, pixels, or zero where the
    /// letters stand as the face has them.
    pub cell: f32,
}

impl Text {
    /// Centred lettering of `face` at the cap height `size`.
    #[must_use]
    pub const fn new(face: FaceId, size: f32, colour: Rgba8) -> Self {
        Self {
            face,
            size,
            colour,
            align: Align::Centre,
            group: None,
            cell: 0.0,
        }
    }

    /// The same lettering with each letter in a cell `width` wide.
    #[must_use]
    pub const fn in_cells(self, width: f32) -> Self {
        Self {
            cell: width,
            ..self
        }
    }

    /// The same lettering, its point naming the run's left end.
    #[must_use]
    pub const fn left(self) -> Self {
        Self {
            align: Align::Left,
            ..self
        }
    }

    /// The same lettering, its point naming the run's right end.
    #[must_use]
    pub const fn right(self) -> Self {
        Self {
            align: Align::Right,
            ..self
        }
    }

    /// The same lettering claimed for `group`.
    #[must_use]
    pub const fn of(self, group: GroupId) -> Self {
        Self {
            group: Some(group),
            ..self
        }
    }

    /// The same lettering in `colour`.
    #[must_use]
    pub const fn coloured(self, colour: Rgba8) -> Self {
        Self { colour, ..self }
    }

    /// The same lettering at the cap height `size`.
    #[must_use]
    pub const fn sized(self, size: f32) -> Self {
        Self { size, ..self }
    }
}

impl Canvas<'_> {
    /// Letters `text` with the middle of its capitals at `at`. A character the face lacks
    /// is lettered `?`.
    pub fn text(&mut self, at: Point, style: Text, text: &str) {
        self.letter(at, (style, style.face.slot()), text);
    }

    /// Letters `text` in the face of `slot`, which has the letters of `style`'s own.
    fn letter(&mut self, at: Point, (style, slot): (Text, FaceSlot), text: &str) {
        if text.is_empty() {
            return;
        }
        if style.cell > 0.0 {
            return self.letter_in_cells(at, (style, slot), text);
        }
        let known;
        let text = if text.chars().all(|ch| self.faces.has(style.face, ch)) {
            text
        } else {
            known = self.replaced(style.face, text);
            &known
        };
        self.set_face(slot);
        self.set_fill(style.colour);
        let anchor = Anchor {
            h: match style.align {
                Align::Left => HAlign::Left,
                Align::Centre => HAlign::Center,
                Align::Right => HAlign::Right,
            },
            v: VAlign::Middle,
        };
        self.write(|w| match style.group {
            Some(group) => w.text_attributed(group.to_u8(), at.x, at.y, style.size, anchor, text),
            None => w.text(at.x, at.y, style.size, anchor, text),
        });
    }

    fn letter_in_cells(&mut self, at: Point, (style, slot): (Text, FaceSlot), text: &str) {
        let whole = self.width(style, text);
        let mut middle = style.cell / 2.0
            + match style.align {
                Align::Left => at.x,
                Align::Centre => at.x - whole / 2.0,
                Align::Right => at.x - whole,
            };
        let one = Text {
            align: Align::Centre,
            cell: 0.0,
            ..style
        };
        for ch in text.chars() {
            let at = crate::pt(middle, at.y);
            self.letter(at, (one, slot), ch.encode_utf8(&mut [0; 4]));
            middle += style.cell;
        }
    }

    /// Letters `text` as [`Self::text`] does, with an edge `width` wide in `edge` round each
    /// letter, so it reads over anything. In a face that has no rims the letters stand
    /// without one, and [`CanvasBuffers::rimless`](super::CanvasBuffers::rimless) names it:
    /// a word that is harder to read is no reason to lose the page.
    pub fn rimmed_text(&mut self, at: Point, style: Text, (width, edge): (f32, Rgba8), text: &str) {
        let Some([rim, letters]) = style.face.rim(width / style.size) else {
            *self.rimless = Some(style.face);
            self.text(at, style, text);
            return;
        };
        let beneath = Text {
            group: None,
            ..style.coloured(edge)
        };
        self.letter(at, (beneath, rim), text);
        self.letter(at, (style, letters), text);
    }

    /// Letters `text` with an edge of the colour `edge`, so that it reads on any ground. Only
    /// a face with an edge ([`FaceId::edge`]) has one.
    pub fn edged_text(&mut self, at: Point, style: Text, edge: Rgba8, text: &str) {
        let whole = self.width(style, text);
        let left = match style.align {
            Align::Left => at.x,
            Align::Centre => at.x - whole / 2.0,
            Align::Right => at.x - whole,
        };
        if let Some(face) = style.face.edge() {
            // The broader stroke takes more room, so each character stands by itself round
            // the middle of the one it is the edge of.
            let under = Text {
                face,
                align: Align::Centre,
                group: None,
                cell: 0.0,
                ..style.coloured(edge)
            };
            for (start, ch) in text.char_indices() {
                let mut buffer = [0_u8; 4];
                let one: &str = ch.encode_utf8(&mut buffer);
                let to_its_end = text.get(..start + ch.len_utf8()).unwrap_or(text);
                let end = self.width(style, to_its_end);
                let middle = left + end - self.width(style, one) / 2.0;
                self.text(crate::pt(middle, at.y), under, one);
            }
        }
        self.text(crate::pt(left, at.y), style.left(), text);
    }

    fn replaced(&self, face: FaceId, text: &str) -> String {
        text.chars()
            .map(|ch| if self.faces.has(face, ch) { ch } else { '?' })
            .collect()
    }

    /// The width `text` takes in `style`, pixels.
    pub fn width(&mut self, style: Text, text: &str) -> f32 {
        if style.cell > 0.0 {
            return style.cell * text.chars().count() as f32;
        }
        let known = self.replaced(style.face, text);
        match self.faces.width(style.face, style.size, &known) {
            Ok(width) => width,
            Err(refused) => {
                self.note(Err(GlassError::from(refused)));
                0.0
            }
        }
    }

    /// Letters the runs one after another on one line, the point of the first naming the
    /// whole line's left end, middle or right end.
    pub fn runs(&mut self, at: Point, align: Align, runs: &[(Text, &str)]) {
        let widths: Vec<f32> = runs
            .iter()
            .map(|(style, text)| self.width(*style, text))
            .collect();
        let whole: f32 = widths.iter().sum();
        let mut x = match align {
            Align::Left => at.x,
            Align::Centre => at.x - whole / 2.0,
            Align::Right => at.x - whole,
        };
        let tallest = runs
            .iter()
            .fold(0.0_f32, |tall, (style, _)| tall.max(style.size));
        for ((style, text), width) in runs.iter().zip(widths) {
            // Smaller runs stand on the line of the tallest, as a unit does beside its value.
            let y = at.y + (tallest - style.size) / 2.0;
            self.text(crate::pt(x, y), style.left(), text);
            x += width;
        }
    }

    /// Letters `text` in no more than `width`, shrinking it to fit.
    pub fn text_within(&mut self, at: Point, style: Text, width: f32, text: &str) {
        let natural = self.width(style, text);
        let size = if natural > width && natural > 0.0 {
            style.size * width / natural
        } else {
            style.size
        };
        self.text(at, style.sized(size), text);
    }
}
