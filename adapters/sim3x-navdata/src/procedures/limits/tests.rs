use sim3x_avionics::navdata::AltitudeLimit::{At, AtOrAbove, AtOrBelow, Between};

use super::both;

#[test]
fn of_two_limits_at_a_fix_both_are_kept() {
    for (one, other, kept) in [
        (AtOrAbove(5_000.0), AtOrAbove(4_000.0), AtOrAbove(5_000.0)),
        (AtOrBelow(5_000.0), AtOrBelow(4_000.0), AtOrBelow(4_000.0)),
        (
            AtOrAbove(4_000.0),
            AtOrBelow(5_000.0),
            Between(4_000.0, 5_000.0),
        ),
        (AtOrAbove(5_000.0), AtOrBelow(5_000.0), At(5_000.0)),
        (
            Between(3_700.0, 5_000.0),
            AtOrBelow(5_000.0),
            Between(3_700.0, 5_000.0),
        ),
        (AtOrAbove(4_000.0), At(5_000.0), At(5_000.0)),
    ] {
        assert_eq!(both(Some(one), Some(other)), Some(kept));
        assert_eq!(both(Some(other), Some(one)), Some(kept));
        assert_eq!(both(Some(one), None), Some(one));
        assert_eq!(both(None, Some(one)), Some(one));
    }
    assert_eq!(both(None, None), None);
}

#[test]
fn of_limits_that_exclude_each_other_the_later_counts() {
    let (above, exact) = (Some(AtOrAbove(5_000.0)), Some(At(4_000.0)));
    assert_eq!(both(above, exact), exact);
    assert_eq!(both(exact, above), above);
}
