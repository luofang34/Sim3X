//! How the radio for speech is set up by its crew.

use serde::{Deserialize, Serialize};
use sim3x_lines::{ComChannel, ComSpacing, Volume};
use sim3x_tuning::Pair;

/// A share of a whole, from 0 to 100 percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "u8")]
pub struct Percent(u8);

impl Percent {
    /// So many percent. More than all is all.
    pub const fn new(percent: u8) -> Self {
        Self(if percent > 100 { 100 } else { percent })
    }

    /// The number.
    pub const fn get(self) -> u8 {
        self.0
    }

    /// `volume` as the screen has it.
    pub(crate) fn of(volume: Volume) -> Self {
        Self::new((volume.get() * 100.0 + 0.5) as u8)
    }

    /// So many more, no further than both ends.
    pub(crate) fn plus(self, more: i32) -> Self {
        let sum = i32::from(self.0).saturating_add(more).clamp(0, 100);
        Self::new(u8::try_from(sum).unwrap_or(0))
    }

    /// The volume, or `other` if there is none for it.
    pub(crate) fn volume_or(self, other: Volume) -> Volume {
        Volume::new(f32::from(self.0) / 100.0).unwrap_or(other)
    }
}

impl From<u8> for Percent {
    fn from(percent: u8) -> Self {
        Self::new(percent)
    }
}

/// How far the own voice may be moved either way, percent of the whole range (RCM-032).
const MOST_OFFSET: i32 = 25;

/// How much louder the own voice is than what it goes by, from -25 to 25 percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(from = "i32")]
pub struct SidetoneOffset(i8);

impl SidetoneOffset {
    /// So many percent, or the nearest end.
    pub fn new(percent: i32) -> Self {
        let within = percent.clamp(-MOST_OFFSET, MOST_OFFSET);
        Self(i8::try_from(within).unwrap_or(0))
    }

    /// The number.
    pub const fn get(self) -> i8 {
        self.0
    }
}

impl From<i32> for SidetoneOffset {
    fn from(percent: i32) -> Self {
        Self::new(percent)
    }
}

/// Which channels the knob goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Spacing {
    /// Those that are 25 kHz wide, up to 136.975 MHz (RCM-001, RCM-003).
    #[default]
    Wide,
    /// The narrow ones as well, a third as wide (RCM-004).
    Narrow,
}

impl Spacing {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wide => "25 kHz",
            Self::Narrow => "8.33 kHz",
        }
    }

    /// As it stands on the line.
    pub(crate) const fn told(self) -> ComSpacing {
        match self {
            Self::Wide => ComSpacing::Wide,
            Self::Narrow => ComSpacing::Narrow,
        }
    }

    /// Whether the radio can be tuned to `channel` with it.
    pub(crate) const fn has(self, channel: ComChannel) -> bool {
        matches!(self, Self::Narrow) || channel.khz().is_multiple_of(WIDE_KHZ)
    }
}

/// How wide a wide channel is, kilohertz.
const WIDE_KHZ: u32 = 25;

/// What the loudness of the own voice goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SidetoneBase {
    /// The level the installer has set. That this one holds until it is changed is assumed.
    #[default]
    Fixed,
    /// The volume of the radio.
    ComVolume,
}

impl SidetoneBase {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed+Offset",
            Self::ComVolume => "Link to COM",
        }
    }
}

/// The settings of the radio for speech. That all but the offset of the own voice are kept
/// without power is assumed (RME-002, RME-011, RME-014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComSettings {
    /// The channels it is tuned to.
    pub spacing: Spacing,
    /// The threshold of the squelch is the one below, and not the radio's own.
    pub is_squelch_by_hand: bool,
    /// The threshold set by hand.
    pub threshold: Percent,
    /// What the own voice goes by.
    pub sidetone: SidetoneBase,
    /// How much louder it is than that.
    pub sidetone_offset: SidetoneOffset,
    /// Sound with a direction while the standby is listened to. What it does comes with the
    /// intercom, as for the two below.
    pub has_3d: bool,
    /// What is received silences the intercom.
    pub mutes_intercom: bool,
    /// What is received silences the music.
    pub mutes_music: bool,
}

impl ComSettings {
    /// The threshold until another one is set (RCM-021).
    pub const DEFAULT_THRESHOLD: Percent = Percent::new(50);
}

impl Default for ComSettings {
    fn default() -> Self {
        Self {
            spacing: Spacing::default(),
            is_squelch_by_hand: false,
            threshold: Self::DEFAULT_THRESHOLD,
            sidetone: SidetoneBase::default(),
            sidetone_offset: SidetoneOffset::default(),
            has_3d: false,
            mutes_intercom: false,
            mutes_music: false,
        }
    }
}

/// `channels` as a radio with `spacing` can have them: without the narrow ones, a channel is
/// the wide one it lies in. That is assumed; the guide only warns that narrow ones can be lost
/// (RCM-005).
pub(crate) fn fitted(channels: Pair<ComChannel>, spacing: Spacing) -> Pair<ComChannel> {
    let fit = |channel: ComChannel| {
        let khz = channel.khz();
        if spacing.has(channel) {
            channel
        } else {
            ComChannel::new(khz - khz % WIDE_KHZ).unwrap_or(channel)
        }
    };
    Pair {
        active: fit(channels.active),
        standby: fit(channels.standby),
    }
}

/// A line of the page with these settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComItem {
    /// Whether the threshold of the squelch is set by hand, and the threshold.
    Squelch,
    /// The spacing of the channels.
    Spacing,
    /// What the own voice goes by.
    Sidetone,
    /// How much louder it is.
    SidetoneOffset,
    /// Sound with a direction.
    ThreeD,
    /// Silences the intercom.
    MutesIntercom,
    /// Silences the music.
    MutesMusic,
}

impl ComItem {
    /// The lines of the page, from above. The last three are there only where the intercom is
    /// set up for them (RCM-029, RCM-030, RCM-046).
    pub const fn all(has_intercom: bool) -> &'static [Self] {
        const ALWAYS: &[ComItem] = &[
            ComItem::Squelch,
            ComItem::Spacing,
            ComItem::Sidetone,
            ComItem::SidetoneOffset,
        ];
        const WITH_INTERCOM: &[ComItem] = &[
            ComItem::Squelch,
            ComItem::Spacing,
            ComItem::Sidetone,
            ComItem::SidetoneOffset,
            ComItem::ThreeD,
            ComItem::MutesIntercom,
            ComItem::MutesMusic,
        ];
        if has_intercom { WITH_INTERCOM } else { ALWAYS }
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Squelch => "COM Squelch",
            Self::Spacing => "COM Spacing",
            Self::Sidetone => "Sidetone Volume",
            Self::SidetoneOffset => "Sidetone Offset",
            Self::ThreeD => "3D COM",
            Self::MutesIntercom => "COM Mutes ICS",
            Self::MutesMusic => "COM Mutes Music",
        }
    }
}

impl ComSettings {
    /// The inner knob turns at `item`. Whether that did anything: without a threshold set by
    /// hand it does not at the squelch. Where there are two choices, each click takes the
    /// other one.
    pub(crate) fn turn(&mut self, item: ComItem, clicks: i32) -> bool {
        let is_other = clicks % 2 != 0;
        match item {
            ComItem::Squelch if self.is_squelch_by_hand => {
                self.threshold = self.threshold.plus(clicks);
            }
            ComItem::Squelch => return false,
            ComItem::Spacing if is_other => {
                self.spacing = match self.spacing {
                    Spacing::Wide => Spacing::Narrow,
                    Spacing::Narrow => Spacing::Wide,
                };
            }
            ComItem::Sidetone if is_other => {
                self.sidetone = match self.sidetone {
                    SidetoneBase::Fixed => SidetoneBase::ComVolume,
                    SidetoneBase::ComVolume => SidetoneBase::Fixed,
                };
            }
            ComItem::SidetoneOffset => {
                let sum = i32::from(self.sidetone_offset.get()).saturating_add(clicks);
                self.sidetone_offset = SidetoneOffset::new(sum);
            }
            ComItem::ThreeD => self.has_3d ^= is_other,
            ComItem::MutesIntercom => self.mutes_intercom ^= is_other,
            ComItem::MutesMusic => self.mutes_music ^= is_other,
            ComItem::Spacing | ComItem::Sidetone => {}
        }
        true
    }
}
