// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Timeboxes: fixed rooms in the day for what a search names (ADR 0157).
//!
//! A box is *open* while one of its windows holds, read in the account's
//! zone as a scope's schedule is (ADR 0043 §7): a window whose end is not
//! after its start ends on the next day. Its *occurrences* in a period are
//! the windows laid onto the days, each with a start and an end as
//! instants. A local time that a change of daylight saving time skips or
//! repeats is read as jiff's `compatible` does: the later instant for a gap,
//! the earlier for a fold. Server and app ask this module, no client
//! computes it on its own (§2).

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use samu_api::{Id, Timebox, TimeboxOccurrence};

use crate::scope::{holds, window_days};

/// Whether `timebox` is open at `now` (ADR 0157 §2).
#[must_use]
pub fn is_open(timebox: &Timebox, now: Timestamp, zone: &TimeZone) -> bool {
    let at = now.to_zoned(zone.clone()).datetime();
    timebox
        .windows
        .iter()
        .any(|w| window_days(w).is_some_and(|days| holds(w, &days, at)))
}

/// The ids of the boxes open at `now`.
#[must_use]
pub fn open(timeboxes: &[Timebox], now: Timestamp, zone: &TimeZone) -> Vec<Id> {
    timeboxes
        .iter()
        .filter(|t| is_open(t, now, zone))
        .map(|t| t.id)
        .collect()
}

/// The occurrences of `timeboxes` that lie at least partly in the local
/// days `from` to `to`, both included, ordered by start, then by the box's
/// position. One that began the evening before `from` and ends after its
/// midnight is in. Two windows of one box that overlap stay two
/// occurrences; the same start and end twice is one.
#[must_use]
pub fn occurrences(
    timeboxes: &[Timebox],
    from: Date,
    to: Date,
    zone: &TimeZone,
) -> Vec<TimeboxOccurrence> {
    let instant = |date: Date, time: jiff::civil::Time| {
        date.to_datetime(time)
            .to_zoned(zone.clone())
            .ok()
            .map(|z| z.timestamp())
    };
    let (Some(begin), Some(end)) = (
        instant(from, jiff::civil::Time::midnight()),
        to.tomorrow()
            .ok()
            .and_then(|d| instant(d, jiff::civil::Time::midnight())),
    ) else {
        return Vec::new();
    };
    let mut found: Vec<(TimeboxOccurrence, i64)> = Vec::new();
    for timebox in timeboxes {
        for window in &timebox.windows {
            let Some(days) = window_days(window) else {
                continue;
            };
            // The day before `from` for a window across midnight.
            let Ok(mut date) = from.yesterday() else {
                continue;
            };
            while date <= to {
                if days.contains(&date.weekday()) {
                    let end_date = if window.from < window.to {
                        Some(date)
                    } else {
                        date.tomorrow().ok()
                    };
                    if let (Some(s), Some(e)) = (
                        instant(date, window.from),
                        end_date.and_then(|d| instant(d, window.to)),
                    ) && s < end
                        && e > begin
                        && s < e
                    {
                        let occurrence = TimeboxOccurrence {
                            timebox: timebox.id,
                            start: s,
                            end: e,
                        };
                        if !found.iter().any(|(o, _)| *o == occurrence) {
                            found.push((occurrence, timebox.position));
                        }
                    }
                }
                let Ok(next) = date.tomorrow() else {
                    break;
                };
                date = next;
            }
        }
    }
    found.sort_by_key(|(o, position)| (o.start, *position, o.timebox));
    found.into_iter().map(|(o, _)| o).collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests may unwrap")]

    use super::*;
    use samu_api::{ScopeWindow, Weekday};

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    fn window(days: &[Weekday], from: &str, to: &str) -> ScopeWindow {
        ScopeWindow {
            days: days.to_vec(),
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
        }
    }

    fn timebox(position: i64, windows: Vec<ScopeWindow>) -> Timebox {
        Timebox {
            id: Id::new(),
            created: "2026-12-01T00:00:00Z".parse().unwrap(),
            modified: "2026-12-01T00:00:00Z".parse().unwrap(),
            title: format!("box {position}"),
            color: None,
            windows,
            text: String::new(),
            chips: Vec::new(),
            hide_outside: false,
            position,
        }
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn a_box_is_open_inside_its_window_only() {
        // 2026-12-07 is a Monday; Berlin is UTC+1.
        let evening = timebox(0, vec![window(&[Weekday::Mo], "17:00", "19:00")]);
        let zone = zone();
        assert!(!is_open(&evening, at("2026-12-07T15:59:59Z"), &zone));
        assert!(is_open(&evening, at("2026-12-07T16:00:00Z"), &zone));
        assert!(is_open(&evening, at("2026-12-07T17:59:59Z"), &zone));
        assert!(!is_open(&evening, at("2026-12-07T18:00:00Z"), &zone));
        assert!(
            !is_open(&evening, at("2026-12-08T16:30:00Z"), &zone),
            "Tuesday"
        );
        assert!(!is_open(
            &timebox(1, vec![]),
            at("2026-12-07T16:30:00Z"),
            &zone
        ));
        assert_eq!(
            open(
                std::slice::from_ref(&evening),
                at("2026-12-07T16:30:00Z"),
                &zone
            ),
            vec![evening.id]
        );
    }

    #[test]
    fn a_window_across_midnight_ends_the_next_day() {
        let night = timebox(0, vec![window(&[Weekday::Sa], "22:00", "02:00")]);
        let zone = zone();
        // Saturday 2026-12-12 23:00 and Sunday 01:00 Berlin.
        assert!(is_open(&night, at("2026-12-12T22:00:00Z"), &zone));
        assert!(is_open(&night, at("2026-12-13T00:00:00Z"), &zone));
        assert!(!is_open(&night, at("2026-12-13T01:00:00Z"), &zone));
        // Asked for Sunday alone, the night that began on Saturday is in.
        let found = occurrences(
            std::slice::from_ref(&night),
            date("2026-12-13"),
            date("2026-12-13"),
            &zone,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].start, at("2026-12-12T21:00:00Z"));
        assert_eq!(found[0].end, at("2026-12-13T01:00:00Z"));
        // Asked for Saturday alone, too.
        let found = occurrences(&[night], date("2026-12-12"), date("2026-12-12"), &zone);
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn occurrences_lie_in_the_period_ordered_by_start_then_position() {
        let zone = zone();
        let weekdays = [
            Weekday::Mo,
            Weekday::Tu,
            Weekday::We,
            Weekday::Th,
            Weekday::Fr,
        ];
        let evening = timebox(1, vec![window(&weekdays, "17:00", "19:00")]);
        let morning = timebox(
            0,
            vec![window(&[Weekday::Mo, Weekday::Sa], "08:00", "09:00")],
        );
        let found = occurrences(
            &[evening.clone(), morning.clone()],
            date("2026-12-07"),
            date("2026-12-13"),
            &zone,
        );
        // Five evenings, Monday and Saturday mornings.
        assert_eq!(found.len(), 7);
        assert_eq!(found[0].timebox, morning.id);
        assert_eq!(found[0].start, at("2026-12-07T07:00:00Z"));
        assert_eq!(found[1].timebox, evening.id);
        assert_eq!(found[6].timebox, morning.id, "Saturday morning last");
        assert!(found.windows(2).all(|p| p[0].start <= p[1].start));
        // The same start twice: by position.
        let early = timebox(5, vec![window(&[Weekday::Mo], "17:00", "18:00")]);
        let found = occurrences(
            &[early.clone(), evening.clone()],
            date("2026-12-07"),
            date("2026-12-07"),
            &zone,
        );
        assert_eq!(
            found.iter().map(|o| o.timebox).collect::<Vec<_>>(),
            vec![evening.id, early.id]
        );
    }

    #[test]
    fn the_same_window_twice_is_one_occurrence() {
        let zone = zone();
        let twice = timebox(
            0,
            vec![
                window(&[Weekday::Mo], "17:00", "19:00"),
                window(&[Weekday::Mo, Weekday::Tu], "17:00", "19:00"),
            ],
        );
        let found = occurrences(&[twice], date("2026-12-07"), date("2026-12-08"), &zone);
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn daylight_saving_time_moves_the_instants_not_the_local_times() {
        let zone = zone();
        // Sunday 2027-03-28: clocks go from 02:00 to 03:00 in Berlin.
        let early = timebox(0, vec![window(&[Weekday::Su], "01:00", "04:00")]);
        let found = occurrences(&[early], date("2027-03-28"), date("2027-03-28"), &zone);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].start, at("2027-03-28T00:00:00Z"), "01:00 CET");
        assert_eq!(found[0].end, at("2027-03-28T02:00:00Z"), "04:00 CEST");
        // A window that starts in the gap starts at the later instant.
        let gap = timebox(0, vec![window(&[Weekday::Su], "02:30", "05:00")]);
        let found = occurrences(&[gap], date("2027-03-28"), date("2027-03-28"), &zone);
        assert_eq!(found[0].start, at("2027-03-28T01:30:00Z"));
        // A whole day from midnight to midnight is 23 hours that day.
        let day = timebox(0, vec![window(&[Weekday::Su], "00:00", "00:00")]);
        let found = occurrences(&[day], date("2027-03-28"), date("2027-03-28"), &zone);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].end.as_second() - found[0].start.as_second(),
            23 * 3600
        );
    }

    #[test]
    fn a_window_of_an_unknown_day_is_never_open() {
        let zone = zone();
        let odd = timebox(0, vec![window(&[Weekday::Unknown], "00:00", "00:00")]);
        assert!(!is_open(&odd, at("2026-12-07T12:00:00Z"), &zone));
        assert!(occurrences(&[odd], date("2026-12-07"), date("2026-12-13"), &zone).is_empty());
    }
}
