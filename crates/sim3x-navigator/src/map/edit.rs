//! The plan while the crew changes it on the map (190-01004-03 Rev. P, "Graphically Edit Flight Plan
//! Mode").
//!
//! The unit says what the fingers do. What the plan would be then is worked out by whoever flies by
//! it, and that one also keeps it: until 'Done' nothing is changed.

use sim3x_lines::Refused;

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{PlanRequest, PointName, Waypoint};
use crate::user::Spot;

use super::{MapPage, Pan, Pointing};

/// Of so many waypoints that lie close together the crew can choose one. Assumed: as many as there
/// is room for.
pub const OFFERED: usize = 6;
/// So many names of the plan stand over the map: its first waypoint, and the last ones.
pub const NAMED: usize = 4;

/// The page on which that is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Editing {
    /// The middle of the map.
    pub(crate) centre: Spot,
    hand: Option<Hand>,
}

/// A finger on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hand {
    /// Where it came down.
    from: Spot,
    /// Where it is now, once it has moved.
    to: Option<Spot>,
}

/// A touch of that page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditTouch {
    /// A finger comes down on this place of the map.
    Hold(Spot),
    /// It has moved.
    Pull {
        /// Where it is now.
        to: Spot,
        /// What the middle of the map is if that goes with the finger.
        centre: Spot,
    },
    /// It is lifted after that.
    Drop,
    /// It has gone away without having done anything.
    LetGo,
    /// It is lifted where it came down.
    Enter(Spot),
    /// One of the waypoints from which the crew has to choose.
    Choose(usize),
    /// 'Undo'.
    Undo,
    /// 'Done'.
    Done,
}

/// What is asked for the plan in change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditRequest {
    /// What lies at this place comes to the end of the plan.
    Enter(Pointing),
    /// What of the plan lies at the first place is pulled to the second one: a leg leads over what
    /// lies there, and what is pulled to where nothing lies goes out of the plan.
    Pull(Pointing, Pointing),
    /// It is this one of the waypoints that are [offered](PlanInChange::offered).
    Choose(usize),
    /// The last step is taken back.
    Undo,
    /// The plan that is flown becomes the changed one.
    Done,
}

/// What the unit wants to know of the plan in change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditAsked {
    /// Where the finger came down that is on the map.
    pub finger: Option<Pointing>,
}

/// The answer to that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanInChange {
    /// What was asked.
    pub asked: EditAsked,
    /// Something of the plan lies there, which goes with the finger.
    pub is_held: bool,
    /// How many waypoints the plan has.
    pub count: usize,
    /// Its first waypoint and the last ones, in their order. All of them if it has no more.
    pub names: [PointName; NAMED],
    /// There is something to be done to the plan that is flown.
    pub is_changed: bool,
    /// The last step can be taken back.
    pub has_way_back: bool,
    /// Several waypoints lie where the crew has put something.
    pub offered: Option<Offered>,
}

/// Several waypoints, of which the crew has to say which one it means (fig. 8-46).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offered {
    /// Where they lie.
    pub at: Spot,
    /// They, the nearest first.
    pub waypoints: [Option<Waypoint>; OFFERED],
}

impl Editing {
    /// The page behind the one on which the map was moved so.
    pub(super) const fn after(pan: Pan) -> Self {
        Self {
            centre: pan.centre,
            hand: None,
        }
    }

    /// Where the finger came down that is on the map, and where it is.
    pub(crate) const fn pulled(&self) -> Option<(Spot, Spot)> {
        match self.hand {
            Some(Hand { from, to: Some(to) }) => Some((from, to)),
            _ => None,
        }
    }
}

impl Navigator {
    /// The crew changes the plan on the map, also while the menu of that lies over it. Whoever
    /// flies by the plan keeps the changed one so long.
    pub fn edits_on_map(&self) -> bool {
        let is_it = |page: Page| matches!(page, Page::Map(MapPage::Editing(_)));
        self.is_started() && self.session.pages.down().any(is_it)
    }

    /// What the unit wants to know of the plan in change, while it shows that.
    pub fn asks_edited(&self) -> Option<EditAsked> {
        let page = self.editing().filter(|_| self.is_started())?;
        Some(EditAsked {
            finger: page.hand.map(|hand| self.pointing(hand.from, 0)),
        })
    }

    pub(crate) const fn editing(&self) -> Option<Editing> {
        match self.session.pages.shown {
            Page::Map(MapPage::Editing(page)) => Some(page),
            _ => None,
        }
    }

    /// Whether the finger has hold of something of the plan. None until somebody has told.
    pub(crate) fn has_hold(&self) -> Option<bool> {
        let asked = self.asks_edited()?;
        let answer = self.inputs.in_change();
        let answer = answer.filter(|answer| answer.asked == asked)?;
        Some(answer.is_held)
    }

    pub(super) fn touch_edited(&mut self, page: Editing, touch: EditTouch) -> Result<(), Refused> {
        let mut after = Editing { hand: None, ..page };
        let answer = self.inputs.in_change();
        let request = match touch {
            EditTouch::Hold(from) => {
                after.hand = Some(Hand { from, to: None });
                None
            }
            EditTouch::Pull { to, centre } => {
                after.hand = page.hand.map(|hand| Hand {
                    to: Some(to),
                    ..hand
                });
                // Where nothing of the plan lies the finger moves the map. That is assumed.
                if self.has_hold() == Some(false) {
                    after = Editing { centre, ..page };
                }
                None
            }
            EditTouch::Drop => page
                .pulled()
                .filter(|_| self.has_hold() != Some(false))
                .map(|ends| {
                    let (from, to) = ends;
                    EditRequest::Pull(self.pointing(from, 0), self.pointing(to, 0))
                }),
            EditTouch::LetGo => None,
            EditTouch::Enter(at) => Some(EditRequest::Enter(self.pointing(at, 0))),
            EditTouch::Choose(nth) => {
                let offered = answer.and_then(|answer| answer.offered);
                let waypoints = offered.iter().flat_map(|offered| offered.waypoints);
                waypoints.flatten().nth(nth).ok_or(Refused::KeyInhibited)?;
                Some(EditRequest::Choose(nth))
            }
            EditTouch::Undo => {
                let can = answer.is_some_and(|answer| answer.has_way_back);
                Some(
                    can.then_some(EditRequest::Undo)
                        .ok_or(Refused::KeyInhibited)?,
                )
            }
            EditTouch::Done => {
                let can = answer.is_some_and(|answer| answer.is_changed);
                Some(
                    can.then_some(EditRequest::Done)
                        .ok_or(Refused::KeyInhibited)?,
                )
            }
        };
        if let Some(request) = request {
            self.ask_for(PlanRequest::OnMap(request))?;
        }
        self.session.pages.shown = Page::Map(MapPage::Editing(after));
        if touch == EditTouch::Done {
            self.session.pages.back();
        }
        Ok(())
    }
}
