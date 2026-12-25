//! A setting of the map as it stands in the window: its name, what is chosen, and how much
//! of it where the choice has an amount.

use sim_glass::{ButtonLook, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::command::Command;

use super::super::super::act::{Act, Choices, Popup};
use super::super::super::forms;
use super::super::super::style::bold;

/// Height of a setting, pixels.
pub(super) const TALL: f32 = 125.0;
/// Height of its buttons, pixels.
const BUTTON: f32 = 76.0;
/// Room round its buttons, pixels.
const GAP: f32 = 6.0;

/// How much of what is chosen.
#[derive(Debug, Clone)]
pub(super) enum Amount {
    /// Typed on a keypad.
    Typed(String, Act),
    /// Between a button that lowers it and one that raises it.
    Stepped(String, Box<[Act; 2]>),
}

/// A setting: a button that opens the list it is chosen from, and its amount.
#[derive(Debug, Clone)]
pub(super) struct Field {
    choices: Choices,
    amount: Option<Amount>,
    /// It can be chosen now.
    enabled: bool,
}

impl Field {
    /// The setting `name`, one of `options`: their names and what choosing each does.
    pub(super) fn new(name: &str, chosen: usize, options: Vec<(String, Act)>) -> Self {
        let choices = Choices {
            title: name.to_owned(),
            options,
            chosen: Some(chosen),
        };
        Self {
            choices,
            amount: None,
            enabled: true,
        }
    }

    /// One of two things: `names` has first what it is while `on`.
    pub(super) fn either(
        name: &str,
        on: bool,
        names: [&str; 2],
        set: impl Fn(bool) -> Command,
    ) -> Self {
        let options = names.into_iter().zip([true, false]);
        let options = options.map(|(name, on)| (name.to_owned(), Act::SendClose(set(on))));
        Self::new(name, usize::from(!on), options.collect())
    }

    /// The same setting with how much of it.
    pub(super) fn with(mut self, amount: Amount) -> Self {
        self.amount = Some(amount);
        self
    }

    /// The same setting, greyed and dead unless `enabled`.
    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws it in `cell`: the choice at the right, its amount left of it.
    pub(super) fn draw(self, ui: &mut Ui<'_, '_, Act>, cell: Rect) {
        ui.canvas.frame(cell, 1.0, forms::ROUND_ROW);
        let name = pt(cell.x + 5.0, cell.y + 16.5);
        let style = bold(PageCaps::ROW, Theme::WHITE).left();
        ui.canvas
            .text_fitted(name, style, cell.w - 16.0, &self.choices.title);
        let (_, foot) = cell.split_bottom(BUTTON + GAP);
        let wide = (foot.w - 3.0 * GAP) / 2.0;
        let half = Rect::new(foot.x + GAP, foot.y, wide, BUTTON);
        let right = Rect::new(foot.right() - GAP - wide, foot.y, wide, BUTTON);
        match &self.amount {
            Some(Amount::Typed(shown, act)) => {
                forms::valued(
                    ui,
                    half,
                    shown,
                    ButtonLook::default().sized(PageCaps::ROW),
                    act.clone(),
                );
            }
            Some(Amount::Stepped(shown, acts)) => {
                let [less, more] = &**acts;
                forms::steps(ui, half, shown, [less, more], None);
            }
            None => {}
        }
        let chosen = self
            .choices
            .chosen
            .and_then(|at| self.choices.options.get(at));
        let chosen = chosen.map(|(name, _)| name.clone()).unwrap_or_default();
        if !self.enabled {
            let look = ButtonLook::default().enabled(false);
            return ui.button(right, &chosen, look, Act::Nothing);
        }
        let open = Act::Open(Popup::Choices(Box::new(self.choices)));
        forms::drop_down(ui, right, &chosen, open);
    }
}
