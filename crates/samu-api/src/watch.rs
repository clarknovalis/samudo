// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later OR MIT OR Apache-2.0

//! The contract the Android app answers to watch adapters on the phone
//! (ADR 0154), version [`WATCH_VERSION`]: three reads, `index`, `view`
//! and `task`, and one write, `apply`. Each takes and answers one JSON
//! text.
//!
//! It is a contract of the app, not a route of the server. An adapter
//! ignores fields it does not know and draws a value it does not know as
//! the plainest one.

use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::{HabitEntryStatus, Id};

/// The version of the contract in every `version` field.
pub const WATCH_VERSION: u32 = 1;

/// What `index` answers: what the watch can show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchIndex {
    /// [`WATCH_VERSION`].
    pub version: u32,
    /// Every version the app answers (ADR 0154 §11).
    pub versions: Vec<u32>,
    /// The views chosen in the app's settings, in their order.
    pub views: Vec<WatchViewInfo>,
    /// The running clock; absent when none runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock: Option<WatchClock>,
    /// The capture templates, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<WatchTemplate>,
}

/// One view of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchViewInfo {
    /// What `view` is asked for: `today`, `inbox`, `habits`, or the id of
    /// a perspective.
    pub id: String,
    pub kind: WatchViewKind,
    /// Ready to draw, in the app's language.
    pub title: String,
    /// How many rows it has now.
    pub count: u32,
}

/// What a view is, for its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchViewKind {
    Today,
    Inbox,
    Habits,
    Perspective,
    /// A kind from a newer samudo (ADR 0015).
    #[serde(other)]
    Unknown,
}

/// The running clock. The watch counts the seconds from `started` itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchClock {
    /// The task or project it is on.
    pub task: Id,
    pub title: String,
    pub started: Timestamp,
}

/// A capture template, to file with one press.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchTemplate {
    pub id: Id,
    pub title: String,
}

/// What `view` is asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchViewRequest {
    pub version: u32,
    /// A [`WatchViewInfo::id`].
    pub id: String,
    /// How many rows at most; the app caps it at 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// The [`WatchView::next`] of the page before; absent for the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// What `view` answers: one page of the rows of one view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchView {
    pub version: u32,
    pub id: String,
    pub rows: Vec<WatchRow>,
    /// What to ask the next page with; absent on the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// One task as a watch draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchRow {
    pub id: Id,
    pub title: String,
    /// The second line, ready to draw, in the app's language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(default, skip_serializing_if = "WatchMark::is_none")]
    pub mark: WatchMark,
    /// A habit: its button instead of the circle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub habit: Option<WatchHabit>,
    /// How far its checklist and its subtasks are; absent when it has
    /// neither. `task` answers them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<WatchSteps>,
    /// Whether it has a note and how many comments; absent when it has
    /// neither, and for an adapter that may not read them (ADR 0154
    /// §14). `task` answers them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<WatchNotes>,
}

/// What there is to read on a task besides its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchNotes {
    /// It has a note.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub note: bool,
    /// How many comments it has, all of them: `task` answers the newest.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub comments: u32,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if"
)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// How many of a task's steps are done: the items of its checklist and
/// the subtasks right below it, counted together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchSteps {
    pub done: u32,
    pub total: u32,
}

/// What `task` is asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchTaskRequest {
    pub version: u32,
    /// A [`WatchRow::id`], or the id of a [`WatchStep`] that is a task.
    pub id: Id,
}

/// What `task` answers: one task and its steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchTask {
    pub version: u32,
    pub id: Id,
    pub title: String,
    /// As in its row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(default, skip_serializing_if = "WatchMark::is_none")]
    pub mark: WatchMark,
    /// The items of its checklist in their order, then the subtasks
    /// right below it in theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<WatchStep>,
    /// Its note; absent when it has none, and for an adapter that may
    /// not read notes (ADR 0154 §14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<WatchNote>,
    /// Its newest comments, the newest first; under the same condition
    /// as the note.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<WatchComment>,
}

/// The note of a task, as far as a watch gets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchNote {
    /// The note as it was written, its markup and all, cut where it is
    /// long.
    pub text: String,
    /// The text was cut; the rest is read on the phone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
}

/// One comment on a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchComment {
    pub id: Id,
    /// Who wrote it and when, ready to draw, in the app's language.
    pub line: String,
    /// The comment as it was written, cut where it is long.
    pub text: String,
    /// The text was cut.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
}

/// One step of a task: an item of its checklist, or a subtask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchStep {
    pub id: Id,
    pub kind: WatchStepKind,
    pub title: String,
    /// Ticked, or completed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// A subtask's own steps; `task` answers them under its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<WatchSteps>,
}

/// What a step is, which says how it is ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchStepKind {
    /// An item of the checklist: ticked and unticked by the action
    /// `check`.
    Item,
    /// A subtask: completed by the action `complete`, and a task to ask
    /// `task` for.
    Task,
    /// A kind from a newer samudo; a watch draws it and ticks nothing
    /// (ADR 0015).
    #[serde(other)]
    Unknown,
}

/// What stands out about a row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchMark {
    #[default]
    None,
    Soon,
    Overdue,
    Flagged,
    /// A mark from a newer samudo; a watch draws it as none (ADR 0015).
    #[serde(other)]
    Unknown,
}

impl WatchMark {
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// What a row shows of a habit (ADR 0092 §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchHabit {
    pub button: WatchHabitButton,
    /// The period's goal is reached; for a habit to avoid, no relapse in
    /// it.
    pub met: bool,
    /// The sum of the amounts in the running period.
    pub amount: u32,
    /// The goal of the period.
    pub target: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The amounts to offer; empty without a unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<u32>,
    pub streak: u32,
}

/// What a press on a habit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchHabitButton {
    /// Once in its period: a tick.
    Done,
    /// Several times: one more.
    Count,
    /// With a unit: an amount from the presets.
    Amount,
    /// A habit to avoid: a relapse.
    Relapse,
    /// A button from a newer samudo; a watch offers none (ADR 0015).
    #[serde(other)]
    Unknown,
}

/// What `apply` is asked: actions, applied in the order given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchApplyRequest {
    pub version: u32,
    pub actions: Vec<WatchAction>,
}

/// One action of a watch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchAction {
    /// Any text the watch makes up, unique per adapter: an action
    /// delivered twice is applied once.
    pub id: String,
    /// The watch's time when it was entered. It is the start or end of a
    /// clock, the completion of a task and the creation of a captured
    /// one; never a stamp of the sync.
    pub at: Timestamp,
    #[serde(flatten)]
    pub what: WatchActionKind,
}

/// What an action does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WatchActionKind {
    /// Complete a task; a clock running on it stops.
    Complete { task: Id },
    /// Start a clock on a task or project; one running elsewhere ends.
    ClockIn { task: Id },
    /// Stop the running clock.
    ClockOut,
    /// An entry of a habit.
    Habit {
        task: Id,
        entry: HabitEntryStatus,
        /// Only for `done`; none counts 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<u32>,
        /// The day it counts for; absent means the day of `at`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        day: Option<Date>,
    },
    /// A new task: `text` through quick capture, or a template's line
    /// with the time in it when there is no text.
    Capture {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        template: Option<Id>,
    },
    /// Tick an item of a checklist, or untick it.
    Check { item: Id, checked: bool },
    /// An action from a newer adapter; the app refuses it.
    #[serde(other)]
    Unknown,
}

/// What `apply` answers: one outcome per action, in their order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchApplyResponse {
    pub version: u32,
    pub outcomes: Vec<WatchOutcome>,
}

/// What became of one action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchOutcome {
    /// The [`WatchAction::id`].
    pub id: String,
    pub status: WatchStatus,
    /// Why it was refused: English text for a log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Whether an action was applied. A watch drops the action after each of
/// these; none asks for another try.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    Applied,
    /// Applied before, under the same id.
    Duplicate,
    Refused,
    /// A status from a newer samudo (ADR 0015).
    #[serde(other)]
    Unknown,
}

/// What a call answers that cannot be answered as asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchError {
    pub version: u32,
    pub error: WatchFailure,
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchFailure {
    /// `unknown_view`, `unknown_after`, `unknown_task`,
    /// `unsupported_version`, `bad_request`, `not_allowed` or `failed`;
    /// text, so that a newer code reads.
    pub code: String,
    /// English text for a log, not for the watch's face.
    pub reason: String,
}
