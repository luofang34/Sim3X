//! What the keys of these pages do.

use sim3x_lines::Refused;

use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::plan::{PlanPage, PlanRequest, PreviewWay, Purpose, Waypoint};
use crate::scroll::Scroll;
use crate::text::Text;

use super::{
    FlyKey, ForRunway, LoadedProcedure, OptionKey, Procedure, ProcedureKind, ProcedureList,
    ProcedureRequest, ProcedureRow, ProcedureTouch, ProcedureWay, SelectionKey, Transition,
    WindowKey,
};

/// A channel has five figures.
const CHANNEL_PLACES: [u32; 2] = [5, 0];

/// A page with procedures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ProcedurePage {
    /// Those in the plan. One that is chosen from here is looked for at this airport, if there is
    /// one, and otherwise where the plan needs it.
    Overview(Option<Text<8>>),
    /// The page on which one is put together.
    Selection(Selection),
    /// A list for that. It stands on it.
    List(ProcedureList, Scroll),
    /// The keypad for a channel of the airport.
    Channel(Text<8>, NumberEntry),
    /// What can be done with the one of a kind that is in the plan.
    Options(ProcedureKind),
    /// The question before it is taken out.
    Removes(ProcedureKind),
}

/// A procedure that is being put together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Selection {
    pub(crate) kind: ProcedureKind,
    pub(crate) airport: Option<Text<8>>,
    pub(crate) chosen: Option<Procedure>,
    pub(crate) transition: Option<Transition>,
    pub(crate) runway: Option<ForRunway>,
}

impl ProcedurePage {
    /// Whether its key at the bottom left throws something away (fig. 6-5, 6-9 and 6-16).
    pub(crate) const fn is_cancelled(self) -> bool {
        matches!(
            self,
            Self::Selection(_) | Self::Channel(..) | Self::Removes(_)
        )
    }
}

impl Selection {
    /// Nothing but where it is looked for.
    const fn at(kind: ProcedureKind, airport: Option<Text<8>>) -> Self {
        Self {
            kind,
            airport,
            chosen: None,
            transition: None,
            runway: None,
        }
    }

    /// The list behind `key`.
    fn list(&self, key: SelectionKey) -> Option<ProcedureList> {
        let (airport, kind) = (self.airport?, self.kind);
        match key {
            SelectionKey::Procedure => Some(ProcedureList::Procedures { airport, kind }),
            SelectionKey::Transition => Some(ProcedureList::Transitions {
                airport,
                key: self.chosen?.key,
            }),
            SelectionKey::Runway => Some(ProcedureList::Runways {
                airport,
                key: self.chosen?.key,
            }),
            _ => None,
        }
    }

    /// The way along it, once nothing is missing.
    pub(crate) fn way(&self) -> Option<ProcedureWay> {
        Some(ProcedureWay {
            airport: self.airport?,
            key: self.chosen?.key,
            transition: match self.transition? {
                Transition::Vectors | Transition::None => None,
                Transition::Fix(ident) => Some(ident),
            },
            runway: match self.runway {
                Some(ForRunway::One(ident)) => Some(ident),
                Some(ForRunway::All) => None,
                None if self.kind == ProcedureKind::Approach => None,
                None => return None,
            },
        })
    }
}

impl Navigator {
    /// Opens the page with the procedures of the plan.
    pub(crate) fn open_procedures(&mut self) {
        self.open_of_procedures(ProcedurePage::Overview(None));
    }

    /// The same from the options of `airport` in the plan (sec. 4.2.1.6). That the page begins
    /// with that airport is assumed.
    pub(crate) fn open_procedures_at(&mut self, airport: Waypoint) -> Result<(), Refused> {
        let airport = Text::new(airport.ident.as_str())?;
        self.open_of_procedures(ProcedurePage::Overview(Some(airport)));
        Ok(())
    }

    /// Opens the list of what `airport` has (sec. 7.2.3).
    pub(crate) fn open_every_procedure(&mut self, airport: Waypoint) -> Result<(), Refused> {
        let airport = Text::new(airport.ident.as_str())?;
        let list = ProcedureList::Every { airport };
        self.open_of_procedures(ProcedurePage::List(list, Scroll::default()));
        Ok(())
    }

    fn open_of_procedures(&mut self, page: ProcedurePage) {
        self.session.pages.open(Page::Procedures(page));
    }

    /// Whether `key` leads anywhere from `selection`.
    pub(crate) fn selection_key_works(&self, selection: &Selection, key: SelectionKey) -> bool {
        match key {
            _ if !key.is_for(selection.kind) => false,
            SelectionKey::Airport => true,
            SelectionKey::Procedure => selection.chosen.is_some() || self.procedure_rows() > 0,
            SelectionKey::Transition | SelectionKey::Runway => selection.chosen.is_some(),
            SelectionKey::Channel => selection.airport.is_some(),
            SelectionKey::Preview | SelectionKey::Load => selection.way().is_some(),
            SelectionKey::LoadAndActivate => self.edits().is_none() && selection.way().is_some(),
        }
    }

    /// The same for the options of the one of `kind` that is in the plan.
    pub(crate) fn option_key_works(&self, kind: ProcedureKind, key: OptionKey) -> bool {
        match key {
            OptionKey::Fly(key) => self.can_fly(key),
            OptionKey::Select => true,
            OptionKey::Remove => self.procedures().loaded(kind).is_some(),
        }
    }

    pub(crate) fn touch_procedures(&mut self, touch: ProcedureTouch) -> Result<(), Refused> {
        let page = match self.session.pages.shown {
            Page::Procedures(page) => page,
            Page::Plan(PlanPage::Preview(page)) => return self.load_previewed(touch, page.way),
            _ => return Err(Refused::KeyInhibited),
        };
        match (touch, page) {
            (ProcedureTouch::Kind(kind), ProcedurePage::Overview(airport)) => {
                self.open_kind(kind, airport)
            }
            (ProcedureTouch::Fly(key), ProcedurePage::Overview(_)) => self.fly(key),
            (ProcedureTouch::Selection(key), ProcedurePage::Selection(selection)) => {
                self.work_selection(key, &selection)
            }
            (ProcedureTouch::Choose(line), ProcedurePage::List(list, scroll)) => {
                let row = self.procedure_row(scroll, line);
                self.choose_row(list, row.ok_or(Refused::KeyInhibited)?)
            }
            (ProcedureTouch::Option(key), ProcedurePage::Options(kind)) => {
                self.work_option(key, kind)
            }
            (ProcedureTouch::Accept, ProcedurePage::Removes(kind)) => {
                self.ask_for(PlanRequest::Procedure(ProcedureRequest::Remove(kind)))?;
                self.leave_options();
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The key of a kind leads to what can be done with the one in the plan, and without one to
    /// the page on which one is put together (sec. 6.4 and 6.6).
    pub(crate) fn open_kind(
        &mut self,
        kind: ProcedureKind,
        at: Option<Text<8>>,
    ) -> Result<(), Refused> {
        let procedures = self.procedures();
        let loaded = procedures.loaded(kind);
        let is_there = |loaded: LoadedProcedure| at.is_none_or(|at| at == loaded.airport);
        if loaded.is_some_and(is_there) {
            self.open_procedure_options(kind);
            return Ok(());
        }
        self.select_at(kind, at.or(procedures.airport(kind)));
        Ok(())
    }

    /// Opens what can be done with the one of `kind` that is in the plan.
    pub(crate) fn open_procedure_options(&mut self, kind: ProcedureKind) {
        self.open_of_procedures(ProcedurePage::Options(kind));
    }

    fn select_at(&mut self, kind: ProcedureKind, airport: Option<Text<8>>) {
        let selection = Selection::at(kind, airport);
        self.open_of_procedures(ProcedurePage::Selection(selection));
        self.lead_on(&selection);
    }

    /// A departure is put together list by list, and its page is seen at the end (sec. 6.2).
    fn lead_on(&mut self, selection: &Selection) {
        if selection.kind != ProcedureKind::Departure {
            return;
        }
        let missing = match selection {
            Selection { chosen: None, .. } => SelectionKey::Procedure,
            Selection {
                transition: None, ..
            } => SelectionKey::Transition,
            Selection { runway: None, .. } => SelectionKey::Runway,
            _ => return,
        };
        if let Some(list) = selection.list(missing) {
            self.open_of_procedures(ProcedurePage::List(list, Scroll::default()));
        }
    }

    fn fly(&mut self, key: FlyKey) -> Result<(), Refused> {
        if !self.can_fly(key) {
            return Err(Refused::KeyInhibited);
        }
        self.ask_for(PlanRequest::Procedure(ProcedureRequest::Fly(key)))?;
        self.session.asks_hold = key == FlyKey::Approach;
        Ok(())
    }

    fn work_selection(&mut self, key: SelectionKey, selection: &Selection) -> Result<(), Refused> {
        if !self.selection_key_works(selection, key) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            SelectionKey::Airport => self.open_ident(Purpose::Procedures),
            SelectionKey::Procedure | SelectionKey::Transition | SelectionKey::Runway => {
                let list = selection.list(key).ok_or(Refused::KeyInhibited)?;
                self.open_of_procedures(ProcedurePage::List(list, Scroll::default()));
                Ok(())
            }
            SelectionKey::Channel => {
                let airport = selection.airport.ok_or(Refused::KeyInhibited)?;
                let channel = selection.chosen.and_then(|chosen| chosen.channel);
                let number = channel.map(|channel| f64::from(channel.number));
                let entry = NumberEntry::new(number, CHANNEL_PLACES);
                self.open_of_procedures(ProcedurePage::Channel(airport, entry));
                Ok(())
            }
            SelectionKey::Preview => {
                self.open_preview(PreviewWay::Procedure(*selection));
                Ok(())
            }
            SelectionKey::Load => self.load_procedure(selection, false),
            SelectionKey::LoadAndActivate => self.load_procedure(selection, true),
        }
    }

    /// The key at the right of the picture of a procedure: the one that also has an approach
    /// flown, as in fig. 6-20, or, for a plan that nobody flies, the one that only loads it.
    pub(crate) fn key_of_preview(&self, kind: ProcedureKind) -> SelectionKey {
        match (kind, self.edits()) {
            (ProcedureKind::Approach, None) => SelectionKey::LoadAndActivate,
            _ => SelectionKey::Load,
        }
    }

    fn load_previewed(&mut self, touch: ProcedureTouch, way: PreviewWay) -> Result<(), Refused> {
        let PreviewWay::Procedure(selection) = way else {
            return Err(Refused::KeyInhibited);
        };
        let key = self.key_of_preview(selection.kind);
        if touch != ProcedureTouch::Selection(key) {
            return Err(Refused::KeyInhibited);
        }
        self.work_selection(key, &selection)
    }

    /// The plan is shown once a procedure is on its way into it (sec. 6.4).
    fn load_procedure(&mut self, selection: &Selection, activates: bool) -> Result<(), Refused> {
        let way = selection.way().ok_or(Refused::KeyInhibited)?;
        let request = ProcedureRequest::Load { way, activates };
        self.ask_for(PlanRequest::Procedure(request))?;
        self.session.asks_hold = activates;
        if matches!(self.session.pages.shown, Page::Plan(PlanPage::Preview(_))) {
            // The page on which it was put together lies behind its picture.
            self.session.pages.back();
        }
        while matches!(self.session.pages.shown, Page::Procedures(_)) {
            if !self.session.pages.back() {
                break;
            }
        }
        match self.session.pages.shown {
            // The way to one that was asked for at a waypoint led over its options.
            Page::Plan(_) => self.back_to_plan(),
            _ => self.open_plan(),
        }
        Ok(())
    }

    /// Takes the airport that was entered. What was chosen at another is none here.
    pub(crate) fn choose_airport(&mut self, airport: Waypoint) -> Result<(), Refused> {
        let airport = Text::new(airport.ident.as_str())?;
        self.back_to_plan();
        let Page::Procedures(ProcedurePage::Selection(selection)) = &mut self.session.pages.shown
        else {
            return Err(Refused::KeyInhibited);
        };
        if selection.airport != Some(airport) {
            *selection = Selection::at(selection.kind, Some(airport));
        }
        Ok(())
    }

    /// Takes the row of a list that is touched, and goes back to the page of the procedure. From
    /// all that an airport has that page is opened first (fig. 7-8).
    fn choose_row(&mut self, list: ProcedureList, row: ProcedureRow) -> Result<(), Refused> {
        let (ProcedureList::Every { airport }, ProcedureRow::Procedure(chosen)) = (list, row)
        else {
            return self.take_row(row);
        };
        let selection = Selection::at(chosen.kind, Some(airport));
        self.open_of_procedures(ProcedurePage::Selection(selection));
        self.take_row(row)
    }

    /// Takes the approach that has the channel in the field. Of several that have it the crew
    /// chooses one from a list (sec. 6.4).
    pub(crate) fn enter_channel(&mut self) -> Result<(), Refused> {
        let first = self.procedure_row(Scroll::default(), 0);
        let first = first.ok_or(Refused::KeyInhibited)?;
        if self.procedure_rows() == 1 {
            return self.take_row(first);
        }
        let (list, scroll) = self.procedure_list().ok_or(Refused::KeyInhibited)?;
        self.open_of_procedures(ProcedurePage::List(list, scroll));
        Ok(())
    }

    fn take_row(&mut self, row: ProcedureRow) -> Result<(), Refused> {
        while let Page::Procedures(ProcedurePage::List(..) | ProcedurePage::Channel(..)) =
            self.session.pages.shown
        {
            if !self.session.pages.back() {
                break;
            }
        }
        let Page::Procedures(ProcedurePage::Selection(selection)) = &mut self.session.pages.shown
        else {
            return Err(Refused::KeyInhibited);
        };
        match row {
            ProcedureRow::Procedure(chosen) => {
                selection.chosen = Some(chosen);
                selection.transition = chosen.transition;
                selection.runway = chosen.runway;
            }
            ProcedureRow::Transition(chosen) => selection.transition = Some(chosen),
            ProcedureRow::Runway(chosen) => selection.runway = Some(chosen),
        }
        let selection = *selection;
        self.lead_on(&selection);
        Ok(())
    }

    /// Another one is looked for where the one in the plan is.
    fn work_option(&mut self, key: OptionKey, kind: ProcedureKind) -> Result<(), Refused> {
        if !self.option_key_works(kind, key) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            OptionKey::Fly(key) => {
                self.fly(key)?;
                self.leave_options();
                Ok(())
            }
            OptionKey::Select => {
                self.select_at(kind, self.procedures().airport(kind));
                Ok(())
            }
            // That it is asked first is assumed.
            OptionKey::Remove => {
                self.open_of_procedures(ProcedurePage::Removes(kind));
                Ok(())
            }
        }
    }

    fn leave_options(&mut self) {
        while let Page::Procedures(ProcedurePage::Options(_) | ProcedurePage::Removes(_)) =
            self.session.pages.shown
        {
            if !self.session.pages.back() {
                return;
            }
        }
    }

    /// The window at the missed approach point goes once the plan has done what it is told.
    pub(crate) fn answer_window(&mut self, key: WindowKey) -> Result<(), Refused> {
        let window = self.window().ok_or(Refused::KeyInhibited)?;
        if !window.keys().contains(&key) {
            return Err(Refused::KeyInhibited);
        }
        let request = match key {
            WindowKey::Remain => Some(ProcedureRequest::RemainSuspended),
            WindowKey::Missed => Some(ProcedureRequest::Fly(FlyKey::Missed)),
            WindowKey::SkipHold => Some(ProcedureRequest::SkipHold),
            WindowKey::FlyHold => None,
        };
        if let Some(request) = request {
            self.ask_for(PlanRequest::Procedure(request))?;
        }
        self.session.asks_hold = false;
        Ok(())
    }
}
