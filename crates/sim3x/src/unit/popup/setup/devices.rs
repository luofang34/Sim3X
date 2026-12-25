//! The setup of the radio link to the crew's own devices.

use std::f32::consts::PI;

use sim_glass::{ButtonLook, Canvas, PageCaps, Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::command::{Command, RadioCommand};
use sim3x_avionics::suite::radios::{DeviceLink, LinkCommand, LinkStage, PairedDevice, Wireless};

use super::super::super::View;
use super::super::super::act::{Act, Choices, Entry, Popup, Setup, TextFor};
use super::super::super::forms::{self, Tile};
use super::super::super::style::bold;
use super::super::super::symbols::Sign;

/// The colour of the waves.
const BLUE: Rgba8 = Rgba8::rgb(14, 130, 200);
/// Heights of the row of the switch and of the heading over the devices, pixels.
const SWITCH: f32 = 89.5;
const HEADING: f32 = 47.0;
/// How far the devices are from the sides of the page, and from one to the next.
const ASIDE: [f32; 2] = [7.0, 7.0];
const DEVICE: f32 = 120.0;
/// Size of the buttons, that of the search narrower, and how far the button of a device is
/// from the right end and beneath the top of its row.
const BUTTON: [f32; 2] = [189.0, 80.0];
const SEARCH: f32 = 119.5;
const FROM: [f32; 2] = [9.0, 16.0];
/// How far the column that tells who is linked again by itself is from the right side.
const AGAIN: f32 = 255.0;

fn send(command: LinkCommand) -> Act {
    Act::Send(Command::Radio(RadioCommand::Link(command)))
}

/// Draws the page, and the question whether both devices show the same key over it.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let link = &view.suite.radios.wireless;
    let body = super::titled(ui, window, "Bluetooth Setup", Sign::Setup(Setup::Devices));
    let (top, rest) = body.split_top(SWITCH);
    switches(ui, link, top);
    let under = [pt(rest.x, rest.y), pt(rest.right(), rest.y)];
    ui.canvas.path(&under, 1.5, Theme::EDGE);
    let (heading, area) = rest.split_top(HEADING);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let low = heading.y + 38.0;
    ui.canvas
        .text(pt(heading.x + 7.0, low), style.left(), "Devices");
    let again = heading.right() - AGAIN;
    for (y, name) in [(low - 21.5, "Automatic"), (low, "Reconnect")] {
        ui.canvas.text(pt(again, y), style, name);
    }
    let searching = matches!(link.stage, LinkStage::Searching { .. });
    let spread = if searching {
        (view.now_s * 2.0).rem_euclid(4.0) as usize
    } else {
        0
    };
    if link.on {
        waves(ui.canvas, pt(heading.right() - 15.0, low - 11.5), spread);
    }
    devices(ui, view, (area, again), searching);
    if let LinkStage::Asking { passkey, .. } = link.stage {
        ask(ui, window, passkey);
    }
}

/// The search, and the switch of the whole link.
fn switches(ui: &mut Ui<'_, '_, Act>, link: &Wireless, area: Rect) {
    let [wide, tall] = BUTTON;
    let right = area.right() - ASIDE[1];
    let switch = Rect::new(right - wide, area.y + 5.0, wide, tall);
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let at = pt(area.x + 7.0, switch.centre().y);
    ui.canvas.text(at, style.left(), "Bluetooth");
    let place = Rect::new(switch.x - 11.0 - SEARCH, switch.y, SEARCH, tall);
    let search = Tile::new("Search", send(LinkCommand::Search)).enabled(link.on);
    search.draw(ui, place);
    let parts = [("Off", false), ("On", true)]
        .map(|(name, on)| (name, link.on == on, send(LinkCommand::Switch(on))));
    forms::parts(ui, switch, &parts);
}

/// Where the button of a device is in its row.
fn button(row: Rect) -> Rect {
    let [wide, tall] = BUTTON;
    let [aside, down] = FROM;
    Rect::new(row.right() - aside - wide, row.y + down, wide, tall)
}

/// The paired devices, and those the search has found.
fn devices(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    (area, tick_x): (Rect, f32),
    searching: bool,
) {
    let link = &view.suite.radios.wireless;
    let count = link.paired.len().saturating_add(link.found.len());
    if count == 0 {
        let words = match (link.on, searching) {
            (false, _) => "Bluetooth is off",
            (true, true) => "Searching...",
            (true, false) => "No Devices Found",
        };
        forms::nothing(ui, area, words);
        return;
    }
    let place = (area, ASIDE, DEVICE);
    forms::kept(ui, view.state, place, count, |ui, index, row| {
        let (name, colour, says, act) = if let Some(known) = link.paired.get(index) {
            if known.reconnects {
                tick(ui.canvas, pt(tick_x, row.centre().y));
            }
            let (says, act) = turned_over(known);
            (known.name.as_str(), Theme::CYAN, says, act)
        } else {
            let index = index.saturating_sub(link.paired.len());
            let Some(name) = link.found.get(index) else {
                return;
            };
            let act = send(LinkCommand::Pair(name.clone()));
            (name.as_str(), Theme::WHITE, "Not Paired", act)
        };
        named(ui, row, (name, colour), tick_x - 16.0);
        ui.button(
            button(row),
            says,
            ButtonLook::default().sized(PageCaps::ROW),
            act,
        );
    });
}

/// Letters the name of a device at the left of its `row` as far as `until`, in as many
/// lines as it takes.
fn named(ui: &mut Ui<'_, '_, Act>, row: Rect, (name, colour): (&str, Rgba8), until: f32) {
    let style = bold(PageCaps::ROW, colour).left();
    let left = row.x + 10.0;
    let lines = forms::wrapped(ui, style, until - left, name);
    const STEP: f32 = 22.0;
    let first = row.centre().y - (lines.len() as f32 - 1.0) * STEP / 2.0;
    for (index, line) in lines.iter().enumerate() {
        let at = pt(left, first + index as f32 * STEP);
        ui.canvas.text_fitted(at, style, until - left, line);
    }
}

/// What the button of a paired device says, and does.
fn turned_over(known: &PairedDevice) -> (&'static str, Act) {
    let name = known.name.clone();
    match known.link {
        DeviceLink::Connected => ("Connected", send(LinkCommand::Disconnect(name))),
        DeviceLink::Apart | DeviceLink::Released => {
            ("Not Connected", send(LinkCommand::Connect(name)))
        }
    }
}

/// Asks whether the other device shows the same key.
fn ask(ui: &mut Ui<'_, '_, Act>, window: Rect, passkey: u32) {
    ui.hit(window, Act::Nothing);
    let small = Rect::centred(window.centre(), 448.0, 314.0);
    ui.window(small, "Bluetooth", Some(Act::Nothing));
    let key = format!("Bluetooth passkey is {passkey:06}");
    let at = pt(small.centre().x, small.y + 56.0);
    ui.canvas.text(at, bold(PageCaps::ROW, Theme::WHITE), &key);
    for (x, name, same) in [(94.0, "Reject", false), (234.0, "OK", true)] {
        let place = small.part([x, 232.0], [120.0, 64.0]);
        Tile::new(name, send(LinkCommand::Confirm(same))).draw(ui, place);
    }
}

/// The waves of the link round `at`, open to the right, the outer ones only while `spread`
/// says so.
fn waves(c: &mut Canvas<'_>, at: Point, spread: usize) {
    let coloured = |ring: usize| {
        if ring < spread || spread == 0 {
            BLUE
        } else {
            Theme::RULE
        }
    };
    c.disc(at, 5.0, coloured(0));
    // Each is a moon: the disc of the page beside its own takes the rest of it away.
    for (ring, wide, tall, thick) in [(1, 14.5, 15.0, 6.0), (2, 19.0, 20.0, 8.5)] {
        let left = at.x - if ring == 1 { 17.5 } else { 33.5 };
        let moon: Vec<Point> = (0..=24)
            .map(|step| {
                // Down along the outer edge and up again along the inner one.
                let (part, edge) = if step <= 12 {
                    (step as f32 / 12.0, 0.0)
                } else {
                    ((24 - step) as f32 / 12.0, thick)
                };
                let (sin, cos) = ((part - 0.5) * PI).sin_cos();
                let deep = wide - (wide - edge) * cos;
                pt(left + deep, at.y + tall * sin)
            })
            .collect();
        c.polygon(&moon, coloured(ring));
    }
}

fn tick(c: &mut Canvas<'_>, at: Point) {
    let way = [
        pt(at.x - 8.0, at.y),
        pt(at.x - 2.0, at.y + 7.0),
        pt(at.x + 9.0, at.y - 8.0),
    ];
    c.path(&way, 3.0, Theme::GREEN);
}

/// The menu of the page.
pub(crate) fn menu() -> Popup {
    let paired = Act::Instead(Popup::Setup(Setup::PairedDevices));
    let forget = Popup::asking("Forget all devices?", send(LinkCommand::ForgetAll));
    let restore = "Switch Bluetooth off and forget all devices?";
    let restore = Popup::asking(restore, send(LinkCommand::RestoreDefault));
    let options = [
        ("Manage Paired Devices", paired),
        ("Forget All Devices", Act::Instead(forget)),
        (
            "Edit Display Name",
            Act::Enter(Entry::Text(TextFor::DisplayName)),
        ),
        ("Restore Default", Act::Instead(restore)),
    ];
    Popup::Choices(Box::new(Choices {
        title: "Bluetooth Menu".to_owned(),
        options: options.map(|(name, act)| (name.to_owned(), act)).to_vec(),
        chosen: None,
    }))
}

/// Draws the paired devices, each with what can be changed of it.
pub(super) fn paired(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let paired = &view.suite.radios.wireless.paired;
    let sign = Sign::Setup(Setup::Devices);
    let body = super::titled(ui, window, "Manage Paired Devices", sign);
    if paired.is_empty() {
        forms::nothing(ui, body, "No Paired Devices");
        return;
    }
    let place = (body, ASIDE, DEVICE);
    forms::kept(ui, view.state, place, paired.len(), |ui, index, row| {
        let Some(known) = paired.get(index) else {
            return;
        };
        let forget_at = button(row);
        let forget_at = Rect::new(forget_at.right() - SEARCH, forget_at.y, SEARCH, forget_at.h);
        let again_at = Rect::new(
            forget_at.x - 11.0 - SEARCH,
            forget_at.y,
            SEARCH,
            forget_at.h,
        );
        named(ui, row, (&known.name, Theme::CYAN), again_at.x - 8.0);
        let name = || known.name.clone();
        let reconnect = send(LinkCommand::Reconnect(name(), !known.reconnects));
        let question = format!("Forget {}?", known.name);
        let forget = Popup::asking(question, send(LinkCommand::Forget(name())));
        let again = Tile::new("Automatic\nReconnect", reconnect).lamp(known.reconnects);
        again.draw(ui, again_at);
        Tile::new("Forget", Act::Open(forget)).draw(ui, forget_at);
    });
}
