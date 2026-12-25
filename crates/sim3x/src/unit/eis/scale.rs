//! The shapes that a gauge of the strip and of the engine page is made of: bands darker
//! toward their edges, the white line of a scale with a mark at each end, and pointers.

use sim_glass::{Canvas, PageCaps, Point, Rect, Rgba8, Theme, polar, pt};

use sim3x_avionics::aircraft::{BandKind, Gauge};

use super::super::style::bold;

/// How wide a band is, across.
pub(crate) const BAND: f32 = 9.0;
/// The white line that a scale stands on, and that a dial is ringed with.
pub(crate) const LINE: f32 = 1.4;
/// How far the mark at an end of a scale reaches, across the scale: beyond the band on the
/// side of its one pointer, and to both sides of it where pointers come from both.
const END: [f32; 2] = [13.0, 24.0];
/// A pointer: from its tip to its base, half its base, and half its blunt tip.
const POINTER: [f32; 3] = [17.0, 9.0, 1.5];
/// How much of its colour a band has at its edges, and how much of its width it takes from
/// there to all of it.
const SHADE: [f32; 2] = [0.66, 0.33];

/// Colour of a band. A range that is neither good nor bad has none.
pub(crate) const fn band_colour(kind: BandKind) -> Option<Rgba8> {
    match kind {
        BandKind::Normal => Some(Theme::GREEN),
        BandKind::Caution => Some(Theme::YELLOW),
        BandKind::Warning => Some(Theme::RED),
        BandKind::Plain => None,
    }
}

/// The colours of a band at its edges and along its middle.
fn darker_at_edges(colour: Rgba8) -> [Rgba8; 2] {
    let [part, _] = SHADE;
    [Theme::mix(Theme::BLACK, colour, part), colour]
}

/// The shades between the edges of a band `wide` across and its middle, each with how far in
/// it begins.
fn shades([edge, middle]: [Rgba8; 2], wide: f32) -> impl Iterator<Item = (f32, Rgba8)> {
    let [_, part] = SHADE;
    let deep = wide * part;
    let steps = deep.ceil().max(1.0) as u16;
    (0..=steps).map(move |step| {
        let inward = f32::from(step) / f32::from(steps);
        (inward * deep, Theme::mix(edge, middle, inward))
    })
}

/// A band that rises, darker toward its left and right.
pub(crate) fn upright(c: &mut Canvas<'_>, r: Rect, colour: Rgba8) {
    column(c, r, darker_at_edges(colour));
}

/// A column with one colour at its left and right and another along its middle.
pub(crate) fn column(c: &mut Canvas<'_>, r: Rect, colours: [Rgba8; 2]) {
    for (inward, shade) in shades(colours, r.w) {
        let part = Rect::new(r.x + inward, r.y, r.w - inward * 2.0, r.h);
        c.fill(part, shade);
    }
}

/// A band along a line, darker toward its top and foot.
fn level(c: &mut Canvas<'_>, r: Rect, colour: Rgba8) {
    for (inward, shade) in shades(darker_at_edges(colour), r.h) {
        let part = Rect::new(r.x, r.y + inward, r.w, r.h - inward * 2.0);
        c.fill(part, shade);
    }
}

/// The bands of a dial and the white ring around them. `angle` tells where a value is.
pub(super) fn dial(
    c: &mut Canvas<'_>,
    centre: Point,
    radius: f32,
    gauge: &Gauge,
    angle: impl Fn(f64) -> f32,
) {
    let outer = radius - LINE;
    for band in &gauge.bands {
        let Some(colour) = band_colour(band.kind) else {
            continue;
        };
        let ends = [angle(band.from), angle(band.to)];
        for (inward, shade) in shades(darker_at_edges(colour), BAND) {
            let radii = [outer - inward, outer - BAND + inward];
            c.polygon(&segment(centre, radii, ends), shade);
        }
    }
    let ends = [angle(gauge.low), angle(gauge.high)];
    c.polygon(&segment(centre, [radius, outer], ends), Theme::WHITE);
}

/// The corners of a part of a ring with square ends.
fn segment(centre: Point, [outer, inner]: [f32; 2], [from, to]: [f32; 2]) -> Vec<Point> {
    const STEP: f32 = 0.05;
    let steps = ((to - from) / STEP).ceil().max(1.0) as u16;
    let along = |step: u16| from + (to - from) * f32::from(step) / f32::from(steps);
    let there = (0..=steps).map(|step| polar(centre, outer, along(step)));
    let back = (0..=steps).rev();
    there
        .chain(back.map(|step| polar(centre, inner, along(step))))
        .collect()
}

/// Which way a straight scale runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Run {
    /// From left to right.
    Level,
    /// From the foot to the top.
    Upright,
}

/// A straight scale. The white line runs along its foot, or beneath its bands where values
/// point at it from both sides.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scale {
    /// The bands' place.
    pub(crate) band: Rect,
    pub(crate) run: Run,
    /// Whether values point at it from both sides.
    pub(crate) both: bool,
}

impl Scale {
    /// Where `value` is along the scale.
    pub(crate) fn at(&self, gauge: &Gauge, value: f64) -> f32 {
        let part = gauge.fraction(value) as f32;
        match self.run {
            Run::Level => self.band.x + self.band.w * part,
            Run::Upright => self.band.bottom() - self.band.h * part,
        }
    }

    /// The mark or the part of the scale from `from` to `to` along it, and across it from
    /// `near`, the side of the first pointer, to `far`.
    fn part(&self, [from, to]: [f32; 2], [near, far]: [f32; 2]) -> Rect {
        let (start, long) = (from.min(to), (to - from).abs());
        match self.run {
            Run::Level => Rect::new(start, self.band.y + near, long, far - near),
            Run::Upright => Rect::new(self.band.x + near, start, far - near, long),
        }
    }

    /// Its line, its marks and its bands.
    pub(crate) fn draw(&self, c: &mut Canvas<'_>, gauge: &Gauge) {
        let ends = [self.at(gauge, gauge.low), self.at(gauge, gauge.high)];
        let [single, double] = END;
        let across = if self.both {
            let beyond = (double - BAND) / 2.0;
            [-beyond, BAND + beyond]
        } else {
            [BAND + LINE - single, BAND + LINE]
        };
        let line = if self.both {
            [(BAND - LINE) / 2.0, (BAND + LINE) / 2.0]
        } else {
            [BAND, BAND + LINE]
        };
        c.fill(self.part(ends, line), Theme::WHITE);
        // A scale that tells what flows in from what flows out is marked where neither does.
        let zero = (gauge.low < 0.0 && gauge.high > 0.0).then(|| self.at(gauge, 0.0));
        if let Some(zero) = zero {
            let mark = [zero - LINE / 2.0, zero + LINE / 2.0];
            c.fill(self.part(mark, [-4.0, BAND + 4.0]), Theme::WHITE);
        }
        for band in &gauge.bands {
            if let Some(colour) = band_colour(band.kind) {
                let along = [self.at(gauge, band.from), self.at(gauge, band.to)];
                let place = self.part(along, [0.0, BAND]);
                match self.run {
                    Run::Level => level(c, place, colour),
                    Run::Upright => upright(c, place, colour),
                }
            }
        }
        for end in ends {
            c.fill(
                self.part([end - LINE / 2.0, end + LINE / 2.0], across),
                Theme::WHITE,
            );
        }
    }

    /// The pointer at `value`, from the near side or from the far one, with a letter in it.
    pub(crate) fn point(
        &self,
        c: &mut Canvas<'_>,
        (gauge, value): (&Gauge, f64),
        far: bool,
        (body, letter): (Rgba8, &str),
    ) {
        c.edged_polygon(&self.pointer((gauge, value), far), body, 1.0, Theme::BLACK);
        if !letter.is_empty() {
            let inward = if far { -5.5 } else { 5.5 };
            let at = self.place(self.at(gauge, value), self.base(far) + inward);
            let style = bold(PageCaps::UNIT, Theme::BLACK);
            c.text(at, style, letter);
        }
    }

    /// The hollow pointer at a value that was reached, from the near side or from the far one.
    pub(crate) fn hollow(
        &self,
        c: &mut Canvas<'_>,
        (gauge, value): (&Gauge, f64),
        far: bool,
        colour: Rgba8,
    ) {
        let corners = self.pointer((gauge, value), far);
        c.outline(&corners, 4.0, Theme::BLACK);
        c.outline(&corners, 2.0, colour);
    }

    /// How far across the scale the tip of a pointer is.
    const fn tip(&self) -> f32 {
        if self.both { BAND / 2.0 } else { BAND }
    }

    /// How far across the scale the base of a pointer is.
    const fn base(&self, far: bool) -> f32 {
        let [long, ..] = POINTER;
        if far {
            self.tip() + long
        } else {
            self.tip() - long
        }
    }

    /// The place so far along the scale and across it.
    const fn place(&self, along: f32, across: f32) -> Point {
        match self.run {
            Run::Level => pt(along, self.band.y + across),
            Run::Upright => pt(self.band.x + across, along),
        }
    }

    /// The corners of a pointer.
    fn pointer(&self, (gauge, value): (&Gauge, f64), far: bool) -> [Point; 4] {
        let [_, half, blunt] = POINTER;
        let (tip, base) = (self.tip(), self.base(far));
        let along = self.at(gauge, value);
        [
            self.place(along - blunt, tip),
            self.place(along - half, base),
            self.place(along + half, base),
            self.place(along + blunt, tip),
        ]
    }

    /// The part of the scale that belongs to value `index` of `count`, wherever its pointer
    /// may be.
    pub(crate) fn share(&self, index: u8, count: usize) -> Rect {
        let [long, ..] = POINTER;
        let part = self.band.w / count as f32;
        let gap = if count > 1 { 3.0 } else { 0.0 };
        let left = self.band.x + part * f32::from(index) + gap;
        let top = self.band.y + BAND - long;
        Rect::new(left, top, part - gap * 2.0, long + LINE)
    }
}
