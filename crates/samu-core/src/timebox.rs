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
    all: &'a [Timebox],
    zone: TimeZone,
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
        let open = open(timeboxes, now, zone);
        let boxes = timeboxes
            .iter()
            // A box without a search holds no task.
            .filter(|t| !t.chips.is_empty() || !t.text.trim().is_empty())
            .map(|t| Held {
                id: t.id,
                hides: t.hide_outside,
                open: open.contains(&t.id),
                filter: Filter::new(&t.chips, snapshot, now, zone),
                text: &t.text,
            })
            .collect();
        Self {
            boxes,
            all: timeboxes,
            zone: zone.clone(),
        }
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
        self.matching(task, state)
    }

    /// The boxes whose search matches a task, open or not: what its time
    /// counts for in a report.
    #[must_use]
    pub fn matching(&self, task: &Task, state: &TaskState) -> Vec<Id> {
        self.boxes
            .iter()
            .filter(|b| b.filter.matches(task, state) && text_matches(b.text, task))
            .map(|b| b.id)
            .collect()
    }

    /// The boxes an open task is in by their search or by its planned
    /// time (ADR 0157 §9): what `/available?timebox=` and the alarm ask.
    #[must_use]
    pub fn holding(&self, task: &Task, state: &TaskState) -> Vec<Id> {
        if task.completed_at.is_some() || task.dropped_at.is_some() {
            return Vec::new();
        }
        self.counting(task, state)
    }

    /// The boxes whose search matches a task or into which its planned
    /// time falls, open or not: what its time counts for in a report.
    #[must_use]
    pub fn counting(&self, task: &Task, state: &TaskState) -> Vec<Id> {
        let mut ids = self.matching(task, state);
        for id in planned_in(self.all, task, &self.zone) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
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

/// Whether one of `timebox`'s windows holds at `now` (ADR 0157 §2), its
/// blocks aside: what the boxes as a whole say is [`open`].
#[must_use]
pub fn is_open(timebox: &Timebox, now: Timestamp, zone: &TimeZone) -> bool {
    let at = now.to_zoned(zone.clone()).datetime();
    timebox
        .windows
        .iter()
        .any(|w| window_days(w).is_some_and(|days| holds(w, &days, at)))
}

/// The ids of the boxes open at `now`: a template in one of its
/// occurrences that no block moved or skipped, a block between its start
/// and end (ADR 0157 §9).
#[must_use]
pub fn open(timeboxes: &[Timebox], now: Timestamp, zone: &TimeZone) -> Vec<Id> {
    let day = now.to_zoned(zone.clone()).date();
    let mut ids: Vec<Id> = Vec::new();
    for o in occurrences(timeboxes, day, day, zone) {
        if o.start <= now && now < o.end && !ids.contains(&o.timebox) {
            ids.push(o.timebox);
        }
    }
    ids
}

/// The boxes into one of whose occurrences the task's planned time falls
/// (ADR 0157 §9). A planned day without a time falls into none.
#[must_use]
pub fn planned_in(timeboxes: &[Timebox], task: &Task, zone: &TimeZone) -> Vec<Id> {
    let Some(samu_api::When::At(planned)) = &task.schedule.planned else {
        return Vec::new();
    };
    if timeboxes.is_empty() {
        return Vec::new();
    }
    let at = planned.timestamp();
    let day = at.to_zoned(zone.clone()).date();
    let mut ids: Vec<Id> = Vec::new();
    for o in occurrences(timeboxes, day, day, zone) {
        if o.start <= at && at < o.end && !ids.contains(&o.timebox) {
            ids.push(o.timebox);
        }
    }
    ids
}

/// The occurrences of `timeboxes` that lie at least partly in the local
/// days `from` to `to`, both included, ordered by start, then by the box's
/// position. One that began the evening before `from` and ends after its
/// midnight is in. Two windows of one box that overlap stay two
/// occurrences; the same start and end twice is one. A template's
/// occurrence that a block moves or skips is left out, and each block is
/// one occurrence of its own (ADR 0157 §9).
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
    for timebox in timeboxes.iter().filter(|t| t.is_template()) {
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
    // An occurrence a block moved or skipped is the block's (§9).
    found.retain(|(o, _)| {
        !timeboxes
            .iter()
            .any(|b| b.template == Some(o.timebox) && b.replaces == Some(o.start))
    });
    for block in timeboxes {
        if let (Some(s), Some(e)) = (block.start, block.end)
            && s < e
            && s < end
            && e > begin
        {
            found.push((
                TimeboxOccurrence {
                    timebox: block.id,
                    start: s,
                    end: e,
                },
                block.position,
            ));
        }
    }
    found.sort_by_key(|(o, position)| (o.start, *position, o.timebox));
    found.into_iter().map(|(o, _)| o).collect()
}

/// Each template's planned time against the time clocked on its tasks,
/// in the local days `from` to `to` in `zone` (ADR 0157 §5, §9): the
/// templates in their order, with the blocks that stand in for their
/// occurrences, then each block made on its own that lies in the span,
/// by start. A clock counts with its share inside the span, a running one
/// up to `now`; `keep` says which tasks count (scope and filter). A task
/// counts for a box when its search matches it now or its planned time
/// falls into one of the box's occurrences.
#[must_use]
#[allow(clippy::too_many_arguments, reason = "the parts of one report")]
pub fn report(
    timeboxes: &[Timebox],
    snapshot: &Snapshot<'_>,
    evaluation: &crate::availability::Evaluation,
    (from, to): (Date, Date),
    zone: &TimeZone,
    now: Timestamp,
    keep: &dyn Fn(&Task) -> bool,
) -> Vec<samu_api::ReportTimebox> {
    let day = |d: Date| d.to_zoned(zone.clone()).ok().map(|z| z.timestamp());
    let (Some(begin), Some(end)) = (day(from), to.tomorrow().ok().and_then(day)) else {
        return Vec::new();
    };
    let boxes = Boxes::new(timeboxes, snapshot, now, zone);
    let found = occurrences(timeboxes, from, to, zone);
    // Each line of the report: its box and the boxes counted with it.
    let mut templates: Vec<&Timebox> = timeboxes.iter().filter(|t| t.is_template()).collect();
    templates.sort_by_key(|t| (t.position, t.id));
    let mut lines: Vec<(Id, Vec<Id>)> = templates
        .iter()
        .map(|t| {
            let mut group = vec![t.id];
            group.extend(
                timeboxes
                    .iter()
                    .filter(|b| b.template == Some(t.id))
                    .map(|b| b.id),
            );
            (t.id, group)
        })
        .collect();
    for o in &found {
        let alone = timeboxes
            .iter()
            .any(|b| b.id == o.timebox && !b.is_template() && b.template.is_none());
        if alone && !lines.iter().any(|(id, _)| *id == o.timebox) {
            lines.push((o.timebox, vec![o.timebox]));
        }
    }
    // What each task counts for, asked once.
    let mut counted: std::collections::HashMap<Id, Vec<Id>> = std::collections::HashMap::new();
    for clock in snapshot.clocks {
        if counted.contains_key(&clock.owner) {
            continue;
        }
        let Some(task) = snapshot.tasks.iter().find(|t| t.id == clock.owner) else {
            continue;
        };
        let ids = match evaluation.tasks.get(&task.id) {
            Some(state) if keep(task) => boxes.counting(task, state),
            _ => Vec::new(),
        };
        counted.insert(clock.owner, ids);
    }
    lines
        .into_iter()
        .map(|(id, group)| {
            let rooms: Vec<(Timestamp, Timestamp)> = found
                .iter()
                .filter(|o| group.contains(&o.timebox))
                .map(|o| (o.start.max(begin), o.end.min(end)))
                .filter(|(s, e)| s < e)
                .collect();
            let rooms = merged(rooms);
            let planned = rooms.iter().map(|(s, e)| seconds(*s, *e)).sum();
            let (mut clocked, mut outside) = (0, 0);
            for clock in snapshot.clocks {
                let held = counted
                    .get(&clock.owner)
                    .is_some_and(|ids| ids.iter().any(|i| group.contains(i)));
                if !held {
                    continue;
                }
                let (s, e) = (clock.start.max(begin), clock.end.unwrap_or(now).min(end));
                if s >= e {
                    continue;
                }
                let whole = seconds(s, e);
                let inside: i64 = rooms
                    .iter()
                    .map(|(rs, re)| {
                        let (a, b) = (s.max(*rs), e.min(*re));
                        if a < b { seconds(a, b) } else { 0 }
                    })
                    .sum();
                clocked += whole;
                outside += whole - inside;
            }
            samu_api::ReportTimebox {
                timebox: id,
                planned,
                clocked,
                outside,
            }
        })
        .collect()
}

fn seconds(start: Timestamp, end: Timestamp) -> i64 {
    end.as_second() - start.as_second()
}

/// Intervals sorted and overlapping ones joined.
fn merged(mut rooms: Vec<(Timestamp, Timestamp)>) -> Vec<(Timestamp, Timestamp)> {
    rooms.sort();
    let mut out: Vec<(Timestamp, Timestamp)> = Vec::new();
    for (s, e) in rooms {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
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
            start: None,
            end: None,
            template: None,
            replaces: None,
        }
    }

    /// A block of `template` from `start` to `end`, or a skip without them.
    fn block(
        template: Option<&Timebox>,
        replaces: Option<&str>,
        times: Option<(&str, &str)>,
    ) -> Timebox {
        let mut b = timebox(9, vec![]);
        b.title = "block".into();
        b.template = template.map(|t| t.id);
        b.replaces = replaces.map(at);
        b.start = times.map(|(s, _)| at(s));
        b.end = times.map(|(_, e)| at(e));
        b
    }

    #[test]
    fn a_block_is_one_occurrence_and_moves_or_skips_one_of_a_template() {
        let zone = TimeZone::UTC;
        let evening = timebox(
            0,
            vec![window(&[Weekday::Mo, Weekday::Tu], "17:00", "19:00")],
        );
        // Monday's occurrence moved to 20:00-21:00, Tuesday's skipped, and a
        // block of its own on Wednesday morning.
        let moved = block(
            Some(&evening),
            Some("2026-12-07T17:00:00Z"),
            Some(("2026-12-07T20:00:00Z", "2026-12-07T21:00:00Z")),
        );
        let skipped = block(Some(&evening), Some("2026-12-08T17:00:00Z"), None);
        let own = block(
            None,
            None,
            Some(("2026-12-09T08:00:00Z", "2026-12-09T09:30:00Z")),
        );
        let all = vec![evening.clone(), moved.clone(), skipped.clone(), own.clone()];
        let found = occurrences(&all, date("2026-12-07"), date("2026-12-09"), &zone);
        let got: Vec<(Id, Timestamp)> = found.iter().map(|o| (o.timebox, o.start)).collect();
        assert_eq!(
            got,
            vec![
                (moved.id, at("2026-12-07T20:00:00Z")),
                (own.id, at("2026-12-09T08:00:00Z"))
            ]
        );
        // Open: the block, not the template at its old time.
        assert!(open(&all, at("2026-12-07T17:30:00Z"), &zone).is_empty());
        assert_eq!(
            open(&all, at("2026-12-07T20:30:00Z"), &zone),
            vec![moved.id]
        );
        assert!(
            open(&all, at("2026-12-08T17:30:00Z"), &zone).is_empty(),
            "skipped"
        );
        // A block that ends before it starts is none.
        let odd = block(
            None,
            None,
            Some(("2026-12-09T10:00:00Z", "2026-12-09T09:00:00Z")),
        );
        assert!(occurrences(&[odd], date("2026-12-09"), date("2026-12-09"), &zone).is_empty());
    }

    #[test]
    fn a_task_planned_into_a_block_is_in_it() {
        use crate::availability::evaluate;
        use crate::overlay::Objects;
        let zone = TimeZone::UTC;
        let own = block(
            None,
            None,
            Some(("2026-12-09T08:00:00Z", "2026-12-09T09:30:00Z")),
        );
        let task = |planned: Option<&str>| -> Task {
            let mut v = serde_json::json!({
                "id": Id::new(), "created": "2026-12-01T00:00:00Z",
                "modified": "2026-12-01T00:00:00Z", "title": "Brief",
                "flagged": false, "sequential": false,
                "complete_with_last_child": false, "position": 0
            });
            if let Some(p) = planned {
                v["planned"] =
                    serde_json::json!({"at": format!("{}[UTC]", p.replace('Z', "+00:00"))});
            }
            serde_json::from_value(v).unwrap()
        };
        let inside = task(Some("2026-12-09T08:30:00Z"));
        let after = task(Some("2026-12-09T09:30:00Z"));
        let none = task(None);
        assert_eq!(
            planned_in(std::slice::from_ref(&own), &inside, &zone),
            vec![own.id]
        );
        assert!(
            planned_in(std::slice::from_ref(&own), &after, &zone).is_empty(),
            "the end is out"
        );
        assert!(planned_in(std::slice::from_ref(&own), &none, &zone).is_empty());
        // Through Boxes, though the block has no search; it hides nothing.
        let objects = Objects {
            tasks: vec![inside.clone(), none.clone()],
            ..Objects::default()
        };
        let snapshot = objects.snapshot();
        let now = at("2026-12-08T12:00:00Z");
        let evaluation = evaluate(
            &snapshot,
            now,
            &crate::availability::Settings::new(zone.clone()),
        );
        let boxes = Boxes::new(std::slice::from_ref(&own), &snapshot, now, &zone);
        let state = |t: &Task| evaluation.tasks.get(&t.id).unwrap();
        assert_eq!(boxes.holding(&inside, state(&inside)), vec![own.id]);
        assert!(boxes.holding(&none, state(&none)).is_empty());
        assert!(boxes.hidden_by(&inside, state(&inside)).is_empty());

        // The report: the block on its own line, its task's clock half in.
        let objects = Objects {
            tasks: vec![inside.clone(), none.clone()],
            clocks: vec![samu_api::Clock {
                id: Id::new(),
                created: at("2026-12-09T09:00:00Z"),
                modified: at("2026-12-09T09:00:00Z"),
                owner: inside.id,
                start: at("2026-12-09T09:00:00Z"),
                end: Some(at("2026-12-09T10:00:00Z")),
                note: None,
            }],
            ..Objects::default()
        };
        let snapshot = objects.snapshot();
        let evaluation = evaluate(
            &snapshot,
            now,
            &crate::availability::Settings::new(zone.clone()),
        );
        let rows = report(
            std::slice::from_ref(&own),
            &snapshot,
            &evaluation,
            (date("2026-12-07"), date("2026-12-13")),
            &zone,
            at("2026-12-10T00:00:00Z"),
            &|_| true,
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].timebox, own.id);
        assert_eq!(
            (rows[0].planned, rows[0].clocked, rows[0].outside),
            (5400, 3600, 1800)
        );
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

    /// ADR 0157 §5: planned is the length of the occurrences in the span,
    /// clocked the time on the box's tasks, outside what lay beyond them;
    /// a completed task still counts, another task does not.
    #[test]
    fn a_report_sets_planned_against_clocked() {
        use crate::availability::evaluate;
        use crate::overlay::Objects;
        use samu_api::Clock;

        let zone = TimeZone::UTC;
        let task = |title: &str| -> Task {
            serde_json::from_value(serde_json::json!({
                "id": Id::new(), "created": "2026-12-01T00:00:00Z",
                "modified": "2026-12-01T00:00:00Z", "title": title,
                "flagged": false, "sequential": false,
                "complete_with_last_child": false, "position": 0
            }))
            .unwrap()
        };
        let clock = |owner: Id, start: &str, end: &str| Clock {
            id: Id::new(),
            created: at(start),
            modified: at(start),
            owner,
            start: at(start),
            end: Some(at(end)),
            note: None,
        };
        let mut coding = task("Prototyp");
        coding.completed_at = Some(at("2026-12-08T20:00:00Z"));
        let other = task("Steuer");
        let mut evening = timebox(
            0,
            vec![window(&[Weekday::Mo, Weekday::Tu], "17:00", "19:00")],
        );
        evening.text = "Prototyp".into();
        let objects = Objects {
            tasks: vec![coding.clone(), other.clone()],
            clocks: vec![
                // Monday 16:00-18:00: one hour before, one inside.
                clock(coding.id, "2026-12-07T16:00:00Z", "2026-12-07T18:00:00Z"),
                // Tuesday 17:30-18:30: inside.
                clock(coding.id, "2026-12-08T17:30:00Z", "2026-12-08T18:30:00Z"),
                // Not a task of the box.
                clock(other.id, "2026-12-07T17:00:00Z", "2026-12-07T19:00:00Z"),
                // Before the span.
                clock(coding.id, "2026-12-06T17:00:00Z", "2026-12-06T19:00:00Z"),
            ],
            ..Objects::default()
        };
        let snapshot = objects.snapshot();
        let now = at("2026-12-09T12:00:00Z");
        let evaluation = evaluate(
            &snapshot,
            now,
            &crate::availability::Settings::new(zone.clone()),
        );
        let rows = report(
            std::slice::from_ref(&evening),
            &snapshot,
            &evaluation,
            (date("2026-12-07"), date("2026-12-08")),
            &zone,
            now,
            &|_| true,
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].planned, 4 * 3600);
        assert_eq!(rows[0].clocked, 3 * 3600);
        assert_eq!(rows[0].outside, 3600);
        // Kept out by scope or filter: nothing clocked.
        let rows = report(
            std::slice::from_ref(&evening),
            &snapshot,
            &evaluation,
            (date("2026-12-07"), date("2026-12-08")),
            &zone,
            now,
            &|_| false,
        );
        assert_eq!((rows[0].planned, rows[0].clocked), (4 * 3600, 0));
    }

    #[test]
    fn a_window_of_an_unknown_day_is_never_open() {
        let zone = zone();
        let odd = timebox(0, vec![window(&[Weekday::Unknown], "00:00", "00:00")]);
        assert!(!is_open(&odd, at("2026-12-07T12:00:00Z"), &zone));
        assert!(occurrences(&[odd], date("2026-12-07"), date("2026-12-13"), &zone).is_empty());
    }
}
