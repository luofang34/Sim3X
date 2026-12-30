use sim3x_lines::{Latitude, Longitude};

use super::*;

fn lines(lat: f64, lon: f64, format: PositionFormat) -> Option<[Text<GRID_LINE>; 2]> {
    let lat = Latitude::new(lat).unwrap();
    let lon = Longitude::new(lon).unwrap();
    super::format(lat, lon, format)
}

#[test]
fn utm_and_mgrs_format_known_locations_and_reject_poles() {
    // Seattle Space Needle: 47.6205 N, 122.3493 W -> Zone 10T ~548870E 5274327N
    let [u1, u2] = lines(47.6205, -122.3493, PositionFormat::Utm).unwrap();
    assert!(
        u1.as_str().starts_with("10T 5488") && u1.as_str().ends_with('E'),
        "{}",
        u1.as_str()
    );
    assert!(
        u2.as_str().starts_with("52743") && u2.as_str().ends_with('N'),
        "{}",
        u2.as_str()
    );
    let [m1, m2] = lines(47.6205, -122.3493, PositionFormat::Mgrs).unwrap();
    assert_eq!(m1.as_str(), "10T ET");
    assert!(
        m2.as_str().starts_with("488") && m2.as_str().contains(" 743"),
        "{}",
        m2.as_str()
    );
    // Norway exception: Bergen 60.39 N, 5.32 E -> Zone 32V
    let [n1, _] = lines(60.39, 5.32, PositionFormat::Utm).unwrap();
    assert!(n1.as_str().starts_with("32V "), "{}", n1.as_str());
    // Polar latitudes fall back to lat/lon.
    assert_eq!(lines(85.0, 0.0, PositionFormat::Utm), None);
    assert_eq!(lines(-81.0, 0.0, PositionFormat::Mgrs), None);
}

#[test]
fn british_irish_and_swiss_grids_format_inside_and_fall_back_outside() {
    // Trafalgar Square, London: TQ 300 804
    let [b1, b2] = lines(51.508_039, -0.128_069, PositionFormat::British).unwrap();
    assert_eq!(b1.as_str(), "TQ");
    assert!(
        b2.as_str().starts_with("300") && b2.as_str().contains(" 804"),
        "{}",
        b2.as_str()
    );
    assert_eq!(lines(47.62, -122.35, PositionFormat::British), None);

    // GPO Dublin: O 15902 34625 (TM65 Irish Grid)
    let [i1, i2] = lines(53.349_379, -6.260_288, PositionFormat::Irish).unwrap();
    assert_eq!(i1.as_str(), "O");
    assert!(
        i2.as_str().starts_with("159") && i2.as_str().contains(" 346"),
        "{}",
        i2.as_str()
    );
    assert_eq!(lines(47.62, -122.35, PositionFormat::Irish), None);

    // Old Bern Observatory: CH1903 Y=600000, X=200000
    let [s1, s2] = lines(46.951_082_8, 7.438_632_4, PositionFormat::Swiss).unwrap();
    assert_eq!(s1.as_str(), "600000 E");
    assert_eq!(s2.as_str(), "200000 N");
    assert_eq!(lines(47.62, -122.35, PositionFormat::Swiss), None);
}

// NSY-041, NSY-042
#[test]
fn written_angle_pair_formats_grid_and_falls_back_outside_region() {
    use crate::place::WrittenAngle;
    let show = |angle: WrittenAngle| {
        let mut buf = Buf::new();
        write!(buf, "{angle}").unwrap();
        buf
    };
    fn as_str(buf: &Buf) -> &str {
        core::str::from_utf8(&buf.bytes[..buf.len]).unwrap()
    }
    let bern = (
        Latitude::new(46.951_082_8).unwrap(),
        Longitude::new(7.438_632_4).unwrap(),
    );
    let [e, n] = WrittenAngle::pair(bern.0, bern.1, PositionFormat::Swiss);
    let (eb, nb) = (show(e), show(n));
    assert_eq!((as_str(&eb), as_str(&nb)), ("600000 E", "200000 N"));
    let outside = (
        Latitude::new(45.0).unwrap(),
        Longitude::new(-122.0).unwrap(),
    );
    let [lat, lon] = WrittenAngle::pair(outside.0, outside.1, PositionFormat::Swiss);
    let (latb, lonb) = (show(lat), show(lon));
    assert_eq!(
        (as_str(&latb), as_str(&lonb)),
        ("N45\u{b0}00.00'", "W122\u{b0}00.00'")
    );
}
