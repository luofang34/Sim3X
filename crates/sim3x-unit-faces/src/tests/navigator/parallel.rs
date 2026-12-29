//! The page for a course beside the plan (190-01004-03 Rev. P, sec. 4.3.5).

use sim_glass::Theme;
use sim3x_lines::Seconds;
use sim3x_navigator::{
    Beside, ParallelEnd, ParallelLimit, ParallelTouch, PlanKey, PlanTouch, Touch,
};

use super::bench::Bench;
use super::ink;
use super::planning::{planning, press, press_word};

fn told(bench: &mut Bench, beside: Beside) {
    let mut plan = bench.inputs.plan.unwrap();
    plan.beside = beside;
    bench.inputs.plan = Some(plan);
    bench.wait(0.25);
}

// Fig. 4-51.
#[test]
fn a_course_beside_the_plan_is_set_and_flown() {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    let key = PlanTouch::Key(PlanKey::ParallelTrack);
    press(&mut bench, Touch::Plan(key));
    let page = ink(&bench);
    assert_eq!(page.word("Right").colour, Theme::CYAN);
    assert_eq!(page.word("2 NM").colour, Theme::CYAN);
    for word in ["Parallel Track", "Status", "Parallel track inactive"] {
        assert!(page.says(word), "{word}");
    }
    let touch = PlanTouch::Parallel;
    press_word(&mut bench, "Direction", touch(ParallelTouch::Side));
    assert!(ink(&bench).says("Left"));
    press_word(&mut bench, "Offset", touch(ParallelTouch::Miles));
    press(&mut bench, Touch::Digit(7));
    assert!(ink(&bench).says("7 NM"));
    press(&mut bench, Touch::Enter);
    told(&mut bench, Beside::Impossible);
    let page = ink(&bench);
    assert!(page.says("Parallel track not supported"));
    assert_eq!(page.word("Activate").colour, Theme::DISABLED);
    told(&mut bench, Beside::Possible);
    press_word(&mut bench, "Activate", touch(ParallelTouch::Activate));
}

// Fig. 4-52.
#[test]
fn the_mark_of_a_leg_beside_the_plan_is_magenta_only_where_the_aircraft_flies_to() {
    let mut bench = planning();
    let mut plan = bench.inputs.plan.unwrap();
    for row in plan.rows.iter_mut().flatten() {
        row.is_beside = true;
    }
    bench.inputs.plan = Some(plan);
    bench.wait(0.25);
    let page = ink(&bench);
    let marks = page.words.iter().filter(|word| word.text == "-P");
    let marks: Vec<_> = marks.map(|word| word.colour).collect();
    assert_eq!(marks, [Theme::WHITE, Theme::MAGENTA, Theme::WHITE]);
}

#[test]
fn the_message_counts_the_seconds_that_are_left() {
    let mut bench = planning();
    let end = ParallelEnd {
        left: Seconds::new(41.6).unwrap(),
        limit: Some(ParallelLimit::Turn),
    };
    told(&mut bench, Beside::Flown(Some(end)));
    press(&mut bench, Touch::Messages);
    let page = ink(&bench);
    assert!(page.says("Parallel offset terminating in 42 seconds."));
    // It takes two lines.
    let words: Vec<_> = page.words.iter().map(|word| word.text.as_str()).collect();
    let why = "No parallel track round a turn of more than 120 degrees.";
    assert!(words.join(" ").contains(why), "{words:?}");
}
