//! No word of a window runs into its neighbour, or is cut.

use sim_glass::{Faces, Rect};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::load::LoadCommand;
use sim3x_avionics::suite::settings::DataField;

use super::super::crew::Crew;
use super::crowding::crowded;
use super::{Painted, painted};
use crate::unit::Key;
use crate::unit::act::{Act, FieldPlace, Popup, Tool};
use crate::unit::painter::SCREEN;

/// What is wrong with the words of the window that lies over everything else.
fn wrong(crew: &Crew) -> Vec<String> {
    let items = painted(&Faces::load().unwrap(), crew.frame());
    let covers = |at: &Rect| at.w > 500.0 && at.h > 400.0 && at.right() > 730.0;
    let ground = items
        .iter()
        .rposition(|item| matches!(item, Painted::Surface(at) if covers(at)));
    crowded(&items[ground.unwrap()..], SCREEN)
}

#[test]
fn no_name_of_a_data_field_runs_into_what_it_stands_for() {
    let bar: Vec<DataField> = DataField::of_the_bar(&Crew::aboard().flier.suite.aircraft).collect();
    let page = DataField::of_the_page(&Crew::aboard().flier.suite.aircraft).collect();
    for (place, offered) in [(FieldPlace::Bar(0), bar), (FieldPlace::Page(0), page)] {
        let mut crew = Crew::aboard();
        crew.open(Popup::Field(place));
        for field in offered {
            crew.reach(|act| *act == Act::Field(field));
            assert_eq!(wrong(&crew), Vec::<String>::new(), "{field:?}");
        }
    }
}

#[test]
fn no_figure_of_the_balance_is_cut_or_runs_into_another() {
    for case in 0..8_u8 {
        let [whole, by_moment, kilograms] = [1, 2, 4].map(|bit| case & bit != 0);
        let mut crew = Crew::aboard();
        if whole {
            crew.hold(Key::Back);
        }
        let mut units = crew.flier.suite.settings.units;
        units.kilograms = kilograms;
        crew.flier.send(Command::Set(Setting::Units(units)));
        crew.flier
            .send(Command::Load(LoadCommand::ByMoment(by_moment)));
        crew.open(Popup::Tool(Tool::WeightBalance));
        let told = (whole, by_moment, kilograms);
        assert_eq!(wrong(&crew), Vec::<String>::new(), "{told:?}");
    }
}
