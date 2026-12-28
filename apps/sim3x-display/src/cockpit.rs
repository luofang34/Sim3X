//! The panel on a screen inside a simulator's cockpit, whose plugin asks for the picture.
//!
//! The session and the panel are those of the window. Only the picture goes elsewhere, and the
//! hands come from there.

mod controls;
mod easel;
#[cfg_attr(not(windows), path = "cockpit/lender_of_none.rs")]
mod lender;
mod lending;
#[cfg(test)]
mod tests;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use sim_glass::TouchPhase;
use sim_glass_link::DEFAULT_PORT;
use sim3x_cockpit::{Control, Heard, Phase, Said, Server, Worked};
use tracing::{info, warn};

use crate::arguments::Arguments;
use crate::bell::Bell;
use crate::error::DisplayError;
use crate::places::Places;
use crate::session::{Session, Status};
use crate::sound::{Sound, Stand};
use controls::{glass, is_between, place_of};
use easel::Easel;
use lending::{Lending, Turn};

/// The longest time between two pictures of the demonstration, which goes on with them. One is
/// drawn at once when the crew does something and when new avionics have come.
const FRAME: Duration = Duration::from_millis(33);
/// The same beside a simulator, for what changes without it, such as maps that are loaded. Its
/// avionics come sooner; a picture drawn just before they do would only hold them up.
const WITHOUT_NEWS: Duration = Duration::from_millis(50);
/// The time between two searches for a simulator. Nobody is there to ask for one.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
/// The finger on the picture.
const FINGER: u32 = 0;
/// The first of the fingers on the cockpit's own controls, one for each.
const CONTROLS: u32 = 1;

/// Shows the panel to the cockpit that asks for it at `address`, for as long as the program
/// runs.
///
/// # Errors
///
/// When the address cannot be listened on, or there is no graphics processor or no lettering to
/// draw the panel with.
pub(crate) fn run_blocking(arguments: &Arguments, address: SocketAddr) -> Result<(), DisplayError> {
    let places = Places::of_user();
    // It is another unit than the one in the window, and both may run.
    let memory = places.memory.join("cockpit");
    if let Err(error) = std::fs::create_dir_all(&memory) {
        warn!(%error, "nothing will be kept for the next time");
    }
    let session = Session::begin(memory, DEFAULT_PORT, arguments.clone());
    let sound = Sound::new(Stand::Cockpit, &places.memory);
    let mut unit = Unit::new(address, (session, sound), places.tiles)?;
    if arguments.opaque {
        unit.server.send_opaque();
    }
    info!(address = %unit.server.address(), "the panel waits for a cockpit");
    loop {
        unit.go_on_blocking()?;
    }
}

/// The panel in the cockpit.
struct Unit {
    server: Server,
    /// Rung by the cockpit and by the simulator.
    bell: Bell,
    session: Session,
    sound: Sound,
    easel: Easel,
    /// Which way the pictures go.
    lending: Lending,
    /// Fingers that are down, and where.
    down: Vec<(u32, [f64; 2])>,
    looked: Instant,
    /// The size of the picture that was asked for last.
    size: Option<[u32; 2]>,
}

impl Unit {
    /// The panel for a cockpit that calls at `address`.
    fn new(
        address: SocketAddr,
        (session, sound): (Session, Sound),
        tiles: PathBuf,
    ) -> Result<Self, DisplayError> {
        let bell = session.news();
        let ring = bell.clone();
        Ok(Self {
            server: Server::listen(address, move || ring.ring())?,
            bell,
            session,
            sound,
            easel: Easel::new(tiles)?,
            lending: Lending::default(),
            down: Vec::new(),
            looked: Instant::now(),
            size: None,
        })
    }

    /// Draws once, and waits until there is a reason to draw again.
    fn go_on_blocking(&mut self) -> Result<(), DisplayError> {
        let began = Instant::now();
        self.step_blocking()?;
        let linked = matches!(self.session.status(), Status::Linked { .. });
        let patience = if linked { WITHOUT_NEWS } else { FRAME };
        self.bell.wait_until_blocking(began + patience);
        Ok(())
    }

    fn step_blocking(&mut self) -> Result<(), DisplayError> {
        self.session.step();
        // Without a cockpit nobody is aboard, as after the flight.
        let is_shown = self.server.wanted().is_some();
        self.sound.follow(self.session.heard().filter(|_| is_shown));
        if matches!(self.session.status(), Status::Idle(_)) && self.looked.elapsed() > LOOK_AGAIN {
            self.looked = Instant::now();
            self.session.look();
        }
        if let Some(error) = self.server.turned_away() {
            warn!(%error, "the cockpit is not let in: write its package or plugin anew");
        }
        let size = self.server.wanted();
        if size != self.size {
            info!(?size, "the cockpit asks for the panel");
            self.size = size;
        }
        // Before the hands, which are at places of the picture.
        if let Some(size) = size {
            self.easel.stand_in(size);
        }
        for (when, heard) in self.server.heard() {
            self.hear(heard, when);
        }
        self.hold();
        if let Some(charts) = self.session.new_charts() {
            self.easel.use_charts(charts);
        }
        let Some(size) = size else {
            // Nobody draws with them any more.
            self.easel.let_go();
            return Ok(());
        };
        let Some(shown) = self.session.shown() else {
            self.server.show(None);
            return Ok(());
        };
        match lend(&mut self.lending, &mut self.easel, &self.server, size) {
            Turn::Into(cockpit, ready) => {
                let place = (ready.texture, size);
                match self.easel.draw_lent_blocking(place, shown) {
                    Ok(()) => self.server.show_ready(cockpit, ready),
                    Err(error) => {
                        warn!(%error, "the picture goes through main memory again");
                        self.lending.give_up();
                    }
                }
            }
            Turn::Wait(cockpit) => self.server.await_texture(cockpit),
            Turn::Memory | Turn::Offer(_) => {
                let rgba = self.easel.draw_blocking(size, shown)?;
                self.server.show(Some(rgba));
            }
        }
        self.easel.save_picture_blocking(&self.session);
        Ok(())
    }

    fn hear(&mut self, heard: Heard, when: Instant) {
        match heard {
            Heard::Said(Said::Touch { phase, at }) => {
                let phase = match phase {
                    Phase::Down => TouchPhase::Down,
                    Phase::Move => TouchPhase::Move,
                    Phase::Up => TouchPhase::Up,
                    Phase::Cancel => TouchPhase::Cancel,
                };
                self.finger(FINGER, phase, at.map(f64::from), when);
            }
            Heard::Said(Said::Wheel { at, rows }) => {
                let at = at.map(f64::from);
                self.scroll(self.wheel_place(at), f64::from(rows));
            }
            Heard::Said(Said::Control(control, worked)) => {
                let Some(on_face) = place_of(control) else {
                    return;
                };
                let at = self.easel.pixel_of(on_face);
                let id = CONTROLS + control as u32;
                match worked {
                    Worked::Pressed => self.finger(id, TouchPhase::Down, at, when),
                    Worked::Released => self.finger(id, TouchPhase::Up, at, when),
                    Worked::Turned(by) => self.scroll(at, f64::from(by)),
                }
            }
            Heard::Left => {
                for (id, at) in std::mem::take(&mut self.down) {
                    self.finger(id, TouchPhase::Cancel, at, when);
                }
            }
        }
    }

    /// Takes a finger that did this at the time `when`.
    fn finger(&mut self, id: u32, phase: TouchPhase, at: [f64; 2], when: Instant) {
        self.down.retain(|(down, _)| *down != id);
        if matches!(phase, TouchPhase::Down | TouchPhase::Move) {
            self.down.push((id, at));
        }
        let panel = self.easel.panel();
        let Some(shown) = self.session.shown() else {
            return;
        };
        if !panel.takes(id, phase, at) {
            return;
        }
        for action in panel.finger_when(id, (phase, when), at, shown) {
            self.session.work(action);
        }
    }

    /// What the mouse wheel at a pixel of the picture turns. On the glass itself that is the
    /// knob for the map and the lists, since a finger there has no wheel.
    fn wheel_place(&self, at: [f64; 2]) -> [f64; 2] {
        let corners = glass().map(|corner| self.easel.pixel_of(corner));
        let knob = place_of(Control::RightInner).filter(|_| is_between(corners, at));
        knob.map_or(at, |on_face| self.easel.pixel_of(on_face))
    }

    fn scroll(&mut self, at: [f64; 2], rows: f64) {
        let Some(shown) = self.session.shown() else {
            return;
        };
        for action in self.easel.panel().scroll(at, rows, shown) {
            self.session.work(action);
        }
    }

    /// Lets keys that are held count as held.
    fn hold(&mut self) {
        let Some(shown) = self.session.shown() else {
            return;
        };
        for action in self.easel.panel().held(shown) {
            self.session.work(action);
        }
    }
}

/// The way of the next picture of `size`. If textures are to be offered for it, that is done.
fn lend(lending: &mut Lending, easel: &mut Easel, server: &Server, size: [u32; 2]) -> Turn {
    // Another cockpit may just have come, which wants another size: the next step is for it.
    let sharing = server.sharing().filter(|sharing| sharing.size == size);
    let Some(sharing) = sharing else {
        return Turn::Memory;
    };
    let turn = lending.turn(sharing, easel.lends(), Instant::now());
    if let Turn::Offer(cockpit) = turn {
        let offer = easel.lend(size);
        let count = offer.as_ref().map_or(0, |offer| offer.textures.len());
        lending.offered(u8::try_from(count).unwrap_or(0));
        if let Some(offer) = offer {
            info!(count, "textures are offered to the cockpit");
            server.offer(cockpit, offer);
        }
    }
    turn
}
