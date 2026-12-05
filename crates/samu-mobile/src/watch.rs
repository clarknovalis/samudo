// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the app answers to a watch adapter (ADR 0154): `index`, `view`,
//! `task` and `apply`, each one JSON text in and one out, in the types
//! of `samu_api`'s module `watch`.
//!
//! Nothing is computed here that the app's lists do not compute already:
//! a view is a list of the app, flattened, and an action goes the way a
//! tap goes, into the outbox with the phone's stamp. What is this
//! module's own are the words of a row's second line, the pages, and the
//! memory of the actions applied, which lets an adapter deliver one
//! twice.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use samu_api::{
    Comment, HabitEntryStatus, Id, WATCH_VERSION, WatchAction, WatchActionKind, WatchApplyRequest,
    WatchApplyResponse, WatchClock, WatchComment, WatchError, WatchFailure, WatchHabit,
    WatchHabitButton, WatchIndex, WatchMark, WatchNote, WatchNotes, WatchOutcome, WatchRow,
    WatchStatus, WatchStep, WatchStepKind, WatchSteps, WatchTask, WatchTaskRequest, WatchTemplate,
    WatchView, WatchViewInfo, WatchViewKind, WatchViewRequest,
};
use samu_core::overlay::Objects;
use samu_core::query::Lang;
use serde_json::{Map, Value, json};

use crate::{Due, HabitRow, MobileError, Samu, TaskRow, input, is_open, parse_id, say};

/// Where the chosen views are kept: a JSON list of their ids, in order.
const VIEWS: &str = "watch_views";
/// Where the applied actions are kept: `{"<adapter>\n<id>": "<when>"}`.
const APPLIED: &str = "watch_applied";

const TODAY: &str = "today";
const INBOX: &str = "inbox";
const HABITS: &str = "habits";

/// The rows of a page when the watch names no limit, and the most it
/// gets (ADR 0154 §4).
const LIMIT: usize = 20;
const MOST: usize = 50;

/// How far a watch's clock may run ahead of the phone's, and how long an
/// action and its id are kept (ADR 0154 §5).
const AHEAD_SECONDS: i64 = 120;
const KEPT_SECONDS: i64 = 7 * 24 * 60 * 60;

/// How much of a note and of a comment a watch gets, in characters, and
/// how many comments (ADR 0154 §14).
const NOTE_CHARS: usize = 2000;
const COMMENT_CHARS: usize = 500;
const COMMENTS: usize = 10;

/// A view to choose for the watches, in the app's settings (ADR 0154 §8).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WatchChoice {
    /// `today`, `inbox`, `habits`, or the id of a perspective.
    pub id: String,
    /// `today`, `inbox`, `habits` or `perspective`.
    pub kind: String,
    pub title: String,
    /// The watches show it; the chosen ones come first, in their order.
    pub chosen: bool,
}

/// A call that cannot be answered: its code and why.
type Failure = (&'static str, String);

fn failed(error: MobileError) -> Failure {
    ("failed", error.to_string())
}

/// The answer as text; a value that does not serialize is a failure too.
fn text(written: serde_json::Result<String>) -> String {
    written.unwrap_or_else(|e| failure(("failed", e.to_string())))
}

fn failure((code, reason): Failure) -> String {
    serde_json::to_string(&WatchError {
        version: WATCH_VERSION,
        error: WatchFailure {
            code: code.into(),
            reason,
        },
    })
    // Two strings and a number always serialize; the text is the same
    // answer by hand should that ever not hold.
    .unwrap_or_else(|_| {
        json!({"version": WATCH_VERSION, "error": {"code": "failed", "reason": ""}}).to_string()
    })
}

fn versioned(version: u32) -> Result<(), Failure> {
    if version == WATCH_VERSION {
        Ok(())
    } else {
        Err((
            "unsupported_version",
            format!("version {version} is not answered, only {WATCH_VERSION}"),
        ))
    }
}

fn kind_word(kind: WatchViewKind) -> &'static str {
    match kind {
        WatchViewKind::Today => TODAY,
        WatchViewKind::Inbox => INBOX,
        WatchViewKind::Habits => HABITS,
        WatchViewKind::Perspective | WatchViewKind::Unknown => "perspective",
    }
}

/// `due 14:00`, `due today`, `due tomorrow`, `due 20 Nov`: the due date
/// of a row as a watch draws it. `due` is `2026-11-20` or
/// `2026-11-20 09:00`.
fn due_line(due: &str, today: Date, lang: Lang) -> Option<String> {
    let (day, time) = match due.split_once(' ') {
        Some((day, time)) => (day, Some(time)),
        None => (due, None),
    };
    let day: Date = day.parse().ok()?;
    let word = say(lang, "fällig", "due");
    let when = if day == today {
        time.map_or_else(|| say(lang, "heute", "today").to_owned(), str::to_owned)
    } else if today.tomorrow().ok() == Some(day) {
        say(lang, "morgen", "tomorrow").to_owned()
    } else if today.yesterday().ok() == Some(day) {
        say(lang, "gestern", "yesterday").to_owned()
    } else {
        match lang {
            Lang::De => format!("{}.{}.", day.day(), day.month()),
            Lang::En => format!("{} {}", day.day(), month(day.month())),
        }
    };
    Some(format!("{word} {when}"))
}

fn month(number: i8) -> &'static str {
    const NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    usize::try_from(number - 1)
        .ok()
        .and_then(|i| NAMES.get(i))
        .copied()
        .unwrap_or_default()
}

/// What a press does, as the app's row decides it (ADR 0092 §2).
fn button(habit: &HabitRow) -> WatchHabitButton {
    match habit.kind.as_str() {
        "avoid" => WatchHabitButton::Relapse,
        "build" if habit.unit.is_some() => WatchHabitButton::Amount,
        "build" if habit.target > 1 => WatchHabitButton::Count,
        "build" => WatchHabitButton::Done,
        _ => WatchHabitButton::Unknown,
    }
}

/// `5/8 glass · streak 12`, `free for 9 d`: the figures beside a habit.
fn habit_line(habit: &HabitRow, lang: Lang) -> Option<String> {
    if habit.kind == "avoid" {
        return Some(match lang {
            Lang::De => format!("frei seit {} T", habit.streak),
            Lang::En => format!("free for {} d", habit.streak),
        });
    }
    let mut parts = Vec::new();
    if habit.unit.is_some() || habit.target > 1 {
        let unit = habit.unit.as_ref().map(|u| format!(" {u}"));
        parts.push(format!(
            "{}/{}{}",
            habit.amount,
            habit.target,
            unit.unwrap_or_default()
        ));
    }
    if habit.streak > 0 {
        parts.push(format!("{} {}", say(lang, "Serie", "streak"), habit.streak));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn watch_habit(habit: &HabitRow) -> WatchHabit {
    WatchHabit {
        button: button(habit),
        met: habit.met,
        amount: habit.amount,
        target: habit.target,
        unit: habit.unit.clone(),
        presets: habit.presets.clone(),
        streak: habit.streak,
    }
}

fn habit_row(id: &str, title: &str, habit: &HabitRow, lang: Lang) -> Result<WatchRow, MobileError> {
    Ok(WatchRow {
        id: parse_id(id)?,
        title: title.to_owned(),
        line: habit_line(habit, lang),
        mark: WatchMark::None,
        habit: Some(watch_habit(habit)),
        steps: None,
        notes: None,
    })
}

/// The steps of `task` (ADR 0154 §13): the items of its checklist in
/// their order, then the subtasks right below it in theirs. A dropped
/// subtask is no step.
fn steps_of(objects: &Objects, task: Id) -> Vec<WatchStep> {
    let mut items: Vec<_> = objects
        .checklist_items
        .iter()
        .filter(|i| i.owner == task)
        .collect();
    items.sort_by_key(|i| (i.position, i.id));
    let mut children: Vec<_> = objects
        .tasks
        .iter()
        .filter(|t| t.parent == Some(task) && t.dropped_at.is_none())
        .collect();
    children.sort_by_key(|t| (t.position, t.id));
    items
        .into_iter()
        .map(|i| WatchStep {
            id: i.id,
            kind: WatchStepKind::Item,
            title: i.text.clone(),
            done: i.checked,
            steps: None,
        })
        .chain(children.into_iter().map(|t| WatchStep {
            id: t.id,
            kind: WatchStepKind::Task,
            title: t.title.clone(),
            done: t.completed_at.is_some(),
            steps: count(&steps_of(objects, t.id)),
        }))
        .collect()
}

/// `text` without the blank around it, cut after `most` characters, and
/// whether it was cut.
fn cut(text: &str, most: usize) -> (String, bool) {
    let text = text.trim();
    match text.char_indices().nth(most) {
        Some((end, _)) => (text[..end].trim_end().to_owned(), true),
        None => (text.to_owned(), false),
    }
}

/// The note of `task`, if it says something.
fn note_of(objects: &Objects, task: Id) -> Option<&str> {
    objects
        .tasks
        .iter()
        .find(|t| t.id == task)
        .and_then(|t| t.note.as_deref())
        .filter(|note| !note.trim().is_empty())
}

/// The comments on `task`, the newest first.
fn comments_of(objects: &Objects, task: Id) -> Vec<&Comment> {
    let mut found: Vec<&Comment> = objects
        .comments
        .iter()
        .filter(|c| c.owner == task)
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse((c.created, c.id)));
    found
}

/// What a row says there is to read on its task (ADR 0154 §14); none
/// when there is neither a note nor a comment.
fn notes_of(objects: &Objects, task: Id) -> Option<WatchNotes> {
    let note = note_of(objects, task).is_some();
    let comments = objects.comments.iter().filter(|c| c.owner == task).count();
    (note || comments > 0).then(|| WatchNotes {
        note,
        comments: u32::try_from(comments).unwrap_or(u32::MAX),
    })
}

/// `laptop · 14:02`, `laptop · 3 Dec 14:02`: who wrote a comment and
/// when, the day only when it is not today. A comment that names no
/// author, as one still in the outbox, says the time alone.
fn comment_line(comment: &Comment, zone: &TimeZone, today: Date, lang: Lang) -> String {
    let at = comment.created.to_zoned(zone.clone());
    let time = format!("{:02}:{:02}", at.hour(), at.minute());
    let day = at.date();
    let when = if day == today {
        time
    } else {
        match lang {
            Lang::De => format!("{}.{}. {time}", day.day(), day.month()),
            Lang::En => format!("{} {} {time}", day.day(), month(day.month())),
        }
    };
    match &comment.created_by {
        Some(author) => format!("{} · {when}", author.device),
        None => when,
    }
}

/// How many of the steps are done; none when there are no steps.
fn count(steps: &[WatchStep]) -> Option<WatchSteps> {
    if steps.is_empty() {
        return None;
    }
    let done = steps.iter().filter(|s| s.done).count();
    Some(WatchSteps {
        done: u32::try_from(done).unwrap_or(u32::MAX),
        total: u32::try_from(steps.len()).unwrap_or(u32::MAX),
    })
}

fn task_row(
    row: &TaskRow,
    objects: &Objects,
    today: Date,
    lang: Lang,
    notes: bool,
) -> Result<WatchRow, MobileError> {
    if let Some(habit) = &row.habit {
        return habit_row(&row.id, &row.title, habit, lang);
    }
    let mark = match row.due_state {
        Due::Overdue => WatchMark::Overdue,
        Due::Soon => WatchMark::Soon,
        Due::None if row.flagged => WatchMark::Flagged,
        Due::None => WatchMark::None,
    };
    let line = row
        .due
        .as_deref()
        .and_then(|due| due_line(due, today, lang))
        .or_else(|| row.project.clone());
    let id = parse_id(&row.id)?;
    Ok(WatchRow {
        id,
        title: row.title.clone(),
        line,
        mark,
        habit: None,
        steps: count(&steps_of(objects, id)),
        notes: notes.then(|| notes_of(objects, id)).flatten(),
    })
}

/// One page of `rows`: from behind `after`, at most `limit`, and what to
/// ask the next one with.
fn page(
    rows: Vec<WatchRow>,
    limit: Option<u32>,
    after: Option<&str>,
) -> Result<(Vec<WatchRow>, Option<String>), Failure> {
    let limit = limit
        .and_then(|l| usize::try_from(l).ok())
        .unwrap_or(LIMIT)
        .clamp(1, MOST);
    let from = match after {
        None => 0,
        Some(after) => {
            rows.iter()
                .position(|r| r.id.to_string() == after)
                .ok_or_else(|| {
                    (
                        "unknown_after",
                        format!("the view has no row {after} any more"),
                    )
                })?
                + 1
        }
    };
    let more = rows.len() > from + limit;
    let rows: Vec<WatchRow> = rows.into_iter().skip(from).take(limit).collect();
    let next = if more {
        rows.last().map(|r| r.id.to_string())
    } else {
        None
    };
    Ok((rows, next))
}

/// What became of an action that was not applied.
fn refused(id: &str, reason: impl Into<String>) -> WatchOutcome {
    WatchOutcome {
        id: id.to_owned(),
        status: WatchStatus::Refused,
        reason: Some(reason.into()),
    }
}

/// The reason of an error without the name of its kind: a watch's log
/// reads `no clock is running`, not how the app sorts its errors.
fn reason_of(error: MobileError) -> String {
    match error {
        MobileError::Input { reason } => reason,
        other => other.to_string(),
    }
}

#[uniffi::export]
impl Samu {
    /// `index` of the watch contract (ADR 0154 §4): the chosen views with
    /// their counts, the running clock and the templates, as one JSON
    /// text. Never fails; what goes wrong is answered as an error.
    pub fn watch_index(&self) -> String {
        match self.index() {
            Ok(index) => text(serde_json::to_string(&index)),
            Err(error) => failure(failed(error)),
        }
    }

    /// `view` of the watch contract (ADR 0154 §4): one page of one chosen
    /// view. `request` and the answer are JSON texts. `notes` says that
    /// the calling adapter may read notes and comments (§14): only then
    /// a row says whether its task has any.
    pub fn watch_view(&self, request: String, notes: bool) -> String {
        match self.view_page(&request, notes) {
            Ok(view) => text(serde_json::to_string(&view)),
            Err(error) => failure(error),
        }
    }

    /// `task` of the watch contract (ADR 0154 §13): one task of a chosen
    /// view, or one below such a task, with its steps. `request` and the
    /// answer are JSON texts. `notes` says that the calling adapter may
    /// read notes and comments (§14): only then the answer has the
    /// task's note and its newest comments.
    pub fn watch_task(&self, request: String, notes: bool) -> String {
        match self.task_page(&request, notes) {
            Ok(task) => text(serde_json::to_string(&task)),
            Err(error) => failure(error),
        }
    }

    /// `apply` of the watch contract (ADR 0154 §5): the actions in their
    /// order, one outcome each. `adapter` names the calling app, its
    /// package: an action's id is unique within it. `request` and the
    /// answer are JSON texts.
    pub fn watch_apply(&self, adapter: String, request: String) -> String {
        match self.apply_all(&adapter, &request, Timestamp::now()) {
            Ok(response) => text(serde_json::to_string(&response)),
            Err(error) => failure(error),
        }
    }

    /// What a caller is answered that the user has not allowed (ADR 0154
    /// §10). Who is allowed is the app's to know, per phone; the words of
    /// the refusal are here, with the other errors.
    pub fn watch_not_allowed(&self) -> String {
        failure((
            "not_allowed",
            "the user has not allowed this app; it is listed in the settings, under watches".into(),
        ))
    }

    /// Every view the watches can show (ADR 0154 §8): the chosen ones
    /// first, in their order, then the others. A block perspective is not
    /// among them.
    pub fn watch_views(&self) -> Result<Vec<WatchChoice>, MobileError> {
        let offered = self.offered()?;
        let chosen = self.chosen_ids(&offered)?;
        let choice = |(id, kind, title): &(String, WatchViewKind, String), chosen| WatchChoice {
            id: id.clone(),
            kind: kind_word(*kind).into(),
            title: title.clone(),
            chosen,
        };
        let mut rows: Vec<WatchChoice> = chosen
            .iter()
            .filter_map(|id| offered.iter().find(|(o, ..)| o == id))
            .map(|view| choice(view, true))
            .collect();
        rows.extend(
            offered
                .iter()
                .filter(|(id, ..)| !chosen.contains(id))
                .map(|view| choice(view, false)),
        );
        Ok(rows)
    }

    /// Keeps which views the watches show, in this order. One that is not
    /// offered is refused.
    pub fn set_watch_views(&self, ids: Vec<String>) -> Result<(), MobileError> {
        let offered = self.offered()?;
        let mut kept: Vec<String> = Vec::new();
        for id in ids {
            if !offered.iter().any(|(o, ..)| *o == id) {
                return Err(input(format!("no view {id} for a watch")));
            }
            if !kept.contains(&id) {
                kept.push(id);
            }
        }
        self.cache()?
            .set_meta(VIEWS, Some(&Value::from(kept).to_string()))?;
        Ok(())
    }
}

impl Samu {
    /// Every view a watch can be given: Today, the inbox, the habits and
    /// the plain perspectives in their order.
    fn offered(&self) -> Result<Vec<(String, WatchViewKind, String)>, MobileError> {
        let lang = self.ui_lang();
        let mut views = vec![
            (
                TODAY.to_owned(),
                WatchViewKind::Today,
                say(lang, "Heute", "Today").to_owned(),
            ),
            (
                INBOX.to_owned(),
                WatchViewKind::Inbox,
                say(lang, "Eingang", "Inbox").to_owned(),
            ),
            (
                HABITS.to_owned(),
                WatchViewKind::Habits,
                "Habits".to_owned(),
            ),
        ];
        views.extend(
            self.perspectives()?
                .into_iter()
                .filter(|p| !p.blocks)
                .map(|p| (p.id, WatchViewKind::Perspective, p.title)),
        );
        Ok(views)
    }

    /// The ids chosen, those still offered; the three fixed views where
    /// nothing was chosen yet.
    fn chosen_ids(
        &self,
        offered: &[(String, WatchViewKind, String)],
    ) -> Result<Vec<String>, MobileError> {
        let kept: Option<Vec<String>> = self
            .cache()?
            .meta(VIEWS)?
            .and_then(|text| serde_json::from_str(&text).ok());
        let ids = kept.unwrap_or_else(|| vec![TODAY.into(), INBOX.into(), HABITS.into()]);
        Ok(ids
            .into_iter()
            .filter(|id| offered.iter().any(|(o, ..)| o == id))
            .collect())
    }

    /// The chosen views, in their order.
    fn chosen_views(&self) -> Result<Vec<(String, WatchViewKind, String)>, MobileError> {
        let offered = self.offered()?;
        Ok(self
            .chosen_ids(&offered)?
            .iter()
            .filter_map(|id| offered.iter().find(|(o, ..)| o == id).cloned())
            .collect())
    }

    /// Today in the account's zone.
    fn watch_today(&self) -> Result<Date, MobileError> {
        let cache = self.cache()?;
        let (settings, _) = Self::settings(&cache)?;
        Ok(Timestamp::now().to_zoned(settings.zone.clone()).date())
    }

    /// Every row of a view, as the app's own list has it; with `notes`,
    /// each says what there is to read on its task.
    fn watch_rows(
        &self,
        id: &str,
        kind: WatchViewKind,
        notes: bool,
    ) -> Result<Vec<WatchRow>, MobileError> {
        let lang = self.ui_lang();
        if kind == WatchViewKind::Habits {
            return self
                .habits()?
                .iter()
                .map(|h| habit_row(&h.id, &h.title, &h.habit, lang))
                .collect();
        }
        let rows: Vec<TaskRow> = match kind {
            WatchViewKind::Today => self.today()?,
            WatchViewKind::Inbox => flat(self.inbox(None)?),
            _ => flat(self.perspective(id.to_owned(), None)?),
        };
        let today = self.watch_today()?;
        let objects = {
            let cache = self.cache()?;
            Self::view(&cache)?.0
        };
        rows.iter()
            // A group shown only as the frame of its child is no row to
            // tick (ADR 0021 §2).
            .filter(|r| !r.context)
            .map(|r| task_row(r, &objects, today, lang, notes))
            .collect()
    }

    fn task_page(&self, request: &str, notes: bool) -> Result<WatchTask, Failure> {
        let request: WatchTaskRequest =
            serde_json::from_str(request).map_err(|e| ("bad_request", e.to_string()))?;
        versioned(request.version)?;
        let unknown = || {
            (
                "unknown_task",
                format!("no task {} in a view of the watches", request.id),
            )
        };
        let objects = {
            let cache = self.cache().map_err(failed)?;
            Self::view(&cache).map_err(failed)?.0
        };
        let task = objects
            .tasks
            .iter()
            .find(|t| t.id == request.id)
            .ok_or_else(unknown)?;
        // The task and the groups above it, the nearest first. A watch
        // reads what the chosen views show (§10): a task of theirs, and
        // what is below one. The length bounds a chain that loops.
        let mut chain = vec![task.id];
        let mut above = task.parent;
        while let Some(id) = above
            && !chain.contains(&id)
            && chain.len() <= objects.tasks.len()
        {
            chain.push(id);
            above = objects
                .tasks
                .iter()
                .find(|t| t.id == id)
                .and_then(|t| t.parent);
        }
        let mut shown = None;
        let mut reachable = false;
        for (id, kind, _) in self.chosen_views().map_err(failed)? {
            if kind == WatchViewKind::Habits {
                continue;
            }
            for row in self.watch_rows(&id, kind, false).map_err(failed)? {
                reachable = reachable || chain.contains(&row.id);
                if row.id == task.id {
                    shown = Some(row);
                }
            }
        }
        if !reachable {
            return Err(unknown());
        }
        let (line, mark) = match shown {
            Some(row) => (row.line, row.mark),
            None => (None, WatchMark::None),
        };
        let (note, comments) = if notes {
            self.read_notes(&objects, task.id).map_err(failed)?
        } else {
            (None, Vec::new())
        };
        Ok(WatchTask {
            version: WATCH_VERSION,
            id: task.id,
            title: task.title.clone(),
            line,
            mark,
            steps: steps_of(&objects, task.id),
            note,
            comments,
        })
    }

    /// The note of `task` and its newest comments as a watch gets them
    /// (ADR 0154 §14): cut where they are long, the newest comment
    /// first.
    fn read_notes(
        &self,
        objects: &Objects,
        task: Id,
    ) -> Result<(Option<WatchNote>, Vec<WatchComment>), MobileError> {
        let lang = self.ui_lang();
        let zone = {
            let cache = self.cache()?;
            Self::settings(&cache)?.0.zone
        };
        let today = Timestamp::now().to_zoned(zone.clone()).date();
        let note = note_of(objects, task).map(|note| {
            let (text, more) = cut(note, NOTE_CHARS);
            WatchNote { text, more }
        });
        let comments = comments_of(objects, task)
            .into_iter()
            .take(COMMENTS)
            .map(|comment| {
                let (text, more) = cut(&comment.body, COMMENT_CHARS);
                WatchComment {
                    id: comment.id,
                    line: comment_line(comment, &zone, today, lang),
                    text,
                    more,
                }
            })
            .collect();
        Ok((note, comments))
    }

    fn index(&self) -> Result<WatchIndex, MobileError> {
        let mut views = Vec::new();
        for (id, kind, title) in self.chosen_views()? {
            let count = self.watch_rows(&id, kind, false)?.len();
            views.push(WatchViewInfo {
                id,
                kind,
                title,
                count: u32::try_from(count).unwrap_or(u32::MAX),
            });
        }
        let clock = match self.running_clock()? {
            Some(clock) => Some(WatchClock {
                task: parse_id(&clock.owner_id)?,
                title: clock.title,
                started: Timestamp::from_millisecond(clock.start_ms)
                    .map_err(|e| input(e.to_string()))?,
            }),
            None => None,
        };
        let templates = self
            .templates()?
            .into_iter()
            .map(|t| {
                Ok(WatchTemplate {
                    id: parse_id(&t.id)?,
                    title: t.title,
                })
            })
            .collect::<Result<_, MobileError>>()?;
        Ok(WatchIndex {
            version: WATCH_VERSION,
            versions: vec![WATCH_VERSION],
            views,
            clock,
            templates,
        })
    }

    fn view_page(&self, request: &str, notes: bool) -> Result<WatchView, Failure> {
        let request: WatchViewRequest =
            serde_json::from_str(request).map_err(|e| ("bad_request", e.to_string()))?;
        versioned(request.version)?;
        let (id, kind, _) = self
            .chosen_views()
            .map_err(failed)?
            .into_iter()
            .find(|(id, ..)| *id == request.id)
            .ok_or_else(|| ("unknown_view", format!("no view {}", request.id)))?;
        let rows = self.watch_rows(&id, kind, notes).map_err(failed)?;
        let (rows, next) = page(rows, request.limit, request.after.as_deref())?;
        Ok(WatchView {
            version: WATCH_VERSION,
            id,
            rows,
            next,
        })
    }

    /// The actions applied and when, without those older than the time
    /// they are kept.
    fn applied(&self, now: Timestamp) -> Result<Map<String, Value>, MobileError> {
        let kept: Map<String, Value> = self
            .cache()?
            .meta(APPLIED)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Ok(kept
            .into_iter()
            .filter(|(_, when)| {
                when.as_str()
                    .and_then(|w| w.parse::<Timestamp>().ok())
                    .is_some_and(|w| now.as_second() - w.as_second() <= KEPT_SECONDS)
            })
            .collect())
    }

    /// `now` is the phone's time, given so that a test can set it.
    fn apply_all(
        &self,
        adapter: &str,
        request: &str,
        now: Timestamp,
    ) -> Result<WatchApplyResponse, Failure> {
        let request: WatchApplyRequest =
            serde_json::from_str(request).map_err(|e| ("bad_request", e.to_string()))?;
        versioned(request.version)?;
        let mut applied = self.applied(now).map_err(failed)?;
        let mut outcomes = Vec::with_capacity(request.actions.len());
        for action in request.actions {
            let key = format!("{adapter}\n{}", action.id);
            if applied.contains_key(&key) {
                outcomes.push(WatchOutcome {
                    id: action.id,
                    status: WatchStatus::Duplicate,
                    reason: None,
                });
                continue;
            }
            match self.apply_one(&action, now) {
                Ok(()) => {
                    // Kept after each one: an action applied and not
                    // remembered would be applied again.
                    applied.insert(key, Value::String(now.to_string()));
                    self.cache()
                        .and_then(|cache| {
                            Ok(cache.set_meta(
                                APPLIED,
                                Some(&Value::Object(applied.clone()).to_string()),
                            )?)
                        })
                        .map_err(failed)?;
                    outcomes.push(WatchOutcome {
                        id: action.id,
                        status: WatchStatus::Applied,
                        reason: None,
                    });
                }
                Err(error) => outcomes.push(refused(&action.id, reason_of(error))),
            }
        }
        Ok(WatchApplyResponse {
            version: WATCH_VERSION,
            outcomes,
        })
    }

    /// One action, as if it had been tapped in the app at its `at`.
    fn apply_one(&self, action: &WatchAction, now: Timestamp) -> Result<(), MobileError> {
        let ahead = action.at.as_second() - now.as_second();
        if ahead > AHEAD_SECONDS {
            return Err(input(format!(
                "{} is ahead of the phone's time {now}",
                action.at
            )));
        }
        if -ahead > KEPT_SECONDS {
            return Err(input(format!("{} is older than seven days", action.at)));
        }
        // Two clocks never agree to the second: a little ahead is now.
        let at = action.at.min(now);
        match &action.what {
            WatchActionKind::Complete { task } => {
                let open = {
                    let cache = self.cache()?;
                    let (objects, _) = Self::view(&cache)?;
                    objects.tasks.iter().any(|t| t.id == *task && is_open(t))
                };
                if !open {
                    return Err(input(format!("no open task {task}")));
                }
                self.close_task_at(&task.to_string(), "completed_at", at)?;
            }
            WatchActionKind::ClockIn { task } => {
                self.clock_in_at(&task.to_string(), at)?;
            }
            WatchActionKind::ClockOut => {
                if !self.clock_out_at(at)? {
                    return Err(input("no clock is running"));
                }
            }
            WatchActionKind::Habit {
                task,
                entry,
                amount,
                day,
            } => {
                let status = match entry {
                    HabitEntryStatus::Done => "done",
                    HabitEntryStatus::Fail => "fail",
                    HabitEntryStatus::Pause => "pause",
                    HabitEntryStatus::Unknown => {
                        return Err(input("an entry is done, fail or pause"));
                    }
                };
                let day = match day {
                    Some(day) => *day,
                    None => self.day_of(at)?,
                };
                self.enter_habit(
                    task.to_string(),
                    status.into(),
                    Some(day.to_string()),
                    *amount,
                )?;
            }
            WatchActionKind::Capture { text, template } => {
                let text = text.as_deref().map(str::trim).unwrap_or_default();
                let line = match (text.is_empty(), template) {
                    (false, _) => text.to_owned(),
                    // Only a template: its line with the time in it, to be
                    // completed on the phone.
                    (true, Some(_)) => self.time_of(at)?,
                    (true, None) => return Err(input("a capture needs a text or a template")),
                };
                self.make_at(&line, None, None, None, *template, at)?;
            }
            WatchActionKind::Check { item, checked } => {
                self.checklist_check(item.to_string(), *checked)?;
            }
            WatchActionKind::Unknown => {
                return Err(input("this app does not know this kind of action"));
            }
        }
        Ok(())
    }

    /// The day of `at` in the account's zone.
    fn day_of(&self, at: Timestamp) -> Result<Date, MobileError> {
        let cache = self.cache()?;
        let (settings, _) = Self::settings(&cache)?;
        Ok(at.to_zoned(settings.zone.clone()).date())
    }

    /// `10:31`: the time of `at` in the account's zone.
    fn time_of(&self, at: Timestamp) -> Result<String, MobileError> {
        let cache = self.cache()?;
        let (settings, _) = Self::settings(&cache)?;
        let time = at.to_zoned(settings.zone.clone()).time();
        Ok(format!("{:02}:{:02}", time.hour(), time.minute()))
    }
}

/// The rows of every section, one after the other.
fn flat(sections: Vec<crate::Section>) -> Vec<TaskRow> {
    sections.into_iter().flat_map(|s| s.rows).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]
mod tests {
    use std::sync::Arc;

    use jiff::ToSpan;
    use samu_api::{Change, Id, ObjectKind};

    use super::*;

    /// `seconds` before `now`, for an action's `at`.
    fn ago(now: Timestamp, seconds: i64) -> Timestamp {
        now.checked_sub(seconds.seconds()).unwrap()
    }

    fn unique() -> u32 {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// A phone that never saw a server: the outbox alone carries it. Its
    /// directory goes with it.
    struct Phone(Arc<Samu>);

    impl std::ops::Deref for Phone {
        type Target = Samu;
        fn deref(&self) -> &Samu {
            &self.0
        }
    }

    impl Drop for Phone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.dir);
        }
    }

    fn phone() -> Phone {
        let dir =
            std::env::temp_dir().join(format!("samu-watch-{}-{}", std::process::id(), unique()));
        let samu = Samu::open(dir.display().to_string()).unwrap();
        samu.set_lang("en".into());
        Phone(samu)
    }

    fn create(samu: &Samu, kind: ObjectKind, value: Value) -> Id {
        let id: Id = value["id"].as_str().unwrap().parse().unwrap();
        samu.queue(|_, stamp| {
            Ok(vec![Change::Create {
                object: id,
                kind,
                value,
                hlc: stamp(),
            }])
        })
        .unwrap();
        id
    }

    fn template(samu: &Samu, title: &str, text: &str) -> Id {
        let id = Id::new().to_string();
        create(
            samu,
            ObjectKind::Template,
            json!({"id": id, "created": "2026-11-08T08:00:00Z",
                   "modified": "2026-11-08T08:00:00Z", "title": title, "text": text,
                   "position": 0}),
        )
    }

    fn habit(samu: &Samu, title: &str, habit: Value) -> String {
        let id = samu.capture(title.into(), None).unwrap();
        let task = parse_id(&id).unwrap();
        samu.queue(|_, stamp| {
            Ok(vec![Change::Set {
                object: task,
                field: "habit".into(),
                value: habit,
                note: None,
                hlc: stamp(),
            }])
        })
        .unwrap();
        id
    }

    fn index(samu: &Samu) -> WatchIndex {
        serde_json::from_str(&samu.watch_index()).unwrap()
    }

    fn view(samu: &Samu, request: Value) -> WatchView {
        let answer = samu.watch_view(request.to_string(), false);
        serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{answer}: {e}"))
    }

    fn error(answer: &str) -> String {
        let error: WatchError = serde_json::from_str(answer).unwrap();
        assert_eq!(error.version, WATCH_VERSION);
        error.error.code
    }

    fn apply(samu: &Samu, adapter: &str, actions: Value) -> Vec<WatchOutcome> {
        let answer = samu.watch_apply(
            adapter.into(),
            json!({"version": 1, "actions": actions}).to_string(),
        );
        let response: WatchApplyResponse =
            serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{answer}: {e}"));
        response.outcomes
    }

    fn statuses(outcomes: &[WatchOutcome]) -> Vec<WatchStatus> {
        outcomes.iter().map(|o| o.status).collect()
    }

    fn objects(samu: &Samu) -> Objects {
        let cache = samu.cache().unwrap();
        Samu::view(&cache).unwrap().0
    }

    fn titles(view: &WatchView) -> Vec<&str> {
        view.rows.iter().map(|r| r.title.as_str()).collect()
    }

    #[test]
    fn the_index_lists_the_three_views_with_what_they_hold() {
        let samu = phone();
        samu.capture("Buy milk".into(), None).unwrap();
        samu.capture("Call the plumber".into(), None).unwrap();
        habit(&samu, "Stretch", json!({"kind": "build"}));
        let call = template(&samu, "Call", "Call");

        let index = index(&samu);
        assert_eq!(index.version, 1);
        assert_eq!(index.versions, [1]);
        let views: Vec<(&str, WatchViewKind, &str, u32)> = index
            .views
            .iter()
            .map(|v| (v.id.as_str(), v.kind, v.title.as_str(), v.count))
            .collect();
        assert_eq!(
            views,
            [
                ("today", WatchViewKind::Today, "Today", 0),
                ("inbox", WatchViewKind::Inbox, "Inbox", 3),
                ("habits", WatchViewKind::Habits, "Habits", 1),
            ]
        );
        assert_eq!(index.clock, None);
        assert_eq!(
            index.templates,
            [WatchTemplate {
                id: call,
                title: "Call".into()
            }]
        );
        // The count is the number of rows the view answers.
        let inbox = view(&samu, json!({"version": 1, "id": "inbox"}));
        assert_eq!(inbox.rows.len(), 3);
    }

    #[test]
    fn the_titles_follow_the_language_of_the_app() {
        let samu = phone();
        samu.set_lang("de".into());
        let titles: Vec<String> = index(&samu).views.into_iter().map(|v| v.title).collect();
        assert_eq!(titles, ["Heute", "Eingang", "Habits"]);
    }

    #[test]
    fn a_view_comes_in_pages() {
        let samu = phone();
        for n in 1..=5 {
            samu.capture(format!("Task {n}"), None).unwrap();
        }
        let first = view(&samu, json!({"version": 1, "id": "inbox", "limit": 2}));
        assert_eq!(first.rows.len(), 2);
        let second = view(
            &samu,
            json!({"version": 1, "id": "inbox", "limit": 2, "after": first.next}),
        );
        let third = view(
            &samu,
            json!({"version": 1, "id": "inbox", "limit": 2, "after": second.next}),
        );
        assert_eq!(third.rows.len(), 1);
        assert_eq!(third.next, None, "the last page names no next");
        let mut all: Vec<&str> = [&first, &second, &third]
            .into_iter()
            .flat_map(titles)
            .collect();
        all.sort_unstable();
        assert_eq!(all, ["Task 1", "Task 2", "Task 3", "Task 4", "Task 5"]);

        // A page that ends exactly at the last row names no next either.
        let whole = view(&samu, json!({"version": 1, "id": "inbox", "limit": 5}));
        assert_eq!((whole.rows.len(), whole.next), (5, None));
        // More than the most a watch gets is cut, nought is one.
        for n in 6..=60 {
            samu.capture(format!("Task {n}"), None).unwrap();
        }
        let most = view(&samu, json!({"version": 1, "id": "inbox", "limit": 500}));
        assert_eq!(most.rows.len(), 50);
        let least = view(&samu, json!({"version": 1, "id": "inbox", "limit": 0}));
        assert_eq!(least.rows.len(), 1);
        let plain = view(&samu, json!({"version": 1, "id": "inbox"}));
        assert_eq!(plain.rows.len(), 20);
    }

    #[test]
    fn what_cannot_be_answered_is_an_error_with_a_code() {
        let samu = phone();
        samu.capture("Buy milk".into(), None).unwrap();
        let ask = |request: Value| error(&samu.watch_view(request.to_string(), false));
        assert_eq!(ask(json!({"version": 1, "id": "nowhere"})), "unknown_view");
        assert_eq!(
            ask(json!({"version": 1, "id": "inbox", "after": Id::new().to_string()})),
            "unknown_after"
        );
        assert_eq!(
            ask(json!({"version": 2, "id": "inbox"})),
            "unsupported_version"
        );
        assert_eq!(error(&samu.watch_view("{".into(), false)), "bad_request");
        assert_eq!(
            error(&samu.watch_apply("a".into(), "[]".into())),
            "bad_request"
        );
        assert_eq!(
            error(&samu.watch_apply("a".into(), json!({"version": 9, "actions": []}).to_string())),
            "unsupported_version"
        );
    }

    #[test]
    fn a_caller_that_is_not_allowed_gets_an_error_of_the_contract() {
        let answer = phone().watch_not_allowed();
        let refused: WatchError = serde_json::from_str(&answer).unwrap();
        assert_eq!(refused.version, WATCH_VERSION);
        assert_eq!(refused.error.code, "not_allowed");
        assert!(!refused.error.reason.is_empty());
    }

    #[test]
    fn a_row_says_when_it_is_due_and_how_it_stands_out() {
        let samu = phone();
        let flagged = samu.capture("Call the plumber".into(), None).unwrap();
        samu.set_flag(flagged, true).unwrap();
        let today = samu.watch_today().unwrap();
        let old = samu.capture("Renew the passport".into(), None).unwrap();
        samu.set_field(
            &old,
            "due",
            json!({"date": today.yesterday().unwrap().to_string()}),
        )
        .unwrap();

        let rows = view(&samu, json!({"version": 1, "id": "today"})).rows;
        let by_title = |title: &str| rows.iter().find(|r| r.title == title).unwrap();
        assert_eq!(by_title("Call the plumber").mark, WatchMark::Flagged);
        assert_eq!(by_title("Call the plumber").line, None);
        assert_eq!(by_title("Renew the passport").mark, WatchMark::Overdue);
        assert_eq!(
            by_title("Renew the passport").line.as_deref(),
            Some("due yesterday")
        );
    }

    #[test]
    fn the_due_line_names_the_day_as_a_watch_can_draw_it() {
        let today: Date = "2026-12-03".parse().unwrap();
        let line = |due, lang| due_line(due, today, lang);
        assert_eq!(line("2026-12-03 14:00", Lang::En).unwrap(), "due 14:00");
        assert_eq!(line("2026-12-03", Lang::En).unwrap(), "due today");
        assert_eq!(line("2026-12-04 09:00", Lang::De).unwrap(), "fällig morgen");
        assert_eq!(line("2026-12-02", Lang::De).unwrap(), "fällig gestern");
        assert_eq!(line("2026-11-20", Lang::En).unwrap(), "due 20 Nov");
        assert_eq!(line("2026-11-20", Lang::De).unwrap(), "fällig 20.11.");
        assert_eq!(line("soon", Lang::En), None);
    }

    #[test]
    fn habits_carry_their_button_and_their_figures() {
        let samu = phone();
        habit(
            &samu,
            "Water",
            json!({"kind": "build", "times": 8, "per": "day", "unit": "glass"}),
        );
        habit(&samu, "Stretch", json!({"kind": "build"}));
        habit(
            &samu,
            "Push-ups",
            json!({"kind": "build", "times": 3, "per": "day"}),
        );
        habit(&samu, "No sweets", json!({"kind": "avoid"}));

        let rows = view(&samu, json!({"version": 1, "id": "habits"})).rows;
        let of = |title: &str| {
            let row = rows.iter().find(|r| r.title == title).unwrap();
            (row.habit.clone().unwrap(), row.line.clone())
        };
        let (water, line) = of("Water");
        assert_eq!(water.button, WatchHabitButton::Amount);
        assert_eq!((water.amount, water.target), (0, 8));
        assert_eq!(water.unit.as_deref(), Some("glass"));
        assert!(!water.presets.is_empty());
        assert_eq!(line.as_deref(), Some("0/8 glass"));
        assert_eq!(of("Stretch").0.button, WatchHabitButton::Done);
        assert_eq!(of("Stretch").1, None);
        assert_eq!(of("Push-ups").0.button, WatchHabitButton::Count);
        assert_eq!(of("Push-ups").1.as_deref(), Some("0/3"));
        assert_eq!(of("No sweets").0.button, WatchHabitButton::Relapse);
        assert_eq!(of("No sweets").1.as_deref(), Some("free for 0 d"));
    }

    #[test]
    fn each_action_is_applied_at_the_time_the_watch_names() {
        let samu = phone();
        let now = Timestamp::now();
        let milk = samu.capture("Buy milk".into(), None).unwrap();
        let receipt = samu.capture("Scan the receipt".into(), None).unwrap();
        let water = habit(
            &samu,
            "Water",
            json!({"kind": "build", "times": 8, "per": "day", "unit": "glass"}),
        );
        let call = template(&samu, "Call", "Call !");
        let day = samu.day_of(ago(now, 3000)).unwrap();
        let (t1, t2, t3, t4, t5, t6, t7) = (
            ago(now, 3600),
            ago(now, 3500),
            ago(now, 3400),
            ago(now, 3300),
            ago(now, 3000),
            ago(now, 2000),
            ago(now, 1000),
        );

        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                {"id": "a1", "at": t1, "kind": "clock_in", "task": receipt},
                {"id": "a2", "at": t2, "kind": "clock_out"},
                {"id": "a3", "at": t3, "kind": "clock_in", "task": milk},
                {"id": "a4", "at": t4, "kind": "complete", "task": milk},
                {"id": "a5", "at": t5, "kind": "habit", "task": water, "entry": "done",
                 "amount": 3, "day": day},
                {"id": "a6", "at": t6, "kind": "capture", "text": "Water the plants"},
                {"id": "a7", "at": t7, "kind": "capture", "template": call},
            ]),
        );
        assert_eq!(
            statuses(&outcomes),
            [WatchStatus::Applied; 7],
            "{outcomes:?}"
        );

        // Asked of what the phone holds, not of the outcomes.
        let objects = objects(&samu);
        let clock = |owner: &str| {
            let owner = parse_id(owner).unwrap();
            let clock = objects.clocks.iter().find(|c| c.owner == owner).unwrap();
            (clock.start, clock.end)
        };
        assert_eq!(clock(&receipt), (t1, Some(t2)));
        assert_eq!(
            clock(&milk),
            (t3, Some(t4)),
            "the clock stops where the task was completed"
        );
        let task = |title: &str| objects.tasks.iter().find(|t| t.title == title).unwrap();
        assert_eq!(task("Buy milk").completed_at, Some(t4));
        let entry = &objects.habit_entries[0];
        assert_eq!(
            (entry.habit.to_string(), entry.day, entry.amount),
            (water, day, Some(3))
        );
        assert_eq!(task("Water the plants").created, t6);
        assert!(!task("Water the plants").flagged);
        let filed = samu.time_of(t7).unwrap();
        let from_template = task(&format!("Call {filed}"));
        assert_eq!(from_template.created, t7);
        assert!(from_template.flagged, "the template's line is applied");
        assert_eq!(index(&samu).clock, None);
    }

    #[test]
    fn the_index_shows_the_clock_a_watch_started() {
        let samu = phone();
        let now = Timestamp::now();
        let receipt = samu.capture("Scan the receipt".into(), None).unwrap();
        let started = ago(now, 600);
        apply(
            &samu,
            "adapter",
            json!([{"id": "a1", "at": started, "kind": "clock_in", "task": receipt}]),
        );
        let clock = index(&samu).clock.unwrap();
        assert_eq!(clock.task.to_string(), receipt);
        assert_eq!(clock.title, "Scan the receipt");
        // To the millisecond: that is how the app's bar keeps it.
        assert_eq!(clock.started.as_millisecond(), started.as_millisecond());
    }

    #[test]
    fn an_action_delivered_twice_is_applied_once() {
        let samu = phone();
        let now = Timestamp::now();
        let water = habit(
            &samu,
            "Water",
            json!({"kind": "build", "times": 8, "per": "day", "unit": "glass"}),
        );
        let action = json!([{"id": "a1", "at": ago(now, 60), "kind": "habit", "task": water,
                             "entry": "done", "amount": 2}]);
        let first = apply(&samu, "garmin", action.clone());
        let again = apply(&samu, "garmin", action.clone());
        assert_eq!(statuses(&first), [WatchStatus::Applied]);
        assert_eq!(statuses(&again), [WatchStatus::Duplicate]);
        assert_eq!(objects(&samu).habit_entries.len(), 1);

        // The id is unique within an adapter, not among them.
        let other = apply(&samu, "pebble", action);
        assert_eq!(statuses(&other), [WatchStatus::Applied]);
        assert_eq!(objects(&samu).habit_entries.len(), 2);

        // The memory is in the database, not in the process.
        let reopened = Samu::open(samu.dir.display().to_string()).unwrap();
        let later = apply(
            &reopened,
            "garmin",
            json!([{"id": "a1", "at": ago(now, 60), "kind": "clock_out"}]),
        );
        assert_eq!(statuses(&later), [WatchStatus::Duplicate]);
    }

    #[test]
    fn an_id_is_forgotten_after_seven_days() {
        let samu = phone();
        let now = Timestamp::now();
        let old = ago(now, KEPT_SECONDS + 60).to_string();
        let fresh = ago(now, KEPT_SECONDS - 60).to_string();
        samu.cache()
            .unwrap()
            .set_meta(
                APPLIED,
                Some(&json!({"a\nold": old, "a\nfresh": fresh, "a\nbroken": 7}).to_string()),
            )
            .unwrap();
        let kept: Vec<String> = samu.applied(now).unwrap().keys().cloned().collect();
        assert_eq!(kept, ["a\nfresh"]);
    }

    #[test]
    fn one_refused_does_not_stop_the_rest() {
        let samu = phone();
        let now = Timestamp::now();
        let milk = samu.capture("Buy milk".into(), None).unwrap();
        let gone = Id::new().to_string();
        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                {"id": "a1", "at": ago(now, 50), "kind": "clock_out"},
                {"id": "a2", "at": ago(now, 40), "kind": "complete", "task": gone},
                {"id": "a3", "at": ago(now, 30), "kind": "capture"},
                {"id": "a4", "at": ago(now, 20), "kind": "dance"},
                {"id": "a5", "at": ago(now, 10), "kind": "capture", "template": gone},
                {"id": "a6", "at": ago(now, 5), "kind": "complete", "task": milk},
                {"id": "a7", "at": ago(now, 4), "kind": "complete", "task": milk},
            ]),
        );
        use WatchStatus::{Applied, Refused};
        assert_eq!(
            statuses(&outcomes),
            [
                Refused, Refused, Refused, Refused, Refused, Applied, Refused
            ],
            "{outcomes:?}"
        );
        assert_eq!(outcomes[0].reason.as_deref(), Some("no clock is running"));
        assert!(outcomes[5].reason.is_none());
        let objects = objects(&samu);
        assert_eq!(objects.tasks.len(), 1, "a refused capture makes nothing");
        assert!(objects.tasks[0].completed_at.is_some());

        // A refused action is not remembered: it may be applied later.
        let receipt = samu.capture("Scan the receipt".into(), None).unwrap();
        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                {"id": "b1", "at": ago(now, 3), "kind": "clock_in", "task": receipt},
                {"id": "a1", "at": ago(now, 2), "kind": "clock_out"},
            ]),
        );
        assert_eq!(statuses(&outcomes), [Applied, Applied]);
    }

    #[test]
    fn a_watch_a_little_ahead_counts_as_now_and_far_off_is_refused() {
        let samu = phone();
        let now = Timestamp::now();
        let milk = samu.capture("Buy milk".into(), None).unwrap();
        let receipt = samu.capture("Scan the receipt".into(), None).unwrap();
        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                {"id": "a1", "at": ago(now, -180), "kind": "complete", "task": milk},
                {"id": "a2", "at": ago(now, KEPT_SECONDS + 3600), "kind": "complete", "task": milk},
                {"id": "a3", "at": ago(now, -60), "kind": "complete", "task": receipt},
            ]),
        );
        use WatchStatus::{Applied, Refused};
        assert_eq!(
            statuses(&outcomes),
            [Refused, Refused, Applied],
            "{outcomes:?}"
        );
        let after = Timestamp::now();
        let objects = objects(&samu);
        let done = |id: &str| {
            let id = parse_id(id).unwrap();
            objects
                .tasks
                .iter()
                .find(|t| t.id == id)
                .unwrap()
                .completed_at
        };
        assert_eq!(done(&milk), None);
        let completed = done(&receipt).unwrap();
        assert!(
            completed >= now && completed <= after,
            "{completed} is the phone's time, not a minute ahead"
        );
    }

    #[test]
    fn a_habit_entry_without_a_day_counts_for_the_day_of_its_time() {
        let samu = phone();
        let now = Timestamp::now();
        let sweets = habit(&samu, "No sweets", json!({"kind": "avoid"}));
        let at = ago(now, 26 * 3600);
        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                {"id": "a1", "at": at, "kind": "habit", "task": sweets, "entry": "fail"},
                {"id": "a2", "at": at, "kind": "habit", "task": sweets, "entry": "done"},
                {"id": "a3", "at": at, "kind": "habit", "task": sweets, "entry": "later"},
            ]),
        );
        use WatchStatus::{Applied, Refused};
        assert_eq!(
            statuses(&outcomes),
            [Applied, Refused, Refused],
            "{outcomes:?}"
        );
        let objects = objects(&samu);
        assert_eq!(objects.habit_entries.len(), 1);
        assert_eq!(objects.habit_entries[0].day, samu.day_of(at).unwrap());
        assert_eq!(objects.habit_entries[0].status, HabitEntryStatus::Fail);
    }

    #[test]
    fn the_views_are_chosen_and_ordered_in_the_app() {
        let samu = phone();
        samu.capture("Buy milk".into(), None).unwrap();
        let waiting = samu
            .create_perspective("Waiting".into(), None, "milk".into())
            .unwrap();
        let morning = Id::new().to_string();
        create(
            &samu,
            ObjectKind::Perspective,
            json!({"id": morning, "created": "2026-11-16T08:00:00Z",
                   "modified": "2026-11-16T09:30:00Z", "title": "Morning",
                   "filter": "available", "view": "list",
                   "blocks": [{"view": "today"}, {"view": "flagged"}],
                   "dedupe": false, "position": 9}),
        );

        let choices = samu.watch_views().unwrap();
        let shown: Vec<(&str, &str, bool)> = choices
            .iter()
            .map(|c| (c.title.as_str(), c.kind.as_str(), c.chosen))
            .collect();
        assert_eq!(
            shown,
            [
                ("Today", "today", true),
                ("Inbox", "inbox", true),
                ("Habits", "habits", true),
                ("Waiting", "perspective", false),
            ],
            "a block perspective is not offered"
        );
        assert!(samu.set_watch_views(vec![morning.clone()]).is_err());
        assert_eq!(
            error(&samu.watch_view(json!({"version": 1, "id": waiting}).to_string(), false)),
            "unknown_view",
            "a view that is not chosen is not answered"
        );

        samu.set_watch_views(vec![waiting.clone(), "inbox".into(), waiting.clone()])
            .unwrap();
        let ids: Vec<String> = index(&samu).views.into_iter().map(|v| v.id).collect();
        assert_eq!(ids, [waiting.clone(), "inbox".to_owned()]);
        let rows = view(&samu, json!({"version": 1, "id": waiting}));
        assert_eq!(titles(&rows), ["Buy milk"]);
        assert_eq!(
            error(&samu.watch_view(json!({"version": 1, "id": "today"}).to_string(), false)),
            "unknown_view"
        );
        let first: Vec<bool> = samu
            .watch_views()
            .unwrap()
            .iter()
            .map(|c| c.chosen)
            .collect();
        assert_eq!(first, [true, true, false, false]);

        // None at all is a choice too, not the start again.
        samu.set_watch_views(Vec::new()).unwrap();
        assert!(index(&samu).views.is_empty());
    }

    fn task(samu: &Samu, id: &str) -> WatchTask {
        let answer = samu.watch_task(json!({"version": 1, "id": id}).to_string(), false);
        serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{answer}: {e}"))
    }

    fn steps(task: &WatchTask) -> Vec<(&str, WatchStepKind, bool)> {
        task.steps
            .iter()
            .map(|s| (s.title.as_str(), s.kind, s.done))
            .collect()
    }

    #[test]
    fn a_task_answers_its_checklist_and_then_its_subtasks() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        let plain = samu.capture("Call the plumber".into(), None).unwrap();
        let items = samu
            .checklist_add(shop.clone(), "Milk\nBread".into())
            .unwrap();
        samu.checklist_check(items[0].clone(), true).unwrap();
        let drinks = samu
            .capture_under("Fetch the drinks".into(), shop.clone())
            .unwrap();
        let bottles = samu
            .capture_under("Return the bottles".into(), shop.clone())
            .unwrap();
        samu.checklist_add(drinks.clone(), "Water\nJuice".into())
            .unwrap();
        samu.close_task_at(&bottles, "completed_at", Timestamp::now())
            .unwrap();

        let page = task(&samu, &shop);
        assert_eq!(page.title, "Shop for the weekend");
        use WatchStepKind::{Item, Task};
        assert_eq!(
            steps(&page),
            [
                ("Milk", Item, true),
                ("Bread", Item, false),
                ("Fetch the drinks", Task, false),
                ("Return the bottles", Task, true),
            ]
        );
        assert_eq!(page.steps[2].steps, Some(WatchSteps { done: 0, total: 2 }));
        assert_eq!(page.steps[3].steps, None);

        // Its row counts them, and a task without steps says nothing.
        let inbox = view(&samu, json!({"version": 1, "id": "inbox"}));
        let row = |id: &str| inbox.rows.iter().find(|r| r.id.to_string() == id).unwrap();
        assert_eq!(row(&shop).steps, Some(WatchSteps { done: 2, total: 4 }));
        assert_eq!(row(&plain).steps, None);
        assert!(task(&samu, &plain).steps.is_empty());

        // A subtask is a task to ask for, though no view shows it alone.
        let below = task(&samu, &drinks);
        assert_eq!(
            steps(&below),
            [("Water", Item, false), ("Juice", Item, false)]
        );
    }

    #[test]
    fn a_task_no_chosen_view_shows_is_unknown() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        let ask = |id: &str| samu.watch_task(json!({"version": 1, "id": id}).to_string(), false);
        assert_eq!(task(&samu, &shop).id.to_string(), shop);
        assert_eq!(error(&ask(&Id::new().to_string())), "unknown_task");
        // The inbox is no view of the watches any more: its tasks are
        // not read, by their id either.
        samu.set_watch_views(vec![TODAY.into()]).unwrap();
        assert_eq!(error(&ask(&shop)), "unknown_task");
        assert_eq!(error(&samu.watch_task("{}".into(), false)), "bad_request");
        assert_eq!(
            error(&samu.watch_task(json!({"version": 2, "id": shop}).to_string(), false)),
            "unsupported_version"
        );
    }

    #[test]
    fn check_ticks_an_item_and_unticks_it() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        let items = samu
            .checklist_add(shop.clone(), "Milk\nBread".into())
            .unwrap();
        let now = Timestamp::now();
        let check = |id: &str, item: &str, checked: bool| {
            json!({"id": id, "at": ago(now, 5).to_string(), "kind": "check",
                   "item": item, "checked": checked})
        };
        let outcomes = apply(
            &samu,
            "adapter",
            json!([
                check("c1", &items[1], true),
                check("c2", &items[0], true),
                check("c3", &items[0], false),
                check("c4", &Id::new().to_string(), true),
            ]),
        );
        use WatchStatus::{Applied, Refused};
        assert_eq!(statuses(&outcomes), [Applied, Applied, Applied, Refused]);
        assert_eq!(
            steps(&task(&samu, &shop)),
            [
                ("Milk", WatchStepKind::Item, false),
                ("Bread", WatchStepKind::Item, true)
            ]
        );
    }

    fn comment(samu: &Samu, owner: &str, created: &str, device: Option<&str>, body: &str) -> Id {
        let mut value = json!({"id": Id::new().to_string(), "created": created,
                               "modified": created, "owner": owner, "body": body});
        if let Some(device) = device {
            value["created_by"] = json!({"device": device, "kind": "human"});
        }
        create(samu, ObjectKind::Comment, value)
    }

    fn set_note(samu: &Samu, task: &str, note: &str) {
        let task = parse_id(task).unwrap();
        samu.queue(|_, stamp| {
            Ok(vec![Change::Set {
                object: task,
                field: "note".into(),
                value: json!(note),
                note: None,
                hlc: stamp(),
            }])
        })
        .unwrap();
    }

    fn read(samu: &Samu, id: &str) -> WatchTask {
        let answer = samu.watch_task(json!({"version": 1, "id": id}).to_string(), true);
        serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{answer}: {e}"))
    }

    #[test]
    fn an_adapter_that_may_read_notes_gets_the_note_and_the_comments() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        let plain = samu.capture("Call the plumber".into(), None).unwrap();
        set_note(&samu, &shop, "  The market closes at **14:00**.\n");
        let old = comment(
            &samu,
            &shop,
            "2026-11-08T08:05:00Z",
            Some("laptop"),
            "Bring a bag.",
        );
        let new = comment(
            &samu,
            &shop,
            "2026-11-09T12:30:00Z",
            None,
            "Out of oat milk.",
        );

        let page = read(&samu, &shop);
        assert_eq!(
            page.note,
            Some(WatchNote {
                text: "The market closes at **14:00**.".into(),
                more: false
            })
        );
        // The newest first; one that names no author says the time alone.
        // The times are those of the account's zone, whichever it is here.
        let time = |at: &str| samu.time_of(at.parse().unwrap()).unwrap();
        let (new_time, old_time) = (time("2026-11-09T12:30:00Z"), time("2026-11-08T08:05:00Z"));
        let lines: Vec<_> = page
            .comments
            .iter()
            .map(|c| (c.id, c.line.as_str(), c.text.as_str(), c.more))
            .collect();
        assert_eq!(
            lines,
            [
                (
                    new,
                    format!("9 Nov {new_time}").as_str(),
                    "Out of oat milk.",
                    false
                ),
                (
                    old,
                    format!("laptop · 8 Nov {old_time}").as_str(),
                    "Bring a bag.",
                    false
                ),
            ]
        );
        let ask = |notes| {
            let request = json!({"version": 1, "id": "inbox"}).to_string();
            let inbox: WatchView = serde_json::from_str(&samu.watch_view(request, notes)).unwrap();
            let of = |id: &str| inbox.rows.iter().find(|r| r.id.to_string() == id).cloned();
            (of(&shop).unwrap().notes, of(&plain).unwrap().notes)
        };
        assert_eq!(
            ask(true),
            (
                Some(WatchNotes {
                    note: true,
                    comments: 2
                }),
                None
            )
        );
        let nothing = read(&samu, &plain);
        assert_eq!((nothing.note, nothing.comments.len()), (None, 0));

        // Without the permission the same task answers neither, and its
        // row says nothing: as if there were none.
        let closed = task(&samu, &shop);
        assert_eq!(closed.title, "Shop for the weekend");
        assert_eq!((closed.note, closed.comments.len()), (None, 0));
        assert_eq!(ask(false), (None, None));
        let text = samu.watch_task(json!({"version": 1, "id": shop}).to_string(), false);
        assert!(!text.contains("market") && !text.contains("oat"), "{text}");

        samu.set_lang("de".into());
        assert_eq!(
            read(&samu, &shop).comments[1].line,
            format!("laptop · 8.11. {old_time}")
        );
    }

    #[test]
    fn a_comment_of_today_says_its_time_alone() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        samu.add_comment(shop.clone(), "On my way.".into()).unwrap();
        let line = read(&samu, &shop).comments[0].line.clone();
        assert_eq!(line.len(), 5, "{line}");
        assert_eq!(line.as_bytes()[2], b':', "{line}");
    }

    #[test]
    fn a_long_note_is_cut_and_only_the_newest_comments_come() {
        let samu = phone();
        let shop = samu.capture("Shop for the weekend".into(), None).unwrap();
        // Cut by characters, not bytes: an umlaut is one.
        set_note(&samu, &shop, &"ä".repeat(NOTE_CHARS + 1));
        for minute in 0..12 {
            let body = if minute == 11 {
                "x".repeat(COMMENT_CHARS + 20)
            } else {
                format!("comment {minute}")
            };
            comment(
                &samu,
                &shop,
                &format!("2026-11-08T08:{minute:02}:00Z"),
                Some("laptop"),
                &body,
            );
        }
        let page = read(&samu, &shop);
        let note = page.note.unwrap();
        assert_eq!((note.text.chars().count(), note.more), (NOTE_CHARS, true));
        assert_eq!(page.comments.len(), COMMENTS);
        let first = &page.comments[0];
        assert_eq!(
            (first.text.chars().count(), first.more),
            (COMMENT_CHARS, true)
        );
        assert_eq!(page.comments[1].text, "comment 10");
        assert_eq!(page.comments[9].text, "comment 2");
        // The row counts them all, not only those that come.
        let inbox: WatchView = serde_json::from_str(
            &samu.watch_view(json!({"version": 1, "id": "inbox"}).to_string(), true),
        )
        .unwrap();
        assert_eq!(
            inbox.rows[0].notes,
            Some(WatchNotes {
                note: true,
                comments: 12
            })
        );
        // Exactly as long as allowed is not cut.
        set_note(&samu, &shop, &"ä".repeat(NOTE_CHARS));
        assert!(!read(&samu, &shop).note.unwrap().more);
        // A note of blanks is no note.
        set_note(&samu, &shop, " \n ");
        assert_eq!(read(&samu, &shop).note, None);
    }

    /// The fixtures of `samu-api` are what an adapter sends: each request
    /// is read, whatever it asks for.
    #[test]
    fn the_fixtures_of_the_requests_are_taken() {
        let samu = phone();
        let fixtures =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samu-api/tests/fixtures");
        let read = |name: &str| std::fs::read_to_string(fixtures.join(name)).unwrap();
        let today: WatchView =
            serde_json::from_str(&samu.watch_view(read("watch_view_request/first.json"), false))
                .unwrap();
        assert_eq!(today.id, "today");
        // The fixture's times are fixed, so the phone's time is too: by
        // the clock its actions are ahead before that day, within the
        // seven days for a week and too old ever after.
        let each = read("watch_apply_request/each.json");
        let at = |now: &str| {
            let response = samu
                .apply_all("adapter", &each, now.parse().unwrap())
                .unwrap_or_else(|(code, reason)| panic!("{code}: {reason}"));
            statuses(&response.outcomes)
        };
        use WatchStatus::{Applied, Duplicate, Refused};
        assert_eq!(at("2026-12-03T08:00:00Z"), [Refused; 7], "ahead");
        // Its tasks, habits and template are not here and no clock runs:
        // only the capture of a text needs nothing.
        assert_eq!(
            at("2026-12-03T11:00:00Z"),
            [
                Refused, Refused, Refused, Refused, Refused, Applied, Refused
            ]
        );
        assert_eq!(
            at("2026-12-04T11:00:00Z"),
            [
                Refused, Refused, Refused, Refused, Refused, Duplicate, Refused
            ]
        );
        assert_eq!(at("2026-12-20T11:00:00Z"), [Refused; 7], "too old");
        // Its task and its items are not here either.
        assert_eq!(
            error(&samu.watch_task(read("watch_task_request/one.json"), true)),
            "unknown_task"
        );
        let check = samu
            .apply_all(
                "adapter",
                &read("watch_apply_request/check.json"),
                "2026-12-05T11:00:00Z".parse().unwrap(),
            )
            .unwrap_or_else(|(code, reason)| panic!("{code}: {reason}"));
        assert_eq!(statuses(&check.outcomes), [Refused, Refused]);
        let none = samu.watch_apply("adapter".into(), read("watch_apply_request/none.json"));
        let response: WatchApplyResponse = serde_json::from_str(&none).unwrap();
        assert!(response.outcomes.is_empty());
    }
}
