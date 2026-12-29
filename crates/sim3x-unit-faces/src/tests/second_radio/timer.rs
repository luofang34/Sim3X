//! The timer on the screen.

use sim3x_second_radio::{Course, Function, MESSAGES};

use super::*;

fn timer() -> Bench {
    let mut bench = Bench::new();
    let mut memory = bench.unit.memory();
    memory.function = Function::Timer;
    bench.unit = SecondRadio::remembered(memory, Setup::default());
    bench.told(|_| {})
}

/// The knob is on the timer.
fn chosen() -> Bench {
    timer().pressed(Key::DoubleKnob)
}

/// One that counts down from a minute, `gone_s` after its start.
fn counts_down(gone_s: f64) -> Bench {
    let mut bench = chosen().act(&[Action::Outer(1)]).pressed(Key::LowerSoft);
    bench.wait(gone_s);
    bench
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    let mut counts_up = chosen().pressed(Key::LowerSoft);
    counts_up.wait(83.0);
    let setting = chosen().act(&[Action::Outer(1), Action::Inner(1), Action::Inner(4)]);
    vec![
        ("second_radio_timer", timer()),
        ("second_radio_timer_chosen", chosen()),
        ("second_radio_timer_runs", counts_up),
        ("second_radio_timer_set", setting),
        ("second_radio_timer_over", counts_down(69.0)),
    ]
}

#[test]
fn the_time_has_its_place_under_the_active_frequency() {
    let ink = timer().ink();
    let window = rect(Layout::of(false).nav_lower.unwrap());
    let window = sim_glass::Rect::new(window.x, window.y + PLACE.y, window.w, window.h);
    let figures = ink.words.iter().filter(|word| lies_in(word.over, window));
    let figures: String = figures.map(|word| word.text.as_str()).collect();
    assert_eq!(figures, "CNTUP00:00:00");
}

/// The time since the end of a countdown looks like nothing else on the unit.
#[test]
fn a_time_that_is_over_is_black_on_white_behind_a_minus() {
    let bench = counts_down(69.0);
    let window = rect(Layout::of(false).nav_lower.unwrap());
    let ink = bench.ink();
    let field = ink
        .fills
        .iter()
        .find(|fill| fill.colour == Theme::WHITE && fill.over.w > 100.0 && fill.over.x > window.x);
    let field = field.unwrap().over;
    let figures = ink.words.iter().filter(|word| lies_in(word.over, field));
    let figures: Vec<_> = figures.collect();
    let text: String = figures.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(text, "00:00:09");
    assert!(figures.iter().all(|word| word.colour == Theme::BLACK));
    let left = figures[0].over.x;
    let minus = ink.fills.iter().filter(|fill| {
        fill.colour == Theme::BLACK && lies_in(fill.over, field) && fill.over.right() < left
    });
    assert_eq!(minus.count(), 1);
}

/// There can be more messages than the page has room for. The knob brings them all.
#[test]
fn a_message_is_on_the_page_whole_or_not_at_all() {
    let mut bench = timer();
    let setup = Setup {
        hears_course: true,
        ..Setup::default()
    };
    bench.unit = SecondRadio::remembered(bench.unit.memory(), setup);
    bench = bench.told(|inputs| inputs.course = Some(Course::NORTH));
    bench = bench.told(|inputs| {
        inputs.course = None;
        inputs.talk = [true; 2];
    });
    bench = bench
        .pressed(Key::DoubleKnob)
        .act(&[Action::Outer(1)])
        .pressed(Key::LowerSoft);
    bench.wait(61.0);
    assert_eq!(
        bench.unit.messages().into_iter().flatten().count(),
        MESSAGES
    );
    let turned = [
        Action::Outer(2),
        Action::Down(Key::DoubleKnob),
        Action::Up(Key::DoubleKnob),
    ];
    let mut bench = bench.pressed(Key::Menu).act(&turned);
    let page = rect(Layout::of(true).page.unwrap());
    let page = sim_glass::Rect::new(page.x, page.y + PLACE.y, page.w, page.h);
    let mut read = String::new();
    for _ in 0..MESSAGES {
        let ink = bench.ink();
        let lines = ink.words.iter().filter(|word| word.over.x > page.x);
        let mut foot = page.y;
        for line in lines {
            assert!(lies_in(line.over, page), "{line:?}");
            assert!(line.over.y >= foot, "{line:?} touches the one above");
            foot = line.over.bottom();
            read = [read.as_str(), line.text.as_str(), " "].concat();
        }
        assert!(foot > page.y);
        bench = bench.act(&[Action::Inner(1)]);
    }
    for message in bench.unit.messages().into_iter().flatten() {
        assert!(read.contains(message.as_str()), "{message:?} in {read}");
    }
}
