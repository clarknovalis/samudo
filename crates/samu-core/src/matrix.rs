// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Eisenhower matrix (ADR 0149): the quadrant of a task, computed from
//! its priority, its due date, its tags and its flag, never stored.
//!
//! The web computes the same in the browser; the cases in
//! `testdata/matrix/cases.json` hold the two to the same answers.

use std::collections::HashSet;

use crate::api::{AccountSettings, Id, PerspectiveMatrix, Priority, Tag, Task};

/// Where a task stands in the matrix (ADR 0149 §2–6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Quadrant {
    /// Important and urgent.
    Do,
    /// Important, not urgent.
    Schedule,
    /// Urgent, not important.
    Delegate,
    /// Neither.
    Drop,
    /// No priority yet: the strip beside the matrix (§6).
    Unsorted,
}

impl Quadrant {
    /// In the order they are shown and grouped: the four quadrants, then
    /// what is not sorted.
    pub const ALL: [Self; 5] = [
        Self::Do,
        Self::Schedule,
        Self::Delegate,
        Self::Drop,
        Self::Unsorted,
    ];

    /// The name in JSON and on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Do => "do",
            Self::Schedule => "schedule",
            Self::Delegate => "delegate",
            Self::Drop => "drop",
            Self::Unsorted => "unsorted",
        }
    }
}

/// What makes a task important and urgent in one matrix: the account's
/// settings, each replaced by the perspective's own where it has one
/// (ADR 0149 §9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// A task is important at this priority or above: `A` or `B`.
    pub important: Priority,
    /// The urgent tag and every tag below it; empty without one.
    pub urgent_tags: HashSet<Id>,
    /// A flagged task is urgent.
    pub flag: bool,
}

impl Rule {
    /// The rule of a view: `own` is the perspective's `matrix`, `tags` are
    /// all tags, for those below the urgent one.
    #[must_use]
    pub fn new(settings: &AccountSettings, own: Option<&PerspectiveMatrix>, tags: &[Tag]) -> Self {
        let important = own.and_then(|m| m.important).or(settings.matrix_important);
        let urgent_tag = own
            .and_then(|m| m.urgent_tag)
            .or(settings.matrix_urgent_tag);
        Self {
            // The server takes only A and B; anything else is the default.
            important: match important {
                Some(Priority::A) => Priority::A,
                _ => Priority::B,
            },
            urgent_tags: urgent_tag.map_or_else(HashSet::new, |root| tag_tree(root, tags)),
            flag: own.and_then(|m| m.flag).unwrap_or(settings.matrix_flag),
        }
    }

    /// Whether the task is urgent (§3). `due_urgent` says that it is
    /// overdue or due soon, as availability computed it.
    #[must_use]
    pub fn urgent(&self, task: &Task, due_urgent: bool) -> bool {
        due_urgent
            || (self.flag && task.flagged)
            || task.tags.iter().any(|t| self.urgent_tags.contains(&t.tag))
    }

    /// The quadrant of the task, none for a completed or dropped one,
    /// which is not in the matrix (§4).
    #[must_use]
    pub fn quadrant(&self, task: &Task, due_urgent: bool) -> Option<Quadrant> {
        if task.completed_at.is_some() || task.dropped_at.is_some() {
            return None;
        }
        let important = match task.priority {
            // A priority from a newer samu sorts nothing here.
            None | Some(Priority::Unknown) => return Some(Quadrant::Unsorted),
            Some(priority) => priority <= self.important,
        };
        Some(match (important, self.urgent(task, due_urgent)) {
            (true, true) => Quadrant::Do,
            (true, false) => Quadrant::Schedule,
            (false, true) => Quadrant::Delegate,
            (false, false) => Quadrant::Drop,
        })
    }
}

/// `root` and every tag below it, stopping at a cycle.
#[must_use]
pub fn tag_tree(root: Id, tags: &[Tag]) -> HashSet<Id> {
    let mut found = HashSet::from([root]);
    loop {
        let before = found.len();
        for tag in tags {
            if tag.parent.is_some_and(|p| found.contains(&p)) {
                found.insert(tag.id);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]
mod tests {
    use super::*;

    /// The cases the web's matrix must give as well (ADR 0149 §4).
    #[test]
    fn the_shared_cases_hold() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/matrix/cases.json"
        );
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let tags: Vec<Tag> = serde_json::from_value(doc["tags"].clone()).unwrap();
        let tasks: Vec<(Task, bool)> = doc["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                let due = t["due"].as_str().unwrap();
                assert!(["none", "soon", "overdue"].contains(&due), "{due}");
                (
                    serde_json::from_value(t["task"].clone()).unwrap(),
                    due != "none",
                )
            })
            .collect();
        let base = serde_json::json!({
            "id": "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6f50",
            "created": "2026-11-09T08:00:00Z",
            "modified": "2026-11-09T08:00:00Z",
            "due_soon": "P2D",
            "remind_time": "09:00:00",
        });
        let cases = doc["cases"].as_array().unwrap();
        assert!(cases.len() >= 5, "the cases are there");
        let mut seen = HashSet::new();
        let mut left_out = 0;
        for case in cases {
            let mut settings = base.clone();
            for (key, value) in case["settings"].as_object().unwrap() {
                settings[key] = value.clone();
            }
            let settings: AccountSettings = serde_json::from_value(settings).unwrap();
            let own: Option<PerspectiveMatrix> =
                serde_json::from_value(case["own"].clone()).unwrap();
            let rule = Rule::new(&settings, own.as_ref(), &tags);
            let placed = case["placed"].as_object().unwrap();
            assert_eq!(placed.len(), tasks.len(), "{}", case["about"]);
            for (task, due_urgent) in &tasks {
                let want = &placed[&task.id.to_string()];
                let got = rule.quadrant(task, *due_urgent);
                assert_eq!(
                    got.map(Quadrant::name),
                    want["quadrant"].as_str(),
                    "{}: {}",
                    case["about"],
                    task.title
                );
                match got {
                    Some(quadrant) => {
                        seen.insert(quadrant);
                        assert_eq!(
                            rule.urgent(task, *due_urgent),
                            want["urgent"].as_bool().unwrap(),
                            "{}: {} urgent",
                            case["about"],
                            task.title
                        );
                    }
                    None => left_out += 1,
                }
            }
        }
        // A file that names one quadrant only would hold nothing.
        assert_eq!(seen.len(), Quadrant::ALL.len(), "every quadrant is met");
        assert!(left_out > 0, "a closed task is among them");
    }

    #[test]
    fn the_tree_of_a_tag_ends_at_a_cycle() {
        let tag = |id: &str, parent: Option<&str>| -> Tag {
            let mut value = serde_json::json!({
                "id": format!("01936f5e-8a00-7c3e-9b1a-3f2d4c5b7b{id}"),
                "created": "2026-11-30T08:00:00Z",
                "modified": "2026-11-30T08:00:00Z",
                "title": id,
                "status": "active",
                "position": 0,
            });
            if let Some(parent) = parent {
                value["parent"] =
                    serde_json::json!(format!("01936f5e-8a00-7c3e-9b1a-3f2d4c5b7b{parent}"));
            }
            serde_json::from_value(value).unwrap()
        };
        let tags = [
            tag("01", Some("03")),
            tag("02", Some("01")),
            tag("03", Some("02")),
            tag("04", None),
        ];
        let found = tag_tree(tags[0].id, &tags);
        assert_eq!(found.len(), 3);
        assert!(!found.contains(&tags[3].id));
    }
}
