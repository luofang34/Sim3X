//! The values of the engine as the gauges of the strip show them.

use sim_glass::{Rgba8, Theme};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::{BandKind, EngineValue, ExhaustProbes, Gauge};

use super::{PEAK, deviation, flash, hottest};

/// A value as its gauge shows it.
#[derive(Debug, Clone)]
pub(super) struct Shown<'a> {
    pub(super) gauge: &'a Gauge,
    pub(super) name: &'static str,
    /// The reading, unless its sensor has failed.
    pub(super) value: Option<f64>,
    /// The number of the cylinder it was read at, which stands in its pointer.
    pub(super) cylinder: Option<usize>,
    /// The value at the peak that lean assist found.
    pub(super) peak: Option<f64>,
    /// How far above that peak the value is, lettered in its place.
    pub(super) above: Option<f64>,
    /// Figures after the point.
    decimals: usize,
    /// It has a plus above zero as it has a minus below.
    signed: bool,
}

impl<'a> Shown<'a> {
    const fn new(gauge: &'a Gauge, name: &'static str, value: Option<f64>) -> Self {
        Self {
            gauge,
            name,
            value,
            cylinder: None,
            peak: None,
            above: None,
            decimals: 0,
            signed: false,
        }
    }

    const fn in_tenths(self) -> Self {
        Self {
            decimals: 1,
            ..self
        }
    }

    /// The hottest of `readings`, with its cylinder.
    fn hottest(gauge: &'a Gauge, name: &'static str, readings: &[Option<f64>]) -> Self {
        let hottest = hottest(readings);
        Self {
            cylinder: hottest.map(|(cylinder, _)| cylinder + 1),
            ..Self::new(gauge, name, hottest.map(|(_, value)| value))
        }
    }

    /// The figure that is lettered.
    pub(super) fn figure(&self) -> Option<String> {
        let value = self.value?;
        Some(match self.above {
            Some(above) => deviation(above),
            None if self.signed => deviation(value),
            None => format!("{value:.*}", self.decimals),
        })
    }

    /// How it is lettered now: a difference from the peak in the colour of lean assist.
    pub(super) fn letters(&self, now_s: f64) -> Letters {
        let plain = if self.above.is_some() {
            PEAK
        } else {
            Theme::WHITE
        };
        Letters::of(self.gauge, &[self.value], plain, now_s)
    }
}

/// The colour a gauge is lettered in, and that of the plate beneath the letters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Letters {
    pub(super) ink: Rgba8,
    pub(super) plate: Option<Rgba8>,
}

impl Letters {
    /// Those of a gauge that shows `values`: black on the colour of the worst range one of
    /// them is in, and `plain` without a plate while they are where they should be. The plate
    /// of a warning flashes.
    pub(super) fn of(gauge: &Gauge, values: &[Option<f64>], plain: Rgba8, now_s: f64) -> Self {
        let judged = values.iter().flatten().map(|value| gauge.judge(*value));
        let (mut warns, mut cautions) = (false, false);
        for kind in judged {
            warns |= kind == BandKind::Warning;
            cautions |= kind == BandKind::Caution;
        }
        let plate = if warns {
            (!flash(now_s * 2.0)).then_some(Theme::RED)
        } else {
            cautions.then_some(Theme::YELLOW)
        };
        Self {
            ink: if plate.is_some() { Theme::BLACK } else { plain },
            plate,
        }
    }
}

/// `value` as the avionics have it, if this engine measures it.
pub(super) fn shown(suite: &Suite, value: EngineValue) -> Option<Shown<'_>> {
    let sensors = &suite.sensed.engine;
    let limits = &suite.aircraft.engine;
    let gauge = limits.gauge(value)?;
    let of = |name, value| Shown::new(gauge, name, value);
    Some(match value {
        EngineValue::ManifoldPressure => of("MAN IN", sensors.manifold_inhg),
        EngineValue::Rpm => {
            let tens = |rpm: f64| (rpm / 10.0).round() * 10.0;
            of("RPM", sensors.rpm.map(tens))
        }
        EngineValue::FuelFlow => Shown {
            peak: suite.engine.flow_at_peak_gph(),
            ..of("FUEL GPH", suite.engine.flow_gph(sensors)).in_tenths()
        },
        EngineValue::FuelPressure => of("FUEL PSI", sensors.fuel_psi).in_tenths(),
        EngineValue::OilPressure => of("OIL PSI", sensors.oil_psi),
        EngineValue::OilTemperature => of("OIL °F", sensors.oil_f),
        EngineValue::HeadTemperature => {
            if limits.probes.heads() == 0 {
                return None;
            }
            Shown::hottest(gauge, "CHT °F", &sensors.cht_f)
        }
        EngineValue::ExhaustTemperature => return exhaust(suite, gauge),
        EngineValue::Volts => of("VOLTS", sensors.volts).in_tenths(),
        EngineValue::Amps => Shown {
            signed: true,
            ..of("AMPS", sensors.amps)
        },
    })
}

/// The hottest exhaust, or while lean assist is on the one nearest to its own peak.
fn exhaust<'a>(suite: &'a Suite, gauge: &'a Gauge) -> Option<Shown<'a>> {
    let probes = &suite.aircraft.engine.probes;
    if probes.exhausts() == 0 {
        return None;
    }
    let sensors = &suite.sensed.engine;
    let (name, numbered) = match probes.exhaust() {
        ExhaustProbes::Cylinders(_) => ("EGT °F", true),
        ExhaustProbes::TurbineInlet => ("TIT °F", false),
    };
    let lean = suite.engine.lean.as_ref();
    let nearest = lean.and_then(|lean| lean.nearest_peak(sensors));
    let mut shown = Shown::hottest(gauge, name, &sensors.egt_f);
    if let Some((index, above)) = nearest {
        let now = sensors.egt_f.get(index).copied().flatten();
        shown = Shown {
            cylinder: now.map(|_| index + 1),
            peak: now.map(|now| now - above),
            above: Some(above),
            ..Shown::new(gauge, name, now)
        };
    }
    shown.cylinder = shown.cylinder.filter(|_| numbered);
    Some(shown)
}
