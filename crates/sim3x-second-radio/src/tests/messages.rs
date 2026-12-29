use super::*;

/// The list as it stands on the screen.
fn shown(bench: &Bench) -> Vec<Message> {
    match bench.page() {
        Some(PageView::Messages(messages)) => messages.into_iter().flatten().collect(),
        other => panic!("{other:?}"),
    }
}

// 190-02766-02, "Knob Function Indicators" and "View System Messages"
#[test]
fn the_knob_scrolls_the_list_of_messages() {
    let mut bench = Bench::new();
    let open = |bench: &mut Bench| {
        bench.press(Key::Menu).unwrap();
        bench.act(Action::Outer(2)).unwrap();
        bench.press(Key::DoubleKnob).unwrap();
    };
    open(&mut bench);
    bench.inputs.talk = [true, false];
    bench.wait(31.0);
    bench.inputs.talk = [true; 2];
    bench.wait(31.0);
    let [first, second] = [Message::FirstTalkKeyStuck, Message::SecondTalkKeyStuck];
    assert_eq!(shown(&bench), [second, first]);
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(shown(&bench), [first]);
    assert_eq!(bench.told(), [second, first], "they are all still there");
    // It stops at both ends.
    bench.act(Action::Outer(3)).unwrap();
    assert_eq!(shown(&bench), [first]);
    bench.act(Action::Outer(-3)).unwrap();
    assert_eq!(shown(&bench), [second, first]);
    // It begins at the top again when there is no more to scroll, and with the page.
    bench.act(Action::Inner(1)).unwrap();
    bench.inputs.talk = [false, true];
    bench.wait(STEP_S);
    assert_eq!(shown(&bench), [second]);
    bench.inputs.talk = [true; 2];
    bench.wait(31.0);
    assert_eq!(shown(&bench), [first, second]);
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(shown(&bench), [second]);
    bench.press(Key::UpperSoft).unwrap();
    open(&mut bench);
    assert_eq!(shown(&bench), [first, second]);
}
