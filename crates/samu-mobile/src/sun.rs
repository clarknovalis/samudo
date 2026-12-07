// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Daylight in the app's calendar (ADR 0158 §3, §5): night, twilight and
//! day in the hour scale of the day and week views, and a fine line at
//! sunrise and sunset in each day's column. samu-core computes the sun;
//! this lays its instants onto the days the calendar draws, as
//! `web/lib/sun.js` does in the browser, so the app draws without
//! counting.
//!
//! Dusk may fall after midnight in a summer far north, so the days'
//! instants become one timeline of changes, and a drawn day takes what of
//! it falls between its own midnights.

use jiff::Timestamp;
use samu_api::{Change, Location, Polar, SunDay};
use serde_json::{Value, json};

use crate::{MobileError, Samu, input};

/// A stretch of one phase of the sun on a day of the calendar, from `top`
/// to `bottom` in minutes of the day.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SunPart {
    pub top: u32,
    pub bottom: u32,
    /// `night`, `twilight` or `day`.
    pub phase: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Night,
    Twilight,
    Day,
}

impl Phase {
    fn word(self) -> &'static str {
        match self {
            Self::Night => "night",
            Self::Twilight => "twilight",
            Self::Day => "day",
        }
    }

    /// What came before the first change of the timeline.
    fn before(self) -> Self {
        match self {
            Self::Twilight => Self::Night,
            Self::Day | Self::Night => Self::Twilight,
        }
    }
}

/// One change of the sun: at `at` begins `phase`; `line` for sunrise and
/// sunset, which get a line in the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Turn {
    at: Timestamp,
    phase: Phase,
    line: Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    None,
    Sunrise,
    Sunset,
}

/// The changes of the sun over `days`, in order. A day without any (a
/// polar night without twilight, midnight sun) holds its phase from its
/// midnight on, which `midnight` gives.
pub(crate) fn timeline(
    days: &[SunDay],
    midnight: impl Fn(jiff::civil::Date) -> Option<Timestamp>,
) -> Vec<Turn> {
    let mut turns = Vec::new();
    for sun in days {
        let own = [
            (sun.dawn, Phase::Twilight, Line::None),
            (sun.sunrise, Phase::Day, Line::Sunrise),
            (sun.sunset, Phase::Twilight, Line::Sunset),
            (sun.dusk, Phase::Night, Line::None),
        ]
        .into_iter()
        .filter_map(|(at, phase, line)| at.map(|at| Turn { at, phase, line }))
        .collect::<Vec<_>>();
        if !own.is_empty() {
            turns.extend(own);
            continue;
        }
        let held = match sun.polar {
            Some(Polar::MidnightSun) => Phase::Day,
            Some(Polar::Night) => Phase::Night,
            // A white night without dawn and dusk still has its sunrise
            // and sunset; nothing else to hold.
            _ => continue,
        };
        if let Some(at) = midnight(sun.date) {
            turns.push(Turn {
                at,
                phase: held,
                line: Line::None,
            });
        }
    }
    turns.sort_by_key(|t| t.at);
    turns
}

/// The phases of the day from `from` to `to` (its midnights), covering it
/// whole, with `minute` the minute of the day an instant falls on; none
/// without any turn. The scale has 24 hours also on the days the clocks
/// change, so the last part ends at its end.
pub(crate) fn parts(
    turns: &[Turn],
    from: Timestamp,
    to: Timestamp,
    minute: impl Fn(Timestamp) -> u32,
) -> Vec<SunPart> {
    let Some(first) = turns.first() else {
        return Vec::new();
    };
    let mut phase = turns
        .iter()
        .rev()
        .find(|t| t.at <= from)
        .map_or_else(|| first.phase.before(), |t| t.phase);
    let mut top = 0;
    let mut out = Vec::new();
    for turn in turns.iter().filter(|t| t.at > from && t.at < to) {
        if turn.phase == phase {
            continue;
        }
        let at = minute(turn.at);
        if at > top {
            out.push(SunPart {
                top,
                bottom: at,
                phase: phase.word().into(),
            });
        }
        top = at;
        phase = turn.phase;
    }
    out.push(SunPart {
        top,
        bottom: crate::DAY_MINUTES,
        phase: phase.word().into(),
    });
    out
}

/// The minute of sunrise and of sunset within the day from `from` to `to`.
pub(crate) fn lines(
    turns: &[Turn],
    from: Timestamp,
    to: Timestamp,
    minute: impl Fn(Timestamp) -> u32,
) -> (Option<u32>, Option<u32>) {
    let within = |line: Line| {
        turns
            .iter()
            .find(|t| t.line == line && t.at >= from && t.at < to)
            .map(|t| minute(t.at))
    };
    (within(Line::Sunrise), within(Line::Sunset))
}

#[uniffi::export]
impl Samu {
    /// The account's location for the sun of the calendar (ADR 0158 §1),
    /// `52.52,13.40`; none when it has none or the settings have not come
    /// yet.
    pub fn location(&self) -> Result<Option<String>, MobileError> {
        let cache = self.cache()?;
        let (objects, _) = Self::view(&cache)?;
        Ok(objects
            .settings
            .as_ref()
            .and_then(|s| s.location)
            .map(|l| l.to_string()))
    }

    /// Sets the account's location through the outbox, offline too:
    /// `latitude,longitude` in degrees, kept to two decimals, or empty for
    /// none. Both at once, so they cannot be torn apart.
    pub fn set_location(&self, text: String) -> Result<(), MobileError> {
        let text = text.trim();
        let value = if text.is_empty() {
            Value::Null
        } else {
            let location: Location = text.parse().map_err(|e: String| input(e))?;
            json!(location)
        };
        self.queue(|objects, stamp| {
            let Some(settings) = &objects.settings else {
                return Err(input("the settings come with the next sync"));
            };
            Ok(vec![Change::Set {
                object: settings.id,
                field: "location".into(),
                value: value.clone(),
                note: None,
                hlc: stamp(),
            }])
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]
mod tests {
    use super::*;

    const DAY: u32 = 24 * 60;

    fn at(text: &str) -> Timestamp {
        text.parse().expect("a test instant")
    }

    fn day(date: &str) -> SunDay {
        SunDay {
            date: date.parse().expect("a test date"),
            dawn: None,
            sunrise: None,
            sunset: None,
            dusk: None,
            polar: None,
        }
    }

    /// Minutes after `from`, as in a zone without daylight saving.
    fn minutes(from: Timestamp) -> impl Fn(Timestamp) -> u32 {
        move |t| u32::try_from(t.duration_since(from).as_mins()).unwrap_or(0)
    }

    fn midnight(date: jiff::civil::Date) -> Option<Timestamp> {
        date.to_zoned(jiff::tz::TimeZone::UTC)
            .ok()
            .map(|z| z.timestamp())
    }

    fn phases(parts: &[SunPart]) -> Vec<(u32, u32, &str)> {
        parts
            .iter()
            .map(|p| (p.top, p.bottom, p.phase.as_str()))
            .collect()
    }

    #[test]
    fn an_ordinary_day_has_five_parts_and_two_lines() {
        let sun = SunDay {
            dawn: Some(at("2026-12-07T07:00:00Z")),
            sunrise: Some(at("2026-12-07T07:40:00Z")),
            sunset: Some(at("2026-12-07T15:50:00Z")),
            dusk: Some(at("2026-12-07T16:30:00Z")),
            ..day("2026-12-07")
        };
        let turns = timeline(&[sun], midnight);
        let (from, to) = (at("2026-12-07T00:00:00Z"), at("2026-12-08T00:00:00Z"));
        assert_eq!(
            phases(&parts(&turns, from, to, minutes(from))),
            [
                (0, 420, "night"),
                (420, 460, "twilight"),
                (460, 950, "day"),
                (950, 990, "twilight"),
                (990, DAY, "night"),
            ]
        );
        assert_eq!(
            lines(&turns, from, to, minutes(from)),
            (Some(460), Some(950))
        );
    }

    #[test]
    fn midnight_sun_is_day_all_day_without_lines() {
        let sun = SunDay {
            polar: Some(Polar::MidnightSun),
            ..day("2026-06-21")
        };
        let turns = timeline(&[sun], midnight);
        let (from, to) = (at("2026-06-21T00:00:00Z"), at("2026-06-22T00:00:00Z"));
        assert_eq!(
            phases(&parts(&turns, from, to, minutes(from))),
            [(0, DAY, "day")]
        );
        assert_eq!(lines(&turns, from, to, minutes(from)), (None, None));
    }

    #[test]
    fn a_polar_night_without_twilight_is_night_all_day() {
        let sun = SunDay {
            polar: Some(Polar::Night),
            ..day("2026-12-21")
        };
        let turns = timeline(&[sun], midnight);
        let (from, to) = (at("2026-12-21T00:00:00Z"), at("2026-12-22T00:00:00Z"));
        assert_eq!(
            phases(&parts(&turns, from, to, minutes(from))),
            [(0, DAY, "night")]
        );
    }

    #[test]
    fn a_dusk_after_midnight_belongs_to_the_next_drawn_day() {
        // Far north in summer: the 20th's dusk falls at 00:30 on the 21st.
        let first = SunDay {
            dawn: Some(at("2026-06-20T01:30:00Z")),
            sunrise: Some(at("2026-06-20T02:30:00Z")),
            sunset: Some(at("2026-06-20T22:30:00Z")),
            dusk: Some(at("2026-06-21T00:30:00Z")),
            ..day("2026-06-20")
        };
        let second = SunDay {
            dawn: Some(at("2026-06-21T01:30:00Z")),
            sunrise: Some(at("2026-06-21T02:30:00Z")),
            sunset: Some(at("2026-06-21T22:30:00Z")),
            dusk: Some(at("2026-06-22T00:30:00Z")),
            ..day("2026-06-21")
        };
        let turns = timeline(&[second, first], midnight);
        let (from, to) = (at("2026-06-21T00:00:00Z"), at("2026-06-22T00:00:00Z"));
        assert_eq!(
            phases(&parts(&turns, from, to, minutes(from))),
            [
                (0, 30, "twilight"),
                (30, 90, "night"),
                (90, 150, "twilight"),
                (150, 1350, "day"),
                (1350, DAY, "twilight"),
            ]
        );
    }

    #[test]
    fn no_sun_draws_nothing() {
        let (from, to) = (at("2026-12-07T00:00:00Z"), at("2026-12-08T00:00:00Z"));
        assert!(parts(&[], from, to, minutes(from)).is_empty());
        assert_eq!(lines(&[], from, to, minutes(from)), (None, None));
    }
}
