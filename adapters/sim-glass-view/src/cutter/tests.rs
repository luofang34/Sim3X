//! What goes when a sheet is more than the renderer takes.

use sim_glass::{CanvasBuffers, Faces, Keep, Rect, SceneSlot, Theme};

use super::{Cutter, Screen, staying};

const SCREEN: Screen = Screen {
    design: [100.0, 100.0],
    physical: [100, 100],
};

/// A scene of so many squares, which are as many times six corners.
fn squares(count: u16, keep: Keep) -> SceneSlot {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let scene = buffers.scene(|c| {
        for square in 0..count {
            c.fill(Rect::new(f32::from(square), 0.0, 1.0, 1.0), Theme::RED);
        }
    });
    SceneSlot {
        rect: Rect::new(0.0, 0.0, 100.0, 100.0),
        scene: scene.unwrap(),
        keep,
    }
}

#[test]
fn what_matters_least_goes_first_and_no_more_than_must() {
    let sizes = [
        (Keep::Long, 10),
        (Keep::Always, 10),
        (Keep::Least, 10),
        (Keep::Less, 10),
        (Keep::Least, 10),
    ];
    let left = |most| staying(&sizes, most);
    assert_eq!(left(50), [true, true, true, true, true]);
    assert_eq!(left(49), [true, true, false, true, true]);
    assert_eq!(left(30), [true, true, false, true, false]);
    assert_eq!(left(20), [true, true, false, false, false]);
    assert_eq!(left(10), [false, true, false, false, false]);
    assert_eq!(left(0), [false, true, false, false, false]);
}

#[test]
fn a_sheet_that_is_too_much_keeps_what_never_goes() {
    let mut cutter = Cutter::new(Faces::load().unwrap());
    let kept = [squares(4, Keep::Always)];
    let least = cutter.cut_within(&kept, SCREEN, u64::MAX).unwrap().len();
    let more = [
        squares(40, Keep::Less),
        squares(4, Keep::Always),
        squares(20, Keep::Least),
    ];
    let all = cutter.cut_within(&more, SCREEN, u64::MAX).unwrap().len();
    assert_eq!(all, least * 16);
    let bytes =
        |vertices: usize| (vertices * std::mem::size_of::<sim_render::VectorVertex>()) as u64;
    let mut within = |most| cutter.cut_within(&more, SCREEN, most).unwrap().len();
    assert_eq!(within(bytes(all) - 1), least * 11);
    assert_eq!(within(bytes(least * 11) - 1), least);
    // The renderer says no to this one: nothing that never goes is dropped in silence.
    assert_eq!(within(1), least);
}
