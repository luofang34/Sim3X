//! What is set on the pages of the transponder, and the display.

use sim3x_transponder::{Key as Pressed, Message, Order, Page, Transponder};

use super::*;

impl Bench {
    fn screen(&self) -> sim3x_transponder::Screen {
        self.stack.transponder().unwrap().screen().unwrap()
    }

    fn press_all(&mut self, keys: &[Pressed]) {
        for key in keys {
            let unit: &mut Transponder = self.stack.transponder_mut().unwrap();
            assert_eq!(unit.work(Order::Key(*key)), Ok(()), "{key:?}");
            self.step();
        }
    }
}

/// 190-01499-00 Rev. H, sec. 2.5 and 3.1: both can be set in either place.
#[test]
fn what_is_set_on_a_page_of_n642sp_stands_on_the_display() {
    let mut bench = Bench::new();
    bench.press_all(&[Pressed::Enter, Pressed::Enter]);
    bench.press_all(&[Pressed::Digit(7), Pressed::Digit(1), Pressed::Enter]);
    assert_eq!(bench.suite.radios.transponder.flight_id, "71");
    let broadcasts = |bench: &Bench| bench.suite.radios.transponder.broadcasts;
    assert!(broadcasts(&bench));
    bench.press_all(&[Pressed::Digit(9), Pressed::Cursor, Pressed::Enter]);
    assert!(!broadcasts(&bench));
}

/// It is lit as the display beside it is.
#[test]
fn its_screen_follows_the_light_in_the_cockpit() {
    let mut bench = Bench::new();
    let light = |bench: &Bench| bench.stack.transponder().unwrap().light();
    bench.readings.cockpit_lux = None;
    bench.step();
    assert_eq!(light(&bench), None);
    bench.readings.cockpit_lux = Some(5.0);
    bench.step();
    let by_night = light(&bench).unwrap();
    bench.readings.cockpit_lux = Some(20_000.0);
    bench.step();
    assert!(light(&bench).unwrap() > by_night);
}

/// Sec. 7.2: it says so when it gets no position, and flies on with what it has.
#[test]
fn it_has_messages_while_the_navigator_gives_no_position() {
    let mut bench = Bench::new();
    bench.wait(60.0);
    assert!(!bench.screen().has_message, "{:?}", bench.screen());
    bench.told.feeds.navigator = DEAD;
    bench.wait(2.0);
    bench.press_all(&[Pressed::Function; 3]);
    bench.press_all(&[Pressed::Digit(9), Pressed::Digit(9)]);
    assert!(matches!(
        bench.screen().page,
        Page::Messages { count: 2, .. }
    ));
    bench.press_all(&[Pressed::Cursor, Pressed::Enter, Pressed::Digit(9)]);
    let page = bench.screen().page;
    let position = Message::PositionInput;
    assert!(matches!(page, Page::Message { message, .. } if message == position));
}
