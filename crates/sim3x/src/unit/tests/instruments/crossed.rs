//! What the two tapes and the round gauges show while there are no data of the air.

use sim_glass::{Rect, Theme};

use super::super::painted::{Mark, Shape};
use super::{Crew, faulty, full, layout, set_up};

#[test]
fn without_air_data_the_airspeed_and_the_altitude_are_crossed_with_their_names() {
    let arms = |crew: &Crew, at: Rect| {
        let marks = crew.painted_in(at, Theme::RED);
        // Measure the arms between the two insets of the failure cross.
        let side = at.w.min(at.h);
        let wide = 2.2 + side / 39.0;
        let span = at.w - 2.0 * (2.0 + 1.15 * wide);
        let far = |mark: &&Mark| ((mark.at[0].x - mark.at[1].x).abs() - span).abs() < 0.1;
        let strokes = marks.iter().filter(|mark| mark.shape == Shape::Stroke);
        strokes.filter(far).count()
    };
    let at = layout();
    let tapes = [(at.airspeed, "AIRSPEED"), (at.altitude, "ALTITUDE")];
    let whole = full();
    let mut crew = faulty(|sensed| sensed.air = None);
    for (tape, name) in tapes {
        assert_eq!((arms(&whole, tape), arms(&crew, tape)), (0, 2), "{name}");
        // Each word stands in a column of its own.
        let mut letters = crew.painted_in(tape, Theme::YELLOW);
        letters.sort_by(|a, b| {
            let [a, b] = [a.at[0], b.at[0]];
            a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
        });
        let letters = letters.iter().filter_map(|mark| match &mark.shape {
            Shape::Word(letter) => Some(letter.as_str()),
            _ => None,
        });
        assert_eq!(letters.collect::<String>(), format!("{name}FAIL"));
    }
    set_up(&mut crew, |pfd| pfd.round_gauges = true);
    for (_, name) in tapes {
        let word = crew
            .words(name)
            .into_iter()
            .find(|word| word.colour == Theme::YELLOW)
            .unwrap();
        assert_eq!(word.colour, Theme::YELLOW, "{name}");
        let gauge = Rect::centred(word.middle(), 186.2, 186.2);
        assert_eq!(arms(&crew, gauge), 2, "{name}");
    }
}
