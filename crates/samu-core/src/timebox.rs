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

use crate::availability::{Snapshot, TaskState};
use crate::query::{Filter, text_matches};
use crate::scope::{holds, window_days};
use samu_api::Task;

/// Which boxes an open task is in, and which hide it now (ADR 0157 §2, §4).
/// Made once per view from the boxes, the snapshot and now.
pub struct Boxes<'a> {
    boxes: Vec<Held<'a>>,
}

struct Held<'a> {
    id: Id,
    hides: bool,
    open: bool,
    filter: Filter<'a>,
    text: &'a str,
}

impl<'a> Boxes<'a> {
    #[must_use]
    pub fn new(
        timeboxes: &'a [Timebox],
        snapshot: &Snapshot<'a>,
        now: Timestamp,
        zone: &TimeZone,
    ) -> Self {
        let boxes = timeboxes
            .iter()
            // A box without a search holds no task.
            .filter(|t| !t.chips.is_empty() || !t.text.trim().is_empty())
            .map(|t| Held {
                id: t.id,
                hides: t.hide_outside,
                open: is_open(t, now, zone),
                filter: Filter::new(&t.chips, snapshot, now, zone),
                text: &t.text,
            })
            .collect();
        Self { boxes }
    }

    /// Whether no box could hide anything, so the views can skip asking.
    #[must_use]
    pub fn hide_nothing(&self) -> bool {
        !self.boxes.iter().any(|b| b.hides)
    }

    /// The boxes an open task is in: those whose search matches it.
    /// Completed and dropped tasks are in none.
    #[must_use]
    pub fn of(&self, task: &Task, state: &TaskState) -> Vec<Id> {
        if task.completed_at.is_some() || task.dropped_at.is_some() {
            return Vec::new();
        }
        self.boxes
            .iter()
            .filter(|b| b.filter.matches(task, state) && text_matches(b.text, task))
            .map(|b| b.id)
            .collect()
    }

    /// The boxes that leave the task out of the lists now: at least one box
    /// that hides holds it and none of its boxes is open. Empty when it is
    /// shown.
    #[must_use]
    pub fn hidden_by(&self, task: &Task, state: &TaskState) -> Vec<Id> {
        if self.hide_nothing() {
            return Vec::new();
        }
        let ids = self.of(task, state);
        let held: Vec<&Held<'_>> = self.boxes.iter().filter(|b| ids.contains(&b.id)).collect();
        if held.iter().any(|b| b.open) {
            return Vec::new();
        }
        held.iter().filter(|b| b.hides).map(|b| b.id).collect()
    }
}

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

    /// ADR 0157 §4: a box that hides leaves its tasks out while it is
    /// closed; an open box of the task, or a box that does not hide, does
    /// not; a closed task is in no box; a box without a search holds none.
    #[test]
    fn a_closed_box_that_hides_leaves_its_tasks_out() {
        use crate::availability::evaluate;
        use crate::overlay::Objects;
        use samu_api::{ScopeChip, ScopeChipKind, Tag, Tagging};

        let zone = zone();
        let tag = |title: &str| -> Tag {
            serde_json::from_value(serde_json::json!({
                "id": Id::new(), "created": "2026-12-01T00:00:00Z",
                "modified": "2026-12-01T00:00:00Z", "title": title,
                "status": "active", "exclusive": false, "position": 0
            }))
            .unwrap()
        };
        let (vibe, read) = (tag("vibecoding"), tag("lesen"));
        let task = |title: &str, tags: &[&Tag]| {
            let mut t: Task = serde_json::from_value(serde_json::json!({
                "id": Id::new(), "created": "2026-12-01T00:00:00Z",
                "modified": "2026-12-01T00:00:00Z", "title": title,
                "flagged": false, "sequential": false,
                "complete_with_last_child": false, "position": 0
            }))
            .unwrap();
            t.tags = tags
                .iter()
                .enumerate()
                .map(|(i, g)| Tagging {
                    tag: g.id,
                    position: i64::try_from(i).unwrap(),
                })
                .collect();
            t
        };
        let both = task("Prototyp lesen", &[&vibe, &read]);
        let coding = task("Prototyp", &[&vibe]);
        let other = task("Steuer", &[]);
        let mut done = task("Alt", &[&vibe]);
        done.completed_at = Some(at("2026-12-02T00:00:00Z"));
        let chip = |t: &Tag| ScopeChip {
            kind: ScopeChipKind::Tag,
            value: t.id.to_string(),
            not: false,
            group: 0,
        };
        let mut evening = timebox(0, vec![window(&[Weekday::Mo], "17:00", "19:00")]);
        evening.chips = vec![chip(&vibe)];
        evening.hide_outside = true;
        // Reading is open every morning and does not hide.
        let mut reading = timebox(1, vec![window(&[Weekday::Mo], "08:00", "10:00")]);
        reading.chips = vec![chip(&read)];
        let empty = Timebox {
            hide_outside: true,
            ..timebox(2, vec![])
        };
        let objects = Objects {
            tags: vec![vibe.clone(), read.clone()],
            tasks: vec![both.clone(), coding.clone(), other.clone(), done.clone()],
            ..Objects::default()
        };
        let snapshot = objects.snapshot();
        let boxes = [evening.clone(), reading.clone(), empty];
        let ask = |now: &str| {
            let now = at(now);
            let settings = crate::availability::Settings::new(zone.clone());
            let evaluation = evaluate(&snapshot, now, &settings);
            let b = Boxes::new(&boxes, &snapshot, now, &zone);
            let hidden = |t: &Task| b.hidden_by(t, &evaluation.tasks[&t.id]);
            (
                hidden(&both),
                hidden(&coding),
                hidden(&other),
                hidden(&done),
                b.of(&both, &evaluation.tasks[&both.id]),
            )
        };
        // Monday 12:00 Berlin: both boxes closed.
        let (both_h, coding_h, other_h, done_h, of_both) = ask("2026-12-07T11:00:00Z");
        assert_eq!(coding_h, vec![evening.id]);
        assert_eq!(both_h, vec![evening.id], "reading is closed too");
        assert!(other_h.is_empty() && done_h.is_empty());
        assert_eq!(of_both, vec![evening.id, reading.id]);
        // Monday 09:00 Berlin: reading is open, so a task in it shows.
        let (both_h, coding_h, ..) = ask("2026-12-07T08:00:00Z");
        assert!(both_h.is_empty());
        assert_eq!(coding_h, vec![evening.id]);
        // Monday 18:00 Berlin: the evening is open.
        let (both_h, coding_h, ..) = ask("2026-12-07T17:00:00Z");
        assert!(both_h.is_empty() && coding_h.is_empty());
    }

    #[test]
    fn a_window_of_an_unknown_day_is_never_open() {
        let zone = zone();
        let odd = timebox(0, vec![window(&[Weekday::Unknown], "00:00", "00:00")]);
        assert!(!is_open(&odd, at("2026-12-07T12:00:00Z"), &zone));
        assert!(occurrences(&[odd], date("2026-12-07"), date("2026-12-13"), &zone).is_empty());
    }
}
