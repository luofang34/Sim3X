//! What a hand can do to the unit.

use sim3x_lines::RadioRequest;

use crate::field::FieldTab;
use crate::home::{HomeKey, UtilityTouch};
use crate::info::InfoTouch;
use crate::map::MapTouch;
use crate::nearest::NearestTouch;
use crate::plan::{GuidanceTouch, PlanTouch};
use crate::procedures::{ProcedureTouch, WindowKey};
use crate::stations::Filter;
use crate::system::{Amount, Setting, SubKey, Switch, SystemKey};
use crate::user::UserTouch;

/// A key of the frame, or a knob that can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// The HOME key.
    Home,
    /// The key for a direct course.
    DirectTo,
    /// The press of the volume knob.
    VolumeKnob,
    /// The press of the small one of the double knob.
    SmallKnob,
}

/// A knob that can be turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Knob {
    /// The one for the volume.
    Volume,
    /// The large one of the double knob.
    Large,
    /// The small one of the double knob.
    Small,
}

/// Something done to the unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// A key goes down.
    Down(Key),
    /// A key is let go.
    Up(Key),
    /// A knob is turned by so many clicks, clockwise with a positive number.
    Turn(Knob, i32),
    /// The display asks something of the radios over its line.
    Ask(RadioRequest),
    /// The picture is touched.
    Touch(Touch),
}

/// What is touched on the picture. Whoever draws it knows where each of them stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    /// Any place, on a page that has no keys.
    Anywhere,
    /// 'Continue'.
    Continue,
    /// 'Back', or 'Cancel' in its place.
    Back,
    /// 'MSG'.
    Messages,
    /// 'Up'.
    Up,
    /// 'Down'.
    Down,
    /// A list is dragged, so many of its rows further down. A negative number goes back up.
    Drag(i32),
    /// A key of the Home page.
    Home(HomeKey),
    /// A figure of the keypad, 0 to 9.
    Digit(u8),
    /// The point of the keypad.
    Point,
    /// The key that erases.
    Erase,
    /// 'Enter'.
    Enter,
    /// 'Update'.
    Update,
    /// A database in the list of updates, by its place there, which is taken or left out.
    Choose(usize),
    /// 'Fuel on Board'.
    FuelOnBoard,
    /// 'Fuel Flow'.
    FuelFlow,
    /// 'Full'.
    Full,
    /// 'Tabs'.
    Tabs,
    /// 'Set Full/Tabs'.
    SetCapacities,
    /// The key of the full capacity.
    FullCapacity,
    /// The key of the capacity up to the tabs.
    TabCapacity,
    /// The window of the active frequency.
    ActiveWindow,
    /// The window of the standby frequency.
    StandbyWindow,
    /// 'XFER'.
    Transfer,
    /// 'MON'.
    Monitor,
    /// Yes, to a question over the page.
    Confirm,
    /// No, to a question over the page.
    Decline,
    /// 'Find'.
    Find,
    /// A key of the page behind 'Find'.
    FindBy(FindKey),
    /// Another choice behind the key 'Filter'.
    Filter(Filter),
    /// The key of an entry in a list of frequencies, by its place in view.
    Line(usize),
    /// 'More Information' of an entry, by its place in view.
    MoreInformation(usize),
    /// The frequency on the page with its details.
    DetailedFrequency,
    /// 'Add User Frequency'.
    AddOwn,
    /// 'Edit' beside an own frequency, by its place in view.
    EditOwn(usize),
    /// 'Name' of an own frequency.
    OwnName,
    /// 'Frequency' of an own frequency.
    OwnFrequency,
    /// 'Delete' of an own frequency.
    DeleteOwn,
    /// A sign of the keyboard.
    Sign(char),
    /// The keyboard is swept to the side, by so many of its sets, or signs of the slider.
    Sweep(i32),
    /// A key of the System page.
    System(SystemKey),
    /// A key that leads to a page below one of the System pages.
    Sub(SubKey),
    /// The key of a setting with a list.
    Setting(Setting),
    /// Another list for the field at the right.
    Tab(FieldTab),
    /// A value, by its place in the whole list.
    Choice(usize),
    /// A key that switches something.
    Switch(Switch),
    /// The key of a setting that is typed.
    Amount(Amount),
    /// The key that changes between ahead and behind, or east and west.
    OtherSide,
    /// An arrow beside a level.
    Arrow {
        /// The one that makes it more.
        is_up: bool,
    },
    /// The field at the right.
    Field,
    /// Something on a page with the flight plan.
    Plan(PlanTouch),
    /// Something on the page with the guidance along it.
    Guidance(GuidanceTouch),
    /// Something on a page with what is known of a waypoint.
    Info(InfoTouch),
    /// Of a page with what is nearest to the aircraft.
    Nearest(NearestTouch),
    /// Something on a page with procedures.
    Procedures(ProcedureTouch),
    /// Something on the page with the map.
    Map(MapTouch),
    /// Something on a page of the utilities.
    Utility(UtilityTouch),
    /// Something on a page with the waypoints of the crew.
    User(UserTouch),
    /// A key of the window at the missed approach point.
    Window(WindowKey),
}

/// A key of the page behind 'Find' (NTN-024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FindKey {
    /// Those that were tuned lately.
    Recent,
    /// Those of the nearest stations.
    Nearest,
    /// Those of the flight plan.
    FlightPlan,
    /// Those of the crew.
    User,
}

impl FindKey {
    /// Every key, in their order.
    pub const ALL: [Self; 4] = [Self::Recent, Self::Nearest, Self::FlightPlan, Self::User];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Nearest => "Nearest",
            Self::FlightPlan => "Flight Plan",
            Self::User => "User",
        }
    }
}
