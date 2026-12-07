// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The end of a timebox as an alarm (ADR 0157 §5).
//!
//! While a clock runs on a task of a box, the end of the box's occurrence
//! that the clock runs into is an alarm: the first one that ends after the
//! clock started. A task is in a box by its search or by its planned
//! time (ADR 0157 §9). Nothing stops the clock; the alarm only says the room is
//! over. A clock that has ended says nothing, so stopping it takes the
//! alarm back; starting one on another task moves it.

use jiff::Timestamp;
use samu_api::{Alert, Timebox, When};

use crate::availability::{Settings, Snapshot, evaluate};
use crate::timebox::{Boxes, occurrences};

/// How many days after the clock's start an occurrence is looked for.
const AHEAD_DAYS: i64 = 8;

/// Every end of a box that goes off after `after` and up to `until`, for
/// the clocks running in `snapshot`, by time. The box's title is the
/// alert's, the clocked task its owner.
#[must_use]
pub fn due(
    timeboxes: &[Timebox],
    snapshot: &Snapshot<'_>,
    settings: &Settings,
    after: Timestamp,
    until: Timestamp,
) -> Vec<Alert> {
    if timeboxes.is_empty() {
        return Vec::new();
    }
    let zone = &settings.zone;
    let evaluation = evaluate(snapshot, after, settings);
    let boxes = Boxes::new(timeboxes, snapshot, after, zone);
    let mut found: Vec<Alert> = Vec::new();
    for clock in snapshot.clocks.iter().filter(|c| c.end.is_none()) {
        let Some(task) = snapshot.tasks.iter().find(|t| t.id == clock.owner) else {
            continue;
        };
        let Some(state) = evaluation.tasks.get(&task.id) else {
            continue;
        };
        let start = clock.start.to_zoned(zone.clone()).date();
        let Ok(last) = start.checked_add(jiff::Span::new().days(AHEAD_DAYS)) else {
            continue;
        };
        let found_here = occurrences(timeboxes, start, last, zone);
        for id in boxes.holding(task, state) {
            let Some(timebox) = timeboxes.iter().find(|t| t.id == id) else {
                continue;
            };
            let first = found_here
                .iter()
                .find(|o| o.timebox == id && o.end > clock.start);
            if let Some(o) = first
                && after < o.end
                && o.end <= until
            {
                found.push(Alert {
                    at: o.end,
                    title: timebox.title.clone(),
                    owner: Some(task.id),
                    appointment: None,
                    calendar: None,
                    start: Some(When::At(o.start.to_zoned(zone.clone()))),
                    end: Some(When::At(o.end.to_zoned(zone.clone()))),
                    location: None,
                    timebox: Some(timebox.id),
                });
            }
        }
    }
    found.sort_by(|x, y| x.at.cmp(&y.at).then_with(|| x.title.cmp(&y.title)));
    found
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests may unwrap")]

    use super::*;
    use crate::overlay::Objects;
    use jiff::tz::TimeZone;
    use samu_api::{Clock, Id, Task};

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn task(title: &str) -> Task {
        serde_json::from_value(serde_json::json!({
            "id": Id::new(), "created": "2026-12-01T00:00:00Z",
            "modified": "2026-12-01T00:00:00Z", "title": title,
            "flagged": false, "sequential": false,
            "complete_with_last_child": false, "position": 0
        }))
        .unwrap()
    }

    fn clock(owner: Id, start: &str, end: Option<&str>) -> Clock {
        Clock {
            id: Id::new(),
            created: at(start),
            modified: at(start),
            owner,
            start: at(start),
            end: end.map(at),
            note: None,
        }
    }

    /// A box for "Prototyp" on Mondays 17:00-19:00 UTC.
    fn evening() -> Timebox {
        serde_json::from_value(serde_json::json!({
            "id": Id::new(), "created": "2026-12-01T00:00:00Z",
            "modified": "2026-12-01T00:00:00Z", "title": "Abends",
            "windows": [{"days": ["mo"], "from": "17:00:00", "to": "19:00:00"}],
            "text": "Prototyp", "position": 0
        }))
        .unwrap()
    }

    #[test]
    fn a_running_clock_on_a_task_of_the_box_alarms_at_its_end() {
        let settings = Settings::new(TimeZone::UTC);
        let coding = task("Prototyp bauen");
        let other = task("Steuer");
        let tb = evening();
        let mut objects = Objects {
            tasks: vec![coding.clone(), other.clone()],
            // Monday 2026-12-07, 17:30.
            clocks: vec![clock(coding.id, "2026-12-07T17:30:00Z", None)],
            ..Objects::default()
        };
        let window = (at("2026-12-07T17:30:00Z"), at("2026-12-08T17:30:00Z"));
        let found = due(
            std::slice::from_ref(&tb),
            &objects.snapshot(),
            &settings,
            window.0,
            window.1,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at, at("2026-12-07T19:00:00Z"));
        assert_eq!(found[0].owner, Some(coding.id));
        assert_eq!(found[0].timebox, Some(tb.id));
        assert_eq!(found[0].title, "Abends");

        // Started before the box opened: its end all the same.
        objects.clocks = vec![clock(coding.id, "2026-12-07T15:00:00Z", None)];
        let found = due(
            std::slice::from_ref(&tb),
            &objects.snapshot(),
            &settings,
            at("2026-12-07T15:00:00Z"),
            window.1,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at, at("2026-12-07T19:00:00Z"));

        // Stopped, or on a task outside the box: nothing.
        objects.clocks = vec![clock(
            coding.id,
            "2026-12-07T17:30:00Z",
            Some("2026-12-07T18:00:00Z"),
        )];
        assert!(
            due(
                std::slice::from_ref(&tb),
                &objects.snapshot(),
                &settings,
                window.0,
                window.1
            )
            .is_empty()
        );
        objects.clocks = vec![clock(other.id, "2026-12-07T17:30:00Z", None)];
        assert!(
            due(
                std::slice::from_ref(&tb),
                &objects.snapshot(),
                &settings,
                window.0,
                window.1
            )
            .is_empty()
        );

        // The end outside the window asked for: nothing.
        objects.clocks = vec![clock(coding.id, "2026-12-07T17:30:00Z", None)];
        assert!(
            due(
                std::slice::from_ref(&tb),
                &objects.snapshot(),
                &settings,
                at("2026-12-07T19:00:00Z"),
                window.1
            )
            .is_empty(),
            "after is exclusive"
        );
    }
}
