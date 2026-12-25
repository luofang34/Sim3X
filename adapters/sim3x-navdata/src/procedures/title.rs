//! What a pilot calls an approach, from the way its identifier is coded.
//!
//! An identifier is a letter for the guidance, then the runway and a letter that tells
//! approaches to one runway apart (`I22L`, `R22LZ`, `R01-Z`). One that serves no runway
//! has a word and a letter (`VOR-A`), or a course flown by helicopters (`R027`).

use sim3x_avionics::navdata::ApproachGuidance;

/// The name of an approach.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ApproachName {
    pub(super) title: String,
    pub(super) runway: Option<String>,
    /// The guidance as far as the kind of approach tells it.
    pub(super) guidance: ApproachGuidance,
}

/// The name of the approach `ident`. `route_type` is its kind; an approach coded without a
/// final segment has none, and its identifier tells.
pub(super) fn approach(ident: &str, route_type: u8) -> ApproachName {
    let mut letters = ident.chars();
    let first = letters.next().unwrap_or_default();
    let rest = letters.as_str();
    let kind = match route_type {
        0 | b'A' => first,
        coded => char::from(coded),
    };
    let (word, guidance) = word(kind);
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let (number, tail) = rest.split_at_checked(digits).unwrap_or((rest, ""));
    match digits {
        1 | 2 => {
            let side = tail
                .chars()
                .next()
                .filter(|side| matches!(side, 'L' | 'R' | 'C'));
            let runway: String = number.chars().chain(side).collect();
            let variant = tail
                .strip_prefix(['L', 'R', 'C'])
                .unwrap_or(tail)
                .trim_start_matches('-');
            let title = if variant.is_empty() {
                format!("{word} {runway}")
            } else {
                format!("{word} {variant} {runway}")
            };
            ApproachName {
                title,
                runway: Some(runway),
                guidance,
            }
        }
        3 => ApproachName {
            title: format!("COPTER {word} {number}°"),
            runway: None,
            guidance,
        },
        _ => ApproachName {
            title: match rest.split_once('-') {
                Some((_, letter)) => format!("{word}-{letter}"),
                None => format!("{word} {rest}").trim_end().to_owned(),
            },
            runway: None,
            guidance,
        },
    }
}

/// What the charts call a kind of approach, and its guidance. The pack does not say which
/// satellite approaches have a glidepath, nor how steep one is, so none is claimed.
const fn word(kind: char) -> (&'static str, ApproachGuidance) {
    match kind {
        'I' => ("ILS", ApproachGuidance::Ils),
        'L' => ("LOC", ApproachGuidance::Localizer),
        'B' => ("LOC BC", ApproachGuidance::Localizer),
        'X' => ("LDA", ApproachGuidance::Localizer),
        'U' => ("SDF", ApproachGuidance::Localizer),
        'R' => ("RNAV (GPS)", ApproachGuidance::Lnav),
        'H' => ("RNAV (RNP)", ApproachGuidance::Lnav),
        'P' => ("GPS", ApproachGuidance::Lnav),
        'J' => ("GLS", ApproachGuidance::Lpv),
        'V' | 'S' => ("VOR", ApproachGuidance::Vor),
        'D' => ("VOR/DME", ApproachGuidance::Vor),
        'N' => ("NDB", ApproachGuidance::Ndb),
        'Q' => ("NDB/DME", ApproachGuidance::Ndb),
        'T' => ("TACAN", ApproachGuidance::Visual),
        _ => ("APPROACH", ApproachGuidance::Visual),
    }
}
