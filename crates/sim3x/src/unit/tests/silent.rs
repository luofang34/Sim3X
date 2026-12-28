//! Units of the radio stack that nothing is heard from: each box of the bar is crossed out
//! and has only the unit's name.

use sim_glass::{Rect, Theme};

use super::crew::Crew;
use super::painted::Shape;
use crate::unit::act::{Act, Entry, Popup};
use crate::unit::data_bar::HEIGHT;
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::demo::STEP_S;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::sensed::{Navigator, Sensed};
use sim3x_avionics::suite::beside::{Beside, BuiltIn, RadioRequest, Refused};
use sim3x_avionics::suite::fms::{Here, NavigatorView, PlanRequest, Told};
use sim3x_avionics::suite::radios::RadioView;

/// The box of the bar that `name` stands in, when it is crossed out: a yellow name, and two
/// red strokes through it.
fn crossed(crew: &Crew, name: &str) -> bool {
    let bar = Rect::new(0.0, 0.0, 1_280.0, HEIGHT);
    let mut strokes = crew.painted_in(bar, Theme::RED);
    strokes.retain(|mark| mark.shape == Shape::Stroke);
    crew.words(name).iter().any(|word| {
        let near = Rect::centred(word.middle(), 8.0, 8.0);
        let through = strokes.iter().filter(|line| near.contains(line.middle()));
        word.colour == Theme::YELLOW && bar.contains(word.middle()) && through.count() == 2
    })
}

/// How often the frequency the radio `id` is tuned to stands on the bar.
fn written(crew: &Crew, id: TunerId) -> usize {
    let khz = crew.flier.suite.radios.tuner(id).unwrap().active_khz;
    crew.marked(&format!("{}.{:03}", khz / 1_000, khz % 1_000))
}

#[test]
fn a_radio_without_power_or_line_is_crossed_out() {
    const COM: TunerId = TunerId::Com(0);
    const NAV: TunerId = TunerId::Nav(0);
    for (failure, com, nav) in [
        ("com1-power", true, false),
        ("nav1-power", false, true),
        ("radio1-link", true, true),
    ] {
        let mut crew = Crew::aboard();
        // One that no other radio has.
        let tune = RadioCommand::Active(NAV, 111_700);
        crew.flier.send(Command::Radio(tune));
        crew.look();
        let offers = |crew: &Crew, id| {
            let swap = Act::Send(Command::Radio(RadioCommand::Swap(id)));
            let tune = Act::Enter(Entry::Frequency(id));
            [swap, tune].map(|wanted| crew.offers(|act| *act == wanted))
        };
        assert!(!crossed(&crew, "COM 1") && !crossed(&crew, "NAV 1"));
        assert_eq!([offers(&crew, COM), offers(&crew, NAV)], [[true; 2]; 2]);
        assert!(crew.flier.failures.switch(failure, true));
        crew.pass(0.3);
        for (id, name, silent) in [(COM, "COM 1", com), (NAV, "NAV 1", nav)] {
            assert_eq!(crossed(&crew, name), silent, "{failure}: {name}");
            assert_eq!(written(&crew, id) == 0, silent, "{failure}: {name}");
            assert_eq!(offers(&crew, id), [!silent; 2], "{failure}: {name}");
        }
        assert!(!crossed(&crew, "COM 2") && !crossed(&crew, "NAV 2"));
        assert!(crew.flier.failures.switch(failure, false));
        crew.pass(0.3);
        assert!(!crossed(&crew, "COM 1") && !crossed(&crew, "NAV 1"));
        assert_eq!([offers(&crew, COM), offers(&crew, NAV)], [[true; 2]; 2]);
    }
}

#[test]
fn an_audio_panel_that_has_failed_or_has_no_power_is_crossed_out() {
    for failure in ["audio-panel", "audio-panel-power"] {
        let mut crew = Crew::aboard();
        let open = |crew: &Crew| crew.offers(|act| *act == Act::Open(Popup::Audio));
        assert!(!crossed(&crew, "AUDIO PANEL") && open(&crew));
        assert!(crew.flier.failures.switch(failure, true));
        crew.pass(0.3);
        assert!(crossed(&crew, "AUDIO PANEL") && !open(&crew), "{failure}");
        assert_eq!(crew.marked("MIC"), 0, "{failure}");
    }
}

#[test]
fn a_dead_attitude_unit_crosses_the_transponder_out() {
    let mut crew = Crew::aboard();
    assert!(!crossed(&crew, "XPDR"));
    assert!(crew.flier.failures.switch("adahrs", true));
    crew.pass(0.3);
    assert!(crossed(&crew, "XPDR"));
    assert!(!crew.offers(|act| *act == Act::Enter(Entry::Code)));
}

/// Two lines, as ever: what is wrong with the transponder stands where its name does.
#[test]
fn a_transponder_in_trouble_says_so_in_the_place_of_its_name() {
    for (failure, told) in [
        ("navigator-position", "NO ADSB"),
        ("transponder", "XPDR FAULT"),
        ("transponder-configuration", "XPDR CONFIG ERROR"),
    ] {
        let mut crew = Crew::aboard();
        let id = crew.flier.suite.radios.transponder.flight_id.clone();
        let named = crew.words(&id).first().unwrap().middle();
        assert_eq!(crew.marked(told), 0);
        assert!(crew.flier.failures.switch(failure, true));
        crew.pass(0.3);
        let words = crew.words(told);
        assert_eq!(words.len(), 1, "{told}");
        assert!(words[0].colour == Theme::YELLOW, "{told}");
        let at = words[0].middle();
        assert!((at.y - named.y).abs() < 1.0 && (at.x - named.x).abs() < 1.0);
        assert_eq!([crew.marked(&id), crew.marked("ALT")], [0, 1], "{told}");
        assert!(crew.offers(|act| *act == Act::Enter(Entry::Code)));
    }
}

/// A transponder that is not the suite's own, with a code dialled at its own keys.
struct Dialled(u16);

impl Beside for Dialled {
    fn listen(&mut self, heard: &mut RadioView<'_>, _: &Sensed, _: f64) {
        heard.transponder.code = self.0;
    }

    fn tune(&mut self, heard: &mut RadioView<'_>, request: RadioRequest) -> Result<(), Refused> {
        BuiltIn.tune(heard, request)
    }

    fn guide(&mut self, heard: &mut NavigatorView<'_>, sensed: &Navigator, told: Told<'_>) {
        BuiltIn.guide(heard, sensed, told);
    }

    fn ask(
        &mut self,
        heard: &mut NavigatorView<'_>,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal> {
        BuiltIn.ask(heard, request, here)
    }

    fn look_up(&mut self, heard: &mut NavigatorView<'_>, db: &dyn NavDb) -> bool {
        BuiltIn.look_up(heard, db)
    }
}

#[test]
fn a_code_dialled_beside_the_display_is_on_the_bar_of_the_same_step() {
    let mut crew = Crew::aboard();
    assert_eq!(crew.marked("4271"), 0);
    let sensed = crew.flier.suite.sensed.clone();
    let mut unit = Dialled(0o4271);
    let world = &crew.flier.world;
    crew.flier.suite.step_with(sensed, STEP_S, world, &mut unit);
    crew.look();
    assert_eq!(crew.marked("4271"), 1);
}
