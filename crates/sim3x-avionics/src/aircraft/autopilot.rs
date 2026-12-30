//! What the autopilot of an aircraft has and may do.

use core::time::Duration;

use crate::suite::afcs::VerticalModes;
use crate::suite::afcs::installation::{
    AirspeedOnGround, AlertTimes, ArcRules, BankLimits, CourseCapture, DescentMet, DescentRules,
    FastLimit, Fitted, GoAround, Installation, LevelHeights, LevelRule, PushLimit, Range, Ranges,
    RollHold, Rules, SlowEnd, SlowLimit, SlowPush, SlowRule, SlowSign, SpeedLimits, Stability,
    SteepestAttitude, TestTimes, TrimRate, TurnBank, WheelAltitude,
};

/// That of a Cessna 172S.
pub(super) const C172S: Installation = Installation {
    fitted: Fitted {
        level_key: true,
        track_mode: true,
        yaw_damper: false,
        bank_knob: true,
        back_course_key: false,
        vor_approach: false,
        takeoff_mode: true,
        glide: true,
        steering_by_hand: false,
    },
    ranges: Ranges {
        pitch_deg: Range {
            least: -15.0,
            greatest: 20.0,
            step: 0.5,
        },
        vertical_speed_fpm: Range {
            least: -2_000.0,
            greatest: 2_000.0,
            step: 100.0,
        },
        // The supplement of the autopilot gives the fastest from the speed never to be exceeded: 10
        // knots less, and on again at 15 less. A pilot who flies by hand is pushed back at one more.
        airspeed_kt: Range {
            least: 60.0,
            greatest: 153.0,
            step: 1.0,
        },
        altitude_by_wheel: Some(WheelAltitude {
            step_ft: 10.0,
            most_ft: 200.0,
        }),
        // The speed of the best rate of climb.
        airspeed_on_ground: AirspeedOnGround::Fixed(74.0),
    },
    steepest: SteepestAttitude {
        pitch_deg: 50.0,
        bank_deg: 75.0,
    },
    banks: BankLimits {
        greatest_deg: 30.0,
        roll_hold: RollHold {
            from_deg: 6.0,
            to_deg: 20.0,
        },
        to_heading: TurnBank::StandardRate,
        onto_course: TurnBank::StandardRate,
        along_course: TurnBank::StandardRate,
        // The guide of an older navigator of the same family tells pilots to expect 15 degrees as a
        // rule and 25 at most, on an approach as well (190-00140-00, appendix D).
        by_navigator_deg: Some(25.0),
    },
    rules: Rules {
        course_capture: CourseCapture::Ahead,
        arc: ArcRules {
            is_flown_out: false,
            ends_when_left: false,
        },
        descent: DescentRules {
            met_again: DescentMet {
                after: None,
                beyond_ft: 50.0,
                within_ft: 50.0,
            },
            jump_ft: None,
            lost_when_fast_ft: Some(200.0),
            ends_with_display: false,
            arms_next: false,
            ends_when_changed: false,
            is_armed_while_barred: false,
        },
        go_around: GoAround {
            pitch_deg: 7.0,
            stays_engaged: true,
            is_one_mode: false,
        },
        // With two displays that is so in this family (190-02472-00 Rev. G, "AFCS Reversionary Mode").
        disconnects_with_flight_display: true,
        airspeed_never_leads_away: false,
        radial_ends_with_signal: false,
        approach_ends_with_vectors: false,
    },
    alerts: AlertTimes {
        flash: Duration::from_secs(5),
        tone: None,
        test: TestTimes {
            runs: Duration::from_secs(8),
            fails_after: None,
            fails_by_button: false,
        },
        switch_stuck_after: None,
    },
    speeds: SpeedLimits {
        slow: Some(SlowLimit {
            rule: SlowRule {
                told_at_kt: 60.0,
                told_ahead: None,
                begins: SlowSign::Airspeed(60.0),
                ends: SlowEnd::Airspeed(65.0),
                sets_back: None,
            },
            critical: None,
        }),
        fast: FastLimit {
            from_kt: 153.0,
            until_kt: 148.0,
            modes: VerticalModes::ALL,
            by_hand: false,
        },
    },
    stability: Some(Stability {
        watches_above_ft: 500.0,
        ends_below_ft: 200.0,
        in_flight: None,
        keeps_greatest: true,
        bank_deg: PushLimit {
            from: 45.0,
            full: 60.0,
            until: 30.0,
        },
        nose_up_deg: PushLimit {
            from: 20.0,
            full: 25.0,
            until: 15.0,
        },
        nose_down_deg: PushLimit {
            from: -15.0,
            full: -20.0,
            until: -10.0,
        },
        slow: SlowPush::Airspeed {
            limit_kt: PushLimit {
                from: 50.0,
                full: 45.0,
                until: 55.0,
            },
            after: Duration::ZERO,
        },
        fast_kt: PushLimit {
            from: 164.0,
            full: 169.0,
            until: 159.0,
        },
        level: LevelRule {
            after: Duration::from_secs(10),
            within: Duration::from_secs(20),
            counts_slow: true,
            heights: Some(LevelHeights {
                above_ft: 2_000.0,
                below_ft: 1_500.0,
            }),
        },
        off_after: Some(Duration::from_secs(5)),
    }),
    effort: None,
    trim_rate: TrimRate::Full,
};
