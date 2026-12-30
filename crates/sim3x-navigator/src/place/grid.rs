//! Geodetic grid formatting for British, Irish, Swiss, MGRS, and UTM position formats (NSY-041).
//!
//! Outside a grid's coverage region, [`format`] returns `None` so callers fall back to degrees and
//! decimal minutes (`NSY-042`).

#[cfg(test)]
mod tests;

use core::fmt::Write as _;

use libm::{atan2, cos, floor, sin, sqrt, tan};
use sim3x_lines::{Latitude, Longitude};

use crate::text::Text;
use crate::units::PositionFormat;

/// Maximum length of one formatted grid line.
pub(crate) const GRID_LINE: usize = 16;

const DEG_TO_RAD: f64 = core::f64::consts::PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / core::f64::consts::PI;

const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;

const AIRY1830_A: f64 = 6_377_563.396;
const AIRY1830_F: f64 = 1.0 / 299.324_964_6;

const AIRY_MOD_A: f64 = 6_377_340.189;
const AIRY_MOD_F: f64 = 1.0 / 299.324_964_6;

const UTM_BANDS: &[u8] = b"CDEFGHJKLMNPQRSTUVWX";
const MGRS_COLS: [&[u8]; 3] = [b"ABCDEFGH", b"JKLMNPQR", b"STUVWXYZ"];
const MGRS_ROWS: &[u8] = b"ABCDEFGHJKLMNPQRSTUV";
const GRID_LETTERS: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVWXYZ";

struct Ellipsoid {
    a: f64,
    f: f64,
}

impl Ellipsoid {
    const WGS84: Self = Self {
        a: WGS84_A,
        f: WGS84_F,
    };
    const AIRY1830: Self = Self {
        a: AIRY1830_A,
        f: AIRY1830_F,
    };
    const AIRY_MOD: Self = Self {
        a: AIRY_MOD_A,
        f: AIRY_MOD_F,
    };

    fn b(&self) -> f64 {
        self.a * (1.0 - self.f)
    }

    fn e2(&self) -> f64 {
        2.0 * self.f - self.f * self.f
    }
}

struct Helmert {
    tx: f64,
    ty: f64,
    tz: f64,
    rx_sec: f64,
    ry_sec: f64,
    rz_sec: f64,
    s_ppm: f64,
}

/// WGS84 -> OSGB36 (inverse of standard OSGB36 -> WGS84 transform).
const WGS84_TO_OSGB36: Helmert = Helmert {
    tx: -446.448,
    ty: 125.157,
    tz: -542.060,
    rx_sec: -0.1502,
    ry_sec: -0.2470,
    rz_sec: -0.8421,
    s_ppm: 20.4894,
};

/// WGS84 -> TM65 / Ireland 1965 (inverse of standard TM65 -> WGS84 transform).
const WGS84_TO_TM65: Helmert = Helmert {
    tx: -482.530,
    ty: 130.596,
    tz: -564.557,
    rx_sec: 1.042,
    ry_sec: 0.214,
    rz_sec: 0.631,
    s_ppm: -8.150,
};

struct TmParams {
    lat0_deg: f64,
    lon0_deg: f64,
    k0: f64,
    e0: f64,
    n0: f64,
    ellipsoid: Ellipsoid,
}

/// Formats `(latitude, longitude)` into two display lines for grid `format`, or returns `None`
/// when `format` is lat/lon or the position lies outside the grid's coverage region.
pub(crate) fn format(
    latitude: Latitude,
    longitude: Longitude,
    format: PositionFormat,
) -> Option<[Text<GRID_LINE>; 2]> {
    let lat = latitude.get();
    let lon = longitude.get();
    match format {
        PositionFormat::Degrees | PositionFormat::Minutes | PositionFormat::Seconds => None,
        PositionFormat::Utm => utm(lat, lon),
        PositionFormat::Mgrs => mgrs(lat, lon),
        PositionFormat::British => british(lat, lon),
        PositionFormat::Irish => irish(lat, lon),
        PositionFormat::Swiss => swiss(lat, lon),
    }
}

fn utm(lat: f64, lon: f64) -> Option<[Text<GRID_LINE>; 2]> {
    let (zone, band, easting, northing) = project_utm(lat, lon)?;
    let east = floor(easting + 0.5) as i64;
    let north = floor(northing + 0.5) as i64;
    let mut line1 = Buf::new();
    let mut line2 = Buf::new();
    write!(line1, "{zone:02}{band} {east:06}E").ok()?;
    write!(line2, "{north:07}N").ok()?;
    Some([line1.text()?, line2.text()?])
}

fn mgrs(lat: f64, lon: f64) -> Option<[Text<GRID_LINE>; 2]> {
    let (zone, band, easting, northing) = project_utm(lat, lon)?;
    let east = floor(easting + 0.5) as i64;
    let north = floor(northing + 0.5) as i64;
    let e_col = east.div_euclid(100_000) as usize;
    let col_set = MGRS_COLS.get((zone as usize).wrapping_sub(1) % 3)?;
    let col = *col_set.get(e_col.checked_sub(1)? % col_set.len())? as char;
    let row_shift = if zone % 2 == 0 { 5 } else { 0 };
    let n_row = (north.div_euclid(100_000) as usize + row_shift) % MGRS_ROWS.len();
    let row = *MGRS_ROWS.get(n_row)? as char;
    let e5 = east.rem_euclid(100_000);
    let n5 = north.rem_euclid(100_000);
    let mut line1 = Buf::new();
    let mut line2 = Buf::new();
    write!(line1, "{zone:02}{band} {col}{row}").ok()?;
    write!(line2, "{e5:05} {n5:05}").ok()?;
    Some([line1.text()?, line2.text()?])
}

fn british(lat: f64, lon: f64) -> Option<[Text<GRID_LINE>; 2]> {
    let (lat_os, lon_os) = transform_datum(
        lat,
        lon,
        &Ellipsoid::WGS84,
        &Ellipsoid::AIRY1830,
        &WGS84_TO_OSGB36,
    );
    let params = TmParams {
        lat0_deg: 49.0,
        lon0_deg: -2.0,
        k0: 0.999_601_271_7,
        e0: 400_000.0,
        n0: -100_000.0,
        ellipsoid: Ellipsoid::AIRY1830,
    };
    let (easting, northing) = transverse_mercator(lat_os, lon_os, &params);
    if !(0.0..700_000.0).contains(&easting) || !(0.0..1_300_000.0).contains(&northing) {
        return None;
    }
    let e = floor(easting + 0.5) as i64;
    let n = floor(northing + 0.5) as i64;
    let e100 = e.div_euclid(100_000);
    let n100 = n.div_euclid(100_000);
    if !(0..7).contains(&e100) || !(0..13).contains(&n100) {
        return None;
    }
    let l1_idx = (19 - n100) - (19 - n100) % 5 + (e100 + 10) / 5;
    let l2_idx = (19 - n100) * 5 % 25 + e100 % 5;
    let l1 = *GRID_LETTERS.get(l1_idx as usize)? as char;
    let l2 = *GRID_LETTERS.get(l2_idx as usize)? as char;
    let mut line1 = Buf::new();
    let mut line2 = Buf::new();
    write!(line1, "{l1}{l2}").ok()?;
    write!(
        line2,
        "{:05} {:05}",
        e.rem_euclid(100_000),
        n.rem_euclid(100_000)
    )
    .ok()?;
    Some([line1.text()?, line2.text()?])
}

fn irish(lat: f64, lon: f64) -> Option<[Text<GRID_LINE>; 2]> {
    let (lat_ie, lon_ie) = transform_datum(
        lat,
        lon,
        &Ellipsoid::WGS84,
        &Ellipsoid::AIRY_MOD,
        &WGS84_TO_TM65,
    );
    let params = TmParams {
        lat0_deg: 53.5,
        lon0_deg: -8.0,
        k0: 1.000_035,
        e0: 200_000.0,
        n0: 250_000.0,
        ellipsoid: Ellipsoid::AIRY_MOD,
    };
    let (easting, northing) = transverse_mercator(lat_ie, lon_ie, &params);
    if !(0.0..500_000.0).contains(&easting) || !(0.0..500_000.0).contains(&northing) {
        return None;
    }
    let e = floor(easting + 0.5) as i64;
    let n = floor(northing + 0.5) as i64;
    let e100 = e.div_euclid(100_000);
    let n100 = n.div_euclid(100_000);
    if !(0..5).contains(&e100) || !(0..5).contains(&n100) {
        return None;
    }
    let idx = (4 - n100) * 5 + e100;
    let letter = *GRID_LETTERS.get(idx as usize)? as char;
    let mut line1 = Buf::new();
    let mut line2 = Buf::new();
    write!(line1, "{letter}").ok()?;
    write!(
        line2,
        "{:05} {:05}",
        e.rem_euclid(100_000),
        n.rem_euclid(100_000)
    )
    .ok()?;
    Some([line1.text()?, line2.text()?])
}

/// Official swisstopo CH1903/LV03 approximate projection (sub-metre inside Switzerland).
fn swiss(lat: f64, lon: f64) -> Option<[Text<GRID_LINE>; 2]> {
    if !(45.7..=47.9).contains(&lat) || !(5.9..=10.6).contains(&lon) {
        return None;
    }
    let phi = (lat * 3_600.0 - 169_028.66) / 10_000.0;
    let lam = (lon * 3_600.0 - 26_782.5) / 10_000.0;
    let y = 600_072.37 + 211_455.93 * lam
        - 10_938.51 * lam * phi
        - 0.36 * lam * phi * phi
        - 44.54 * lam * lam * lam;
    let x = 200_147.07 + 308_807.95 * phi + 3_745.25 * lam * lam + 76.63 * phi * phi
        - 194.56 * lam * lam * phi
        + 119.79 * phi * phi * phi;
    if !(450_000.0..=850_000.0).contains(&y) || !(50_000.0..=320_000.0).contains(&x) {
        return None;
    }
    let east = floor(y + 0.5) as i64;
    let north = floor(x + 0.5) as i64;
    let mut line1 = Buf::new();
    let mut line2 = Buf::new();
    write!(line1, "{east:06} E").ok()?;
    write!(line2, "{north:06} N").ok()?;
    Some([line1.text()?, line2.text()?])
}

fn project_utm(lat: f64, lon: f64) -> Option<(u8, char, f64, f64)> {
    if !(-80.0..=84.0).contains(&lat) {
        return None;
    }
    let lon_norm = if lon >= 180.0 { lon - 360.0 } else { lon };
    let mut zone = (floor((lon_norm + 180.0) / 6.0) as i32).rem_euclid(60) + 1;
    // Standard Norway and Svalbard zone exceptions.
    if (56.0..64.0).contains(&lat) && (3.0..12.0).contains(&lon_norm) {
        zone = 32;
    } else if (72.0..84.0).contains(&lat) {
        if (0.0..9.0).contains(&lon_norm) {
            zone = 31;
        } else if (9.0..21.0).contains(&lon_norm) {
            zone = 33;
        } else if (21.0..33.0).contains(&lon_norm) {
            zone = 35;
        } else if (33.0..42.0).contains(&lon_norm) {
            zone = 37;
        }
    }
    let band_idx = (floor((lat + 80.0) / 8.0) as usize).min(UTM_BANDS.len().saturating_sub(1));
    let band = *UTM_BANDS.get(band_idx)? as char;
    let params = TmParams {
        lat0_deg: 0.0,
        lon0_deg: f64::from(zone - 1) * 6.0 - 177.0,
        k0: 0.9996,
        e0: 500_000.0,
        n0: if lat < 0.0 { 10_000_000.0 } else { 0.0 },
        ellipsoid: Ellipsoid::WGS84,
    };
    let (easting, northing) = transverse_mercator(lat, lon_norm, &params);
    Some((zone as u8, band, easting, northing))
}

fn transform_datum(
    lat_deg: f64,
    lon_deg: f64,
    src: &Ellipsoid,
    dst: &Ellipsoid,
    h: &Helmert,
) -> (f64, f64) {
    let phi = lat_deg * DEG_TO_RAD;
    let lam = lon_deg * DEG_TO_RAD;
    let e2_src = src.e2();
    let sin_phi = sin(phi);
    let cos_phi = cos(phi);
    let nu = src.a / sqrt(1.0 - e2_src * sin_phi * sin_phi);
    let x1 = nu * cos_phi * cos(lam);
    let y1 = nu * cos_phi * sin(lam);
    let z1 = nu * (1.0 - e2_src) * sin_phi;

    let s = 1.0 + h.s_ppm * 1e-6;
    let sec_to_rad = DEG_TO_RAD / 3_600.0;
    let rx = h.rx_sec * sec_to_rad;
    let ry = h.ry_sec * sec_to_rad;
    let rz = h.rz_sec * sec_to_rad;
    let x2 = h.tx + s * x1 - rz * y1 + ry * z1;
    let y2 = h.ty + rz * x1 + s * y1 - rx * z1;
    let z2 = h.tz - ry * x1 + rx * y1 + s * z1;

    let e2_dst = dst.e2();
    let p = sqrt(x2 * x2 + y2 * y2);
    let mut phi2 = atan2(z2, p * (1.0 - e2_dst));
    for _ in 0..4 {
        let sin_p = sin(phi2);
        let nu2 = dst.a / sqrt(1.0 - e2_dst * sin_p * sin_p);
        phi2 = atan2(z2 + e2_dst * nu2 * sin_p, p);
    }
    let lam2 = atan2(y2, x2);
    (phi2 * RAD_TO_DEG, lam2 * RAD_TO_DEG)
}

fn transverse_mercator(lat_deg: f64, lon_deg: f64, params: &TmParams) -> (f64, f64) {
    let a = params.ellipsoid.a;
    let b = params.ellipsoid.b();
    let e2 = params.ellipsoid.e2();
    let n = (a - b) / (a + b);
    let n2 = n * n;
    let n3 = n2 * n;

    let phi = lat_deg * DEG_TO_RAD;
    let phi0 = params.lat0_deg * DEG_TO_RAD;
    let dlam = (lon_deg - params.lon0_deg) * DEG_TO_RAD;
    let sin_p = sin(phi);
    let cos_p = cos(phi);
    let tan_p = tan(phi);

    let nu = a * params.k0 / sqrt(1.0 - e2 * sin_p * sin_p);
    let rho = a * params.k0 * (1.0 - e2) / libm::pow(1.0 - e2 * sin_p * sin_p, 1.5);
    let eta2 = nu / rho - 1.0;

    let d_phi = phi - phi0;
    let s_phi = phi + phi0;
    let m = b
        * params.k0
        * ((1.0 + n + 1.25 * n2 + 1.25 * n3) * d_phi
            - (3.0 * n + 3.0 * n2 + 2.625 * n3) * sin(d_phi) * cos(s_phi)
            + (1.875 * n2 + 1.875 * n3) * sin(2.0 * d_phi) * cos(2.0 * s_phi)
            - (35.0 / 24.0) * n3 * sin(3.0 * d_phi) * cos(3.0 * s_phi));

    let t2 = tan_p * tan_p;
    let t4 = t2 * t2;
    let c2 = cos_p * cos_p;
    let c3 = c2 * cos_p;
    let c5 = c3 * c2;
    let l2 = dlam * dlam;
    let l4 = l2 * l2;

    let northing = params.n0
        + m
        + nu * sin_p * cos_p * 0.5 * l2
        + nu * sin_p * c3 / 24.0 * (5.0 - t2 + 9.0 * eta2 + 4.0 * eta2 * eta2) * l4
        + nu * sin_p * c5 / 720.0 * (61.0 - 58.0 * t2 + t4) * l4 * l2;
    let easting = params.e0
        + nu * cos_p * dlam
        + nu * c3 / 6.0 * (nu / rho - t2) * l2 * dlam
        + nu * c5 / 120.0 * (5.0 - 18.0 * t2 + t4 + 14.0 * eta2 - 58.0 * t2 * eta2) * l4 * dlam;
    (easting, northing)
}

struct Buf {
    bytes: [u8; GRID_LINE],
    len: usize,
}

impl Buf {
    const fn new() -> Self {
        Self {
            bytes: [b' '; GRID_LINE],
            len: 0,
        }
    }

    fn text(self) -> Option<Text<GRID_LINE>> {
        let slice = self.bytes.get(..self.len)?;
        let s = core::str::from_utf8(slice).ok()?;
        Text::new(s).ok()
    }
}

impl core::fmt::Write for Buf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for byte in s.bytes() {
            let slot = self.bytes.get_mut(self.len).ok_or(core::fmt::Error)?;
            *slot = byte;
            self.len = self.len.wrapping_add(1);
        }
        Ok(())
    }
}
