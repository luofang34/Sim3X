//! The words beside the knobs.

use crate::action::Key;
use crate::frequency::Side;
use crate::home::{ReminderPage, UtilityPage};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{DirectTab, FindPage, GuidancePage, PlanPage};
use crate::procedures::ProcedurePage;
use crate::user::UserPage;

/// What the knobs do at the moment (NUN-010): what turning does, and what a press does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobWords {
    /// Beside the volume knob.
    pub volume: [&'static str; 2],
    /// Beside the double knob.
    pub double: [&'static str; 2],
}

impl Navigator {
    pub(super) fn knob_words(&self) -> KnobWords {
        let (keys, side) = (&self.session.keys, self.session.tuner.side);
        KnobWords {
            volume: match side {
                // While it is held it leads to the emergency frequency (NCM-015).
                _ if keys.is_down(Key::VolumeKnob) => ["Hold for 121.50", ""],
                Side::Com => ["Com Vol", "Psh Sq"],
                Side::Nav => ["Nav Vol", "Psh ID"],
            },
            double: if keys.is_down(Key::SmallKnob) {
                ["Hold for Flip-Flop", ""]
            } else {
                self.double_words(side)
            },
        }
    }

    const fn double_words(&self, side: Side) -> [&'static str; 2] {
        let turning = match side {
            Side::Com => "Com Freq",
            Side::Nav => "Nav Freq",
        };
        match self.shown() {
            Page::Dial(_) => [turning, "Psh Enter"],
            Page::Fuel(..)
            | Page::Amount(..)
            | Page::Plan(PlanPage::Number(..))
            | Page::Guidance(GuidancePage::Course(_))
            | Page::Procedures(ProcedurePage::Channel(..))
            | Page::User(UserPage::Number(..) | UserPage::Coordinates(_)) => {
                ["Num Entry", "Psh Enter"]
            }
            Page::Utilities(page) if page.entry().is_some() => ["Num Entry", "Psh Enter"],
            Page::OwnName(..)
            | Page::Plan(PlanPage::Ident(_) | PlanPage::Find(_, FindPage::Words(..)))
            | Page::User(UserPage::Name(_) | UserPage::Comment(_))
            | Page::Utilities(UtilityPage::Reminders(ReminderPage::Words(_))) => {
                ["Text Entry", "Psh Enter"]
            }
            Page::Plan(PlanPage::Direct(page)) if matches!(page.tab, DirectTab::Waypoint) => {
                ["Edit Wpt", "Psh Activate"]
            }
            Page::Own(..) => [turning, "Psh Enter"],
            Page::Utilities(page) if page.has_enter() => [turning, "Psh Enter"],
            _ => match side {
                Side::Com => [turning, "Psh Nav"],
                Side::Nav => [turning, "Psh Com"],
            },
        }
    }
}
