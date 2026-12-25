//! The records of the off-route altitudes, in the columns of the published file.

use super::OffRoute;

/// A record of thirty squares from `corner` on: `UNK` but for the first ones.
fn record(corner: &str, first: &[&str]) -> String {
    let unknown = std::iter::repeat_n("UNK", 30 - first.len());
    let altitudes: String = first.iter().copied().chain(unknown).collect();
    format!("S   AS       {corner}          {altitudes}   000912610\r\n")
}

#[test]
fn each_square_has_the_altitude_of_its_column() {
    let text = [
        "HDR01FAACIFP18      001P013203974912610\r\n".to_owned(),
        record("N39W090", &["023", "UNK", "168"]),
        record("S14W180", &["044"]),
        record("N51E150", &["UNK", "009"]),
    ]
    .concat();
    let read = OffRoute::read(text.as_bytes());
    assert_eq!(read.of([39, -90]), Some(2_300.0));
    assert_eq!(read.of([39, -89]), None, "nobody has published one");
    assert_eq!(read.of([39, -88]), Some(16_800.0));
    assert_eq!(read.of([-14, -180]), Some(4_400.0));
    assert_eq!(read.of([51, 151]), Some(900.0));
    assert_eq!(read.squares.len(), 4);
}

#[test]
fn a_record_goes_on_beyond_the_180th_meridian() {
    let altitudes = ["010"; 30];
    let read = OffRoute::read(record("N52E170", &altitudes).as_bytes());
    assert_eq!(read.squares.len(), 30);
    assert!(read.of([52, 179]).is_some() && read.of([52, -180]).is_some());
    assert!(read.of([52, -161]).is_some() && read.of([52, -160]).is_none());
}

#[test]
fn what_is_cut_off_or_of_another_kind_has_no_squares() {
    let whole = record("N39W090", &["023", "024"]);
    let cut = OffRoute::read(&whole.as_bytes()[..35]);
    assert_eq!(cut.of([39, -90]), Some(2_300.0));
    assert_eq!(cut.of([39, -89]), None);
    let other = whole.replacen("AS", "AP", 1);
    assert!(OffRoute::read(other.as_bytes()).squares.is_empty());
}
