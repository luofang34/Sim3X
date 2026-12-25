//! The rows of the key of the descent.

use super::super::super::super::super::ArmedDescent;
use super::super::barred;
use super::*;
use Vertical::Profile;

/// The page of the autopilot's supplement with the note about vertical navigation.
const SUPPLEMENT: u16 = 21;

pub(super) const KEY: &[Row] = &[
    row(AfcsKey::VerticalNav, 303, no_air, NO_DATA),
    row(
        AfcsKey::VerticalNav,
        302,
        |m, _| m.vertical == Profile,
        Does::Changes(|m, _| m.vertical = Pitch),
    ),
    row(
        AfcsKey::VerticalNav,
        302,
        |m, _| m.descent_armed.is_some(),
        Does::Changes(|m, _| m.descent_armed = None),
    ),
    row(
        AfcsKey::VerticalNav,
        84,
        |m, _| matches!(m.vertical, Glidepath | Glideslope),
        refuses(DirectorRefusal::OnApproachPath),
    ),
    row(
        AfcsKey::VerticalNav,
        313,
        |_, f| !f.has(DescentAhead),
        Does::Refuses(Refusal::NoVerticalProfile),
    ),
    row(
        AfcsKey::VerticalNav,
        SUPPLEMENT,
        |_, f| barred(f) == Some(DirectorRefusal::OnGround),
        refuses(DirectorRefusal::OnGround),
    ),
    row(
        AfcsKey::VerticalNav,
        SUPPLEMENT,
        |_, f| barred(f) == Some(DirectorRefusal::SourceNotGps),
        refuses(DirectorRefusal::SourceNotGps),
    ),
    row(
        AfcsKey::VerticalNav,
        SUPPLEMENT,
        |_, f| barred(f) == Some(DirectorRefusal::CourseHeld),
        refuses(DirectorRefusal::CourseHeld),
    ),
    row(
        AfcsKey::VerticalNav,
        SUPPLEMENT,
        |_, f| barred(f) == Some(DirectorRefusal::PastFinalFix),
        refuses(DirectorRefusal::PastFinalFix),
    ),
    row(
        AfcsKey::VerticalNav,
        313,
        |_, f| !f.has(Position),
        Does::Refuses(Refusal::NoVerticalProfile),
    ),
    row(
        AfcsKey::VerticalNav,
        84,
        |m, f| !f.has(FreeDescent) && m.lateral != Gps,
        refuses(DirectorRefusal::NotOnGps),
    ),
    row(
        AfcsKey::VerticalNav,
        313,
        always,
        Does::Changes(|m, _| (m.director, m.descent_armed) = (true, Some(ArmedDescent::InScale))),
    ),
];
