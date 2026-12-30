//! The line each class of airspace is drawn with.

use sim_glass::Rgba8;

use avionics_base::navdata::AirspaceClass;

use super::super::super::super::symbols::Ground;
use super::super::super::chart_frame::Pattern;

/// The pattern of an airspace's line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Edge {
    Solid,
    Dashed(Pattern),
    /// Thin, and thick at every [`SWELLING`].
    Swelling,
    /// Blocks beside one another.
    Blocks,
    /// With teeth toward the inside.
    Toothed,
    /// Separate upturned T, their stems toward the inside.
    Tees,
    /// Fine ticks beside one another.
    Ticks,
}

/// How the line of a class is drawn: its pattern, its width and its colour, and on coloured
/// ground the darker line beneath it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Line {
    pub(super) edge: Edge,
    pub(super) width: f32,
    pub(super) colour: Rgba8,
    pub(super) beneath: Option<Rgba8>,
}

/// Dashes long enough to tell from the blocks of an alert area.
const LONG_DASHES: Pattern = Pattern {
    mark: 12.0,
    step: 16.0,
};
/// Dashes with hardly a gap between them.
const TIGHT_DASHES: Pattern = Pattern {
    mark: 7.0,
    step: 8.4,
};
/// Dashes as fine as dots.
const FINE_DASHES: Pattern = Pattern {
    mark: 4.0,
    step: 6.4,
};
/// Where a swelling line is thick.
pub(super) const SWELLING: Pattern = Pattern {
    mark: 11.0,
    step: 17.0,
};

/// The line of `class` on a map with `ground`.
pub(super) const fn line_of(class: AirspaceClass, ground: Ground) -> Line {
    match ground {
        Ground::Coloured => on_coloured(class),
        Ground::White => on_white(class),
    }
}

const fn on_coloured(class: AirspaceClass) -> Line {
    use AirspaceClass as Class;
    const DARK_BLUE: Rgba8 = Rgba8::rgb(40, 56, 128);
    const DARK_PURPLE: Rgba8 = Rgba8::rgb(72, 40, 80);
    // These two are those of the screens of 190-02472-00 Rev. F, section 5.4. Its tables, which
    // the others are from, are made for print.
    const BLUE: Rgba8 = Rgba8::rgb(120, 120, 240);
    const SKY: Rgba8 = Rgba8::rgb(120, 176, 248);
    const PURPLE: Rgba8 = Rgba8::rgb(170, 116, 196);
    const LILAC: Rgba8 = Rgba8::rgb(214, 180, 224);
    const PLUM: Rgba8 = Rgba8::rgb(150, 98, 168);
    let (edge, width, colour, beneath) = match class {
        Class::B | Class::E => (Edge::Solid, 2.6, BLUE, DARK_BLUE),
        Class::A | Class::C => (Edge::Solid, 2.6, PURPLE, DARK_PURPLE),
        Class::D => (Edge::Dashed(LONG_DASHES), 2.6, SKY, DARK_BLUE),
        Class::ModeCVeil => (Edge::Solid, 1.2, PURPLE, DARK_PURPLE),
        Class::RadarService => (Edge::Solid, 2.6, LILAC, DARK_PURPLE),
        Class::Military => (Edge::Toothed, 1.6, PURPLE, DARK_PURPLE),
        Class::Alert => (Edge::Blocks, 3.0, BLUE, DARK_BLUE),
        Class::Restricted | Class::Prohibited | Class::Warning => {
            (Edge::Toothed, 1.6, BLUE, DARK_BLUE)
        }
        Class::Radar => (Edge::Dashed(FINE_DASHES), 1.4, PURPLE, DARK_PURPLE),
        Class::TrafficZone => (Edge::Dashed(TIGHT_DASHES), 2.8, PURPLE, DARK_PURPLE),
        Class::MilitaryZone => (Edge::Dashed(TIGHT_DASHES), 2.8, BLUE, DARK_BLUE),
        Class::Identification => (Edge::Swelling, 1.4, PURPLE, DARK_PURPLE),
        Class::Other | Class::EuroAirway => (Edge::Blocks, 3.0, PLUM, DARK_PURPLE),
    };
    Line {
        edge,
        width,
        colour,
        beneath: Some(beneath),
    }
}

/// On the white of a map for flight by instruments the lines are thin and plain, so that
/// the airways stand out.
const fn on_white(class: AirspaceClass) -> Line {
    use AirspaceClass as Class;
    const BLUE: Rgba8 = Rgba8::rgb(92, 118, 196);
    const PALE_BLUE: Rgba8 = Rgba8::rgb(132, 150, 212);
    const BROWN: Rgba8 = Rgba8::rgb(134, 106, 92);
    const LILAC: Rgba8 = Rgba8::rgb(164, 124, 188);
    let (edge, width, colour) = match class {
        Class::B | Class::E => (Edge::Solid, 2.4, BLUE),
        Class::A | Class::C | Class::RadarService => (Edge::Solid, 1.4, PALE_BLUE),
        Class::D => (Edge::Dashed(LONG_DASHES), 1.4, PALE_BLUE),
        Class::Military => (Edge::Tees, 1.2, BROWN),
        Class::Alert => (Edge::Ticks, 1.5, BROWN),
        Class::Restricted | Class::Prohibited | Class::Warning => (Edge::Tees, 1.2, BLUE),
        Class::Radar => (Edge::Dashed(FINE_DASHES), 1.2, BROWN),
        Class::TrafficZone | Class::MilitaryZone => (Edge::Dashed(LONG_DASHES), 1.4, BROWN),
        Class::ModeCVeil | Class::Identification | Class::Other | Class::EuroAirway => {
            (Edge::Ticks, 1.5, LILAC)
        }
    };
    Line {
        edge,
        width,
        colour,
        beneath: None,
    }
}
