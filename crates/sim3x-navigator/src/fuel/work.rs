//! What the crew does with the fuel at the start pages.

use sim3x_lines::Refused;

use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::{Page, StartPage};

use super::FuelField;

impl Navigator {
    /// An empty field is refused; that is assumed.
    pub(crate) fn enter_fuel(
        &mut self,
        field: FuelField,
        entry: &NumberEntry,
    ) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        let unit = self.memory.settings.units.fuel;
        let litres = unit.to_litres(value, self.setup.fuel_density);
        self.memory.fuel.set(field, litres);
        self.go_back()
    }

    /// A key that opens the keypad for `field`. Each stands on one page only.
    pub(crate) fn open_fuel(&mut self, field: FuelField) -> Result<(), Refused> {
        let place = match field {
            FuelField::OnBoard | FuelField::Flow => Page::Start(StartPage::SelfTest),
            FuelField::Full | FuelField::Tabs => Page::Capacities,
        };
        if self.session.pages.shown != place {
            return Err(Refused::KeyInhibited);
        }
        let entry = NumberEntry::new(self.fuel(field), field.places());
        self.session.pages.open(Page::Fuel(field, entry));
        Ok(())
    }

    /// The value in `field`, in the unit that is chosen (NPW-025).
    pub(crate) fn fuel(&self, field: FuelField) -> Option<f64> {
        let unit = self.memory.settings.units.fuel;
        let litres = self.memory.fuel.litres(field);
        litres.map(|litres| unit.of_litres(litres, self.setup.fuel_density))
    }

    /// 'Full' and 'Tabs' put the stored capacity into the field (NPW-023).
    pub(crate) fn fill_with(&mut self, capacity: FuelField) -> Result<(), Refused> {
        let stored = self.fuel(capacity);
        match &mut self.session.pages.shown {
            Page::Fuel(FuelField::OnBoard, entry) => {
                entry.fill(stored.ok_or(Refused::KeyInhibited)?);
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    pub(crate) fn open_capacities(&mut self) -> Result<(), Refused> {
        match self.session.pages.shown {
            Page::Fuel(FuelField::OnBoard, _) => {
                self.session.pages.open(Page::Capacities);
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }
}
