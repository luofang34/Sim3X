//! What it shows of what the crew selects, and what is open over the foot of its page.

use super::*;

/// The windows and the menu lie below this height.
const FOOT: Rect = Rect::new(0.0, 330.0, 640.0, 148.0);
/// The strip of the heading, and the edge of the altitude tape where its bug is.
const STRIP: Rect = Rect::new(136.0, 0.0, 328.0, 48.0);
const TAPE_EDGE: Rect = Rect::new(470.0, 0.0, 24.0, 440.0);

/// A unit in the hands of somebody.
struct Held {
    unit: StandbyDisplay,
    inputs: Inputs,
}

impl Held {
    /// One in level flight, but for what `change` does.
    fn with(change: impl FnOnce(&mut Inputs)) -> Self {
        let mut inputs = Inputs {
            hears_navigator: true,
            ..level()
        };
        change(&mut inputs);
        Self {
            unit: unit(&inputs),
            inputs,
        }
    }

    fn step(&mut self) -> &mut Self {
        self.unit.step(&self.inputs, 0.1);
        self
    }

    fn push(&mut self) -> &mut Self {
        self.inputs.knob_is_down = true;
        self.step();
        self.inputs.knob_is_down = false;
        self.step()
    }

    fn turn(&mut self, clicks: i32) -> &mut Self {
        self.unit.turn(clicks);
        self.step()
    }

    /// The key is pressed for a moment.
    fn key(&mut self) -> &mut Self {
        self.inputs.power_is_down = true;
        self.step();
        self.inputs.power_is_down = false;
        self.step()
    }

    /// The display selects this heading and this altitude.
    fn hear(&mut self, deg: f64, ft: f64) -> &mut Self {
        self.unit.hear_heading(deg);
        self.unit.hear_altitude(ft);
        self.step()
    }

    /// The display has 65 degrees and 5,000 feet selected.
    fn selected(&mut self) -> &mut Self {
        self.hear(65.0, 5_000.0);
        // Until the box with the heading has gone.
        self.unit.step(&self.inputs, 10.0);
        self
    }

    /// Its supply and its navigator are lost.
    fn alone(&mut self) -> &mut Self {
        self.inputs.is_fed = false;
        self.inputs.hears_navigator = false;
        self.step()
    }

    fn view(&self) -> View {
        self.unit.view().unwrap()
    }

    fn ink(&self) -> Ink {
        ink(&self.view())
    }
}

/// The name of the box in the menu that is chosen, which is drawn after its edge.
fn chosen(ink: &Ink) -> String {
    let marked = |edge: &&Shape| edge.colour == Theme::CYAN && edge.over.h > 60.0;
    let mut marked = ink.strokes.iter().filter(marked);
    let edge = marked.find(|edge| FOOT.contains(edge.over.centre()));
    let edge = edge.unwrap();
    let name = Rect::new(edge.over.x, edge.over.y, edge.over.w, 40.0);
    let of = |word: &&Word| word.nth > edge.nth && name.contains(word.over.centre());
    ink.words.iter().find(of).unwrap().text.clone()
}

pub(super) fn shots() -> Vec<(&'static str, View)> {
    let mut shots = Vec::new();
    let mut shot = |name, held: &mut Held| shots.push((name, held.view()));
    let level = || Held::with(|_| {});
    shot("standby_selected", level().selected());
    shot("standby_menu_first", level().push());
    shot("standby_menu", level().selected().push().turn(2));
    shot("standby_menu_message", level().selected().alone().push());
    shot("standby_messages", level().alone().push().push());
    shot("standby_heading", level().selected().push().turn(1).push());
    shot("standby_altitude", level().selected().push().turn(2).push());
    let without_heading = || Held::with(|it| it.heading = None);
    shot("standby_menu_track", without_heading().selected().push());
    let mut track = without_heading();
    shot("standby_track", track.selected().push().turn(1).push());
    shot("standby_light", level().key());
    shot("standby_light_by_hand", level().key().turn(-7));
    let mut followed = level();
    followed.unit.hear_setting(30.05);
    shot("standby_followed", followed.hear(80.0, 2_700.0));
    let mut far = level();
    far.hear(270.0, 12_000.0);
    far.unit.step(&far.inputs, 10.0);
    shot("standby_selected_far_off", &mut far);
    shot("standby_altitude_left", &mut left_altitude());
    let mut hsi = level();
    hsi.selected().push().turn(3).push();
    shot("standby_hsi", &mut hsi);
    let mut hsi_menu = level();
    hsi_menu.selected().push().turn(3).push().push();
    shot("standby_hsi_menu", &mut hsi_menu);
    let mut hsi_track = without_heading();
    hsi_track.selected().push().turn(3).push();
    shot("standby_hsi_track", &mut hsi_track);
    let mut hsi_fail = Held::with(|it| {
        it.heading = None;
        it.ground = None;
    });
    hsi_fail.push().turn(3).push();
    shot("standby_hsi_heading_fail", &mut hsi_fail);
    let mut hsi_gps = hsi_with_gps();
    shot("standby_hsi_gps", &mut hsi_gps);
    let mut hsi_vor = hsi_with_vor();
    shot("standby_hsi_vor", &mut hsi_vor);
    shots
}

/// HSI with active GPS LPV course, deviation, wind, and two bearing pointers.
fn hsi_with_gps() -> Held {
    let mut held = Held::with(|it| {
        it.nav = Some(sim3x_standby::Nav {
            kind: sim3x_standby::NavKind::Gps,
            course_deg: Some(90.0),
            deviation: Some(-0.35),
            to_from: Some(sim3x_standby::ToFrom::To),
            distance_nm: Some(21.9),
            scale: Some("LPV"),
            bearings: [
                Some(sim3x_standby::BearingPointer {
                    kind: sim3x_standby::BearingKind::Vor,
                    bearing_deg: Some(42.0),
                    distance_nm: Some(15.4),
                }),
                Some(sim3x_standby::BearingPointer {
                    kind: sim3x_standby::BearingKind::NearestAirport,
                    bearing_deg: Some(215.0),
                    distance_nm: Some(8.2),
                }),
            ],
        });
        it.wind = Some(sim3x_standby::Wind {
            speed_kt: 15.0,
            from_deg: 230.0,
        });
    });
    held.selected().push().turn(3).push();
    held
}

/// HSI with green VOR course, deviation, FROM flag, DME distance, and battery badge.
fn hsi_with_vor() -> Held {
    let mut held = Held::with(|it| {
        it.nav = Some(sim3x_standby::Nav {
            kind: sim3x_standby::NavKind::Vor,
            course_deg: Some(330.0),
            deviation: Some(0.5),
            to_from: Some(sim3x_standby::ToFrom::From),
            distance_nm: Some(112.4),
            scale: None,
            bearings: [
                Some(sim3x_standby::BearingPointer {
                    kind: sim3x_standby::BearingKind::Gps,
                    bearing_deg: Some(120.0),
                    distance_nm: Some(30.0),
                }),
                None,
            ],
        });
        it.wind = Some(sim3x_standby::Wind {
            speed_kt: 10.0,
            from_deg: 280.0,
        });
    });
    held.selected().push().turn(3).push();
    held.inputs.is_fed = false;
    held.step();
    held
}

/// It has been at the selected altitude and has climbed away from it.
fn left_altitude() -> Held {
    let mut held = Held::with(|_| {});
    held.unit.hear_altitude(2_600.0);
    held.unit.step(&held.inputs, 30.0);
    if let Some(air) = &mut held.inputs.air {
        air.pressure_alt_ft = 2_900.0;
    }
    held.step();
    held.unit.step(&held.inputs, 30.0);
    held
}

/// Fig. 1-15 and 1-18: what there is to choose, with what is selected.
#[test]
fn the_menu_has_a_box_for_each_thing_and_marks_the_chosen_one() {
    let mut held = Held::with(|_| {});
    let ink = held.push().ink();
    assert_eq!(chosen(&ink), "Back");
    for word in ["Heading", "Altitude", "HSI", "---", "-----"] {
        assert!(FOOT.contains(ink.word(word).over.centre()), "{word}");
    }
    assert!(!ink.says("Message"));
    held.push().selected().push();
    let ink = held.turn(1).ink();
    assert_eq!(chosen(&ink), "Heading");
    assert_eq!(chosen(&held.turn(1).ink()), "Altitude");
    assert_eq!(chosen(&held.turn(1).ink()), "HSI");
    let foot = |text: &str| {
        let of = |word: &&Word| word.text == text && FOOT.contains(word.over.centre());
        ink.words.iter().filter(of).count()
    };
    assert_eq!([foot("065"), foot("5000")], [1, 1]);
    let without_heading = Held::with(|it| it.heading = None).push().ink();
    assert!(without_heading.says("Track") && !without_heading.says("Heading"));
}

/// Figs. 1-8, 1-10, 1-14 and 1-16: HSI compass card, track fallback, failure badge and PFD switch.
#[test]
fn hsi_page_draws_card_readout_track_and_failure_states() {
    let mut held = Held::with(|_| {});
    held.selected().push().turn(3).push();
    let page = held.ink();
    for word in ["078\u{b0}", "065\u{b0}", "N", "E", "S", "W"] {
        assert!(page.says(word), "{word}");
    }
    let menu = held.push().ink();
    assert!(FOOT.contains(menu.word("PFD").over.centre()));
    assert!(!menu.says("HSI"));

    let mut track = Held::with(|it| it.heading = None);
    track.selected().push().turn(3).push();
    let page = track.ink();
    assert!(page.says("TRK") && page.says("HDG") && page.says("081\u{b0}"));

    let mut lost = Held::with(|it| {
        it.heading = None;
        it.ground = None;
    });
    lost.push().turn(3).push();
    let page = lost.ink();
    assert!(page.says("HDG") && !page.says("N") && !page.says("E"));
}

/// Figs. 2-33 to 2-35 and 2-40: HSI draws CDI, source/scale, DIST, DTK/CRS, wind, and bearings.
#[test]
fn hsi_page_draws_external_nav_and_wind_symbology() {
    let gps = hsi_with_gps().ink();
    for word in [
        "GPS",
        "LPV",
        "DIST",
        "21.9 NM",
        "DTK",
        "090\u{b0}",
        "15 KT",
        "230\u{b0}",
        "VOR",
        "NRST",
    ] {
        assert!(gps.says(word), "{word}");
    }
    assert_eq!(gps.word("GPS").colour, Theme::MAGENTA);
    assert_eq!(gps.word("LPV").colour, Theme::MAGENTA);
    assert_eq!(gps.word("090\u{b0}").colour, Theme::MAGENTA);
    assert_eq!(gps.word("21.9 NM").colour, Theme::MAGENTA);
    assert_eq!(gps.word("NRST").colour, Theme::CYAN);

    let vor = hsi_with_vor().ink();
    for word in [
        "VOR",
        "DIST",
        "112 NM",
        "CRS",
        "330\u{b0}",
        "10 KT",
        "280\u{b0}",
        "GPS",
    ] {
        assert!(vor.says(word), "{word}");
    }
    assert_eq!(vor.word("VOR").colour, Theme::GREEN);
    assert_eq!(vor.word("330\u{b0}").colour, Theme::GREEN);
    assert_eq!(vor.word("112 NM").colour, Theme::GREEN);
    assert_eq!(vor.word("GPS").colour, Theme::CYAN);
    assert!(vor.word("10 KT").over.y > 40.0);
}

/// Fig. 1-17 to 1-19.
#[test]
fn a_message_puts_up_a_sign_and_stands_in_the_list() {
    let mut held = Held::with(|_| {});
    let sign = Rect::new(170.0, 408.0, 46.0, 46.0);
    let signs = |held: &Held| filled(&held.ink(), Theme::WHITE, sign).len();
    assert_eq!(signs(&held), 0);
    assert_eq!(signs(held.alone()), 1);
    assert_eq!(chosen(&held.push().ink()), "Message");
    let ink = held.push().ink();
    let lost = ink.word("External Power Lost").over;
    let silent = ink.word("Not receiving RS-232 data").over;
    assert!(ink.word("Message").over.bottom() < lost.y);
    assert!(lost.bottom() < silent.y && lost.x == silent.x);
}

/// Fig. 2-26 and 2-30: the window names what is selected and has its value.
#[test]
fn what_is_selected_stands_in_a_window_of_its_own() {
    let window = |of: i32, change: fn(&mut Inputs)| {
        let mut held = Held::with(change);
        read(&held.selected().push().turn(of).push().ink(), FOOT)
    };
    let has = |found: &str, words: [&str; 2]| words.iter().all(|word| found.contains(word));
    let heading = window(1, |_| {});
    assert!(has(&heading, ["Select Heading", "065"]), "{heading}");
    let track = window(1, |it| it.heading = None);
    assert!(has(&track, ["Select Ground Track", "065"]), "{track}");
    let altitude = window(2, |_| {});
    assert!(has(&altitude, ["Select Altitude", "5000"]), "{altitude}");
    let mut held = Held::with(|_| {});
    assert!(held.key().ink().says("Auto"));
    assert!(held.turn(-7).ink().says("65%"));
}

/// Sec. 2.1.3 and 2.1.5, fig. 2-31: the bugs stand where the value is on its scale.
#[test]
fn the_bugs_stand_on_their_scales() {
    let bug = |view: &View, colour: Rgba8| {
        let ink = ink(view);
        let signs = filled(&ink, colour, STRIP).into_iter();
        let mut signs = signs.filter(|sign| sign.over.w > 30.0);
        signs.next().map(|sign| sign.over.centre().x)
    };
    let level = || Held::with(|_| {});
    assert_eq!(bug(&level().view(), Theme::CYAN), None);
    let heading = |deg: f64| bug(&level().hear(deg, 0.0).view(), Theme::CYAN);
    assert_eq!(heading(78.0), Some(CENTRE.x));
    assert!(heading(88.0).unwrap() > CENTRE.x + 50.0);
    let mut track = Held::with(|it| it.heading = None);
    let track = track.hear(81.0, 0.0).view();
    assert_eq!(bug(&track, Theme::MAGENTA), Some(CENTRE.x));

    let mark = |held: &Held| {
        let ink = held.ink();
        let marks = filled(&ink, Theme::CYAN, TAPE_EDGE).into_iter();
        let mut marks = marks.filter(|sign| sign.over.w > 15.0);
        marks.next().map(|sign| sign.over.centre().y)
    };
    assert_eq!(mark(&level()), None);
    let altitude = |ft: f64| mark(level().hear(78.0, ft)).unwrap();
    assert!((altitude(2_600.0) - CENTRE.y).abs() < 40.0);
    let higher = altitude(2_700.0);
    assert!(higher < CENTRE.y - 40.0);
    let at_the_end = altitude(12_000.0);
    assert!(at_the_end < higher && at_the_end > 20.0, "{at_the_end}");
}

/// Sec. 2.1.3 and 2.1.3.2.
#[test]
fn the_selected_altitude_stands_above_the_tape_in_the_colour_of_its_state() {
    let above = Rect::new(500.0, 0.0, 138.0, 36.0);
    let selected = |ink: &Ink| {
        let of = |word: &&Word| above.contains(word.over.centre()) && word.text.len() > 2;
        // The tape goes on beneath the box.
        let found = ink.words.iter().rfind(of);
        found.map(|word| (word.text.clone(), word.colour))
    };
    // While there is none the tape goes on to the top.
    let tape = |ink: &Ink| selected(ink).is_none_or(|(_, colour)| colour == Theme::WHITE);
    assert!(tape(&seen(|_| {})));
    let mut held = Held::with(|_| {});
    let is = |text: &str, colour| Some((text.to_owned(), colour));
    let ink = held.selected().ink();
    assert_eq!(selected(&ink), is("5000", Theme::CYAN));
    let left = left_altitude().ink();
    assert_eq!(selected(&left), is("2600", Theme::YELLOW));
}

/// 190-02472-02 Rev. 10, sec. 8.17: the field is cyan while the display sets the altimeter, and the
/// heading that it selects stands beneath the strip.
#[test]
fn what_the_display_sets_is_marked() {
    let field = |ink: &Ink| ink.word("30.05").colour;
    let mut held = Held::with(|_| {});
    held.unit.hear_setting(30.05);
    let ink = held.hear(80.0, 2_700.0).ink();
    assert_eq!(field(&ink), Theme::BLACK);
    let beneath = Rect::new(136.0, 50.0, 140.0, 34.0);
    assert_eq!(read(&ink, beneath), "HDG080");
    held.unit.step(&held.inputs, 10.0);
    let ink = held.ink();
    assert_eq!(field(&ink), Theme::CYAN);
    assert_eq!(read(&ink, beneath), "");
}
