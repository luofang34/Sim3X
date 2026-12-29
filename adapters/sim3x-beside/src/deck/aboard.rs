//! What the simulator's aircraft is taken to have aboard.

use sim3x_avionics::aircraft::{Aircraft, AudioPanelKind, n642sp};
use sim3x_avionics::suite::settings::DataBarSetup;

/// N642SP, with an audio panel that is worked at the display: the keys of its own panel are in
/// its cockpit, and nobody can press them beside another simulator. The box of the panel stands
/// on the bar and leaves room for the usual number of fields.
pub(super) fn aircraft() -> Aircraft {
    let mut aircraft = n642sp();
    aircraft.fitted.audio_panel = AudioPanelKind::Remote;
    aircraft.data_bar.most_fields = DataBarSetup::default().most_fields;
    aircraft
}
