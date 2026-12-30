use std::borrow::ToOwned;
use std::vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::{Forecast, Metar, Notam, Weather};

use super::*;

#[test]
fn reports_match_ident_case_insensitively_and_sanitize_text() {
    let weather = Weather {
        metars: vec![Metar {
            ident: "kpie".to_owned(),
            at: LatLon::new(27.9, -82.7),
            text: "KPIE 121653Z\n27008KT 10SM FEW050".to_owned(),
            ceiling_ft: None,
            visibility_sm: Some(10.0),
            wind_deg: Some(270.0),
            wind_kt: 8.0,
            gust_kt: None,
            altimeter_inhg: Some(29.92),
            temperature_c: Some(24.0),
            dewpoint_c: Some(14.0),
            age_min: 1.0,
        }],
        forecasts: vec![Forecast {
            ident: "KPIE".to_owned(),
            text: "TAF KPIE 121720Z 28010KT P6SM SCT060".to_owned(),
            age_min: 2.0,
        }],
        notams: vec![
            Notam {
                ident: "KPIE".to_owned(),
                text: "RWY 08/26\tCLSD 1400-1600".to_owned(),
                age_min: 5.0,
            },
            Notam {
                ident: "KTPA".to_owned(),
                text: "TWY A CLSD".to_owned(),
                age_min: 5.0,
            },
        ],
        ..Weather::default()
    };
    let (wx, notams) = reports("KPIE", Some(&weather));
    assert_eq!(
        wx.metar.as_ref().map(Text::as_str),
        Some("KPIE 121653Z 27008KT 10SM FEW050")
    );
    assert_eq!(
        wx.forecast.as_ref().map(Text::as_str),
        Some("TAF KPIE 121720Z 28010KT P6SM SCT060")
    );
    assert_eq!(
        notams[0].as_ref().map(Text::as_str),
        Some("RWY 08/26 CLSD 1400-1600")
    );
    assert_eq!(notams[1], None);
}
