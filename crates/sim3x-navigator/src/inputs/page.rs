//! What the page that is shown is told.

use crate::home::{ChecklistAnswer, LogsAnswer};
use crate::info::Facts;
use crate::inputs::Inputs;
use crate::map::{PlanInChange, Pointed};
use crate::plan::{Airways, Places, Preview};
use crate::procedures::ProcedureAnswer;
use crate::stations::Answer;
use crate::user::UserAnswer;

/// The answer to what the page that is shown asks. No page asks for two of them, so the unit has
/// room for one.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageAnswer {
    /// To [`Navigator::query`](crate::Navigator::query).
    Stations(Answer),
    /// To [`Navigator::search`](crate::Navigator::search).
    Places(Places),
    /// To [`Navigator::airway_list`](crate::Navigator::airway_list).
    Airways(Airways),
    /// To [`Navigator::preview`](crate::Navigator::preview).
    Preview(Preview),
    /// To [`Navigator::asks_about`](crate::Navigator::asks_about).
    Facts(Facts),
    /// To [`Navigator::asks_user`](crate::Navigator::asks_user).
    User(UserAnswer),
    /// To [`Navigator::asks_procedures`](crate::Navigator::asks_procedures).
    Procedures(ProcedureAnswer),
    /// To [`Navigator::asks_pointed`](crate::Navigator::asks_pointed).
    Pointed(Pointed),
    /// To [`Navigator::asks_edited`](crate::Navigator::asks_edited).
    Edited(PlanInChange),
    /// To [`Navigator::asks_checklists`](crate::Navigator::asks_checklists).
    Checklists(ChecklistAnswer),
    /// To [`Navigator::asks_logs`](crate::Navigator::asks_logs).
    Logs(LogsAnswer),
}

impl Inputs {
    pub(crate) const fn stations(&self) -> Option<&Answer> {
        match &self.page {
            Some(PageAnswer::Stations(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn places(&self) -> Option<&Places> {
        match &self.page {
            Some(PageAnswer::Places(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn airways(&self) -> Option<&Airways> {
        match &self.page {
            Some(PageAnswer::Airways(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn preview(&self) -> Option<&Preview> {
        match &self.page {
            Some(PageAnswer::Preview(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn facts(&self) -> Option<&Facts> {
        match &self.page {
            Some(PageAnswer::Facts(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn user(&self) -> Option<&UserAnswer> {
        match &self.page {
            Some(PageAnswer::User(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn procedures(&self) -> Option<&ProcedureAnswer> {
        match &self.page {
            Some(PageAnswer::Procedures(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn pointed(&self) -> Option<&Pointed> {
        match &self.page {
            Some(PageAnswer::Pointed(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn in_change(&self) -> Option<&PlanInChange> {
        match &self.page {
            Some(PageAnswer::Edited(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn checklists(&self) -> Option<&ChecklistAnswer> {
        match &self.page {
            Some(PageAnswer::Checklists(answer)) => Some(answer),
            _ => None,
        }
    }

    pub(crate) const fn logs(&self) -> Option<&LogsAnswer> {
        match &self.page {
            Some(PageAnswer::Logs(answer)) => Some(answer),
            _ => None,
        }
    }
}
