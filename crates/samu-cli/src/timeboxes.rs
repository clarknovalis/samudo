// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `samu timebox …` (ADR 0157): fixed rooms in the day, objects of their
//! own, made and changed over `POST /changes`. A box belongs to the
//! account, not to a device.

use anyhow::Result;
use clap::{Subcommand, ValueEnum};
use samu_api::{Change, Id, ObjectKind, Timebox, TimeboxOccurrence};
use samu_core::query;
use serde_json::{Value, json};

use crate::client::Client;
use crate::config::Config;
use crate::output::{Format, emit};
use crate::perspectives::split_search;
use crate::scopes::{Color, Snapshot, by_name, one, parse_window, snapshot, window_text};
use crate::{placeholder, short, signed_in, write};

#[derive(Debug, Subcommand)]
pub(crate) enum TimeboxCommand {
    /// Every timebox: its windows, its search and whether it hides its
    /// tasks outside its times.
    List,
    /// Make a timebox. The words are its search, as the search field reads
    /// them: `@vibecoding`, `#Garden is:waiting`.
    Add {
        title: String,
        /// When it is open, like `mo-fr 17:00-19:00` or `sa 22:00-02:00`
        /// (ends the next day), in the account's zone; may be given more
        /// than once.
        #[arg(long = "window")]
        windows: Vec<String>,
        #[arg(long, value_enum)]
        color: Option<Color>,
        /// Leave its tasks out of the lists while it is closed (ADR 0157 §4).
        #[arg(long)]
        hide: bool,
        #[arg(allow_hyphen_values = true)]
        words: Vec<String>,
    },
    /// Change a timebox; what is not named stays.
    Set {
        timebox: String,
        #[arg(long)]
        title: Option<String>,
        /// The windows, all of them; may be given more than once.
        #[arg(long = "window", conflicts_with = "no_windows")]
        windows: Vec<String>,
        /// No windows: the box is never open.
        #[arg(long)]
        no_windows: bool,
        #[arg(long, value_enum, conflicts_with = "no_color")]
        color: Option<Color>,
        #[arg(long)]
        no_color: bool,
        /// Whether its tasks are left out of the lists while it is closed.
        #[arg(long, value_enum)]
        hide: Option<Switch>,
        /// The search, all of it, as one argument: `--search "@vibecoding"`.
        /// A box with an empty one holds no task.
        #[arg(long, allow_hyphen_values = true)]
        search: Option<String>,
    },
    /// Delete a timebox.
    Delete { timebox: String },
    /// When the timeboxes are open (GET /timeboxes/occurrences), each with
    /// its start and end as instants.
    Occurrences {
        /// The first day (YYYY-MM-DD); today by default.
        #[arg(long)]
        from: Option<String>,
        /// The last day, included; `--from` by default.
        #[arg(long)]
        to: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Switch {
    On,
    Off,
}

/// A timebox by title (any case) or the start or end of its id.
fn find<'a>(timeboxes: &'a [Timebox], name: &str) -> Result<&'a Timebox> {
    let found: Vec<(&Timebox, Id)> = by_name(timeboxes, name, |t| (t.title.as_str(), t.id))
        .into_iter()
        .map(|t| (t, t.id))
        .collect();
    one(name, "timebox", &found)
}

/// A timebox's id by title or the start or end of its id, for `samu list
/// --timebox`.
pub(crate) fn named(client: &Client, name: &str) -> Result<Id> {
    Ok(find(&snapshot(client)?.timeboxes, name)?.id)
}

/// A word on stderr when a clock starts on a task of a timebox that is
/// closed (ADR 0157 §5): when the box opens next, within a week. It does
/// not block; a failure to ask says nothing.
pub(crate) fn note_on_clock_in(client: &Client, task: Id) {
    let Ok(snapshot) = snapshot(client) else {
        return;
    };
    if snapshot.timeboxes.is_empty() {
        return;
    }
    let now = jiff::Timestamp::now();
    let zone = jiff::tz::TimeZone::system();
    let today = now.to_zoned(zone.clone()).date();
    let Ok(last) = today.checked_add(jiff::Span::new().days(7)) else {
        return;
    };
    let Ok(answer) = client.call(
        "GET",
        &format!(
            "/timeboxes/occurrences?from={}&to={last}",
            today.yesterday().unwrap_or(today)
        ),
        None,
    ) else {
        return;
    };
    let Some(found) = answer
        .json()
        .ok()
        .and_then(|v| serde_json::from_value::<Vec<TimeboxOccurrence>>(v).ok())
    else {
        return;
    };
    let mut next: Option<(&Timebox, jiff::Timestamp)> = None;
    for timebox in &snapshot.timeboxes {
        let path = format!("/available?bare=true&timebox={}", timebox.id);
        let holds = client
            .call("GET", &path, None)
            .and_then(|a| a.json())
            .ok()
            .and_then(|v| v.as_array().cloned())
            .is_some_and(|rows| rows.iter().any(|r| r["id"] == json!(task)));
        if !holds {
            continue;
        }
        let mine = found.iter().filter(|o| o.timebox == timebox.id);
        if mine.clone().any(|o| o.start <= now && now < o.end) {
            return;
        }
        if let Some(start) = mine.map(|o| o.start).filter(|s| *s > now).min()
            && next.is_none_or(|(_, n)| start < n)
        {
            next = Some((timebox, start));
        }
    }
    if let Some((timebox, start)) = next {
        let at = start.to_zoned(zone);
        let when = if at.date() == today {
            at.strftime("%H:%M").to_string()
        } else {
            at.strftime("%a %H:%M").to_string()
        };
        eprintln!("{} is from {when}", timebox.title);
    }
}

/// Its search as the words that make it, `oder` between groups.
fn search_words(snapshot: &Snapshot, timebox: &Timebox) -> String {
    let mut words = vec![query::words(&timebox.chips, &snapshot.core())];
    if !timebox.text.is_empty() {
        words.push(timebox.text.clone());
    }
    words.retain(|w| !w.is_empty());
    words.join(" ")
}

fn windows_of(texts: &[String]) -> Result<Vec<samu_api::ScopeWindow>> {
    texts.iter().map(|t| parse_window(t)).collect()
}

fn set(object: Id, field: &str, value: Value) -> Change {
    Change::Set {
        object,
        field: field.into(),
        value,
        note: None,
        hlc: placeholder(),
    }
}

fn record(snapshot: &Snapshot, timebox: &Timebox) -> Value {
    let windows: Vec<String> = timebox.windows.iter().map(window_text).collect();
    json!({
        "id": timebox.id,
        "short": short(&timebox.id),
        "title": timebox.title,
        "windows": windows.join("; "),
        "search": search_words(snapshot, timebox),
        "color": timebox.color,
        "hide": if timebox.hide_outside { "hide" } else { "" },
        "object": timebox,
    })
}

pub(crate) fn run(config: &Config, format: Format, command: TimeboxCommand) -> Result<()> {
    let client: Client = signed_in(config)?;
    match command {
        TimeboxCommand::List => {
            let snapshot = snapshot(&client)?;
            let records: Vec<Value> = snapshot
                .timeboxes
                .iter()
                .map(|t| record(&snapshot, t))
                .collect();
            emit(
                format,
                &records,
                &["short", "title", "windows", "search", "hide", "color"],
            )?;
        }
        TimeboxCommand::Add {
            title,
            windows,
            color,
            hide,
            words,
        } => {
            let snapshot = snapshot(&client)?;
            let windows = windows_of(&windows)?;
            let (chips, text) = split_search(&snapshot, &words)?;
            let id = Id::new();
            let now = jiff::Timestamp::now().to_string();
            let value = json!({
                "id": id,
                "created": now,
                "modified": now,
                "title": title,
                "color": color.map(Color::wire),
                "windows": windows,
                "text": text,
                "chips": chips,
                "hide_outside": hide,
                "position": snapshot.timeboxes.len(),
            });
            write(
                &client,
                &[Change::Create {
                    object: id,
                    kind: ObjectKind::Timebox,
                    value,
                    hlc: placeholder(),
                }],
            )?;
            emit(format, &[json!({"id": id, "short": short(&id)})], &["id"])?;
        }
        TimeboxCommand::Set {
            timebox,
            title,
            windows,
            no_windows,
            color,
            no_color,
            hide,
            search,
        } => {
            let snapshot = snapshot(&client)?;
            let id = find(&snapshot.timeboxes, &timebox)?.id;
            let mut changes = Vec::new();
            if let Some(title) = title {
                changes.push(set(id, "title", json!(title)));
            }
            if no_windows {
                changes.push(set(id, "windows", Value::Null));
            } else if !windows.is_empty() {
                changes.push(set(id, "windows", json!(windows_of(&windows)?)));
            }
            if no_color {
                changes.push(set(id, "color", Value::Null));
            } else if let Some(color) = color {
                changes.push(set(id, "color", json!(color.wire())));
            }
            if let Some(hide) = hide {
                changes.push(set(id, "hide_outside", json!(hide == Switch::On)));
            }
            if let Some(search) = search {
                let (chips, text) = split_search(&snapshot, &[search])?;
                changes.push(set(id, "chips", json!(chips)));
                changes.push(set(id, "text", json!(text)));
            }
            if changes.is_empty() {
                anyhow::bail!("nothing to change; see samu timebox set --help");
            }
            write(&client, &changes)?;
        }
        TimeboxCommand::Occurrences { from, to } => {
            let mut query = Vec::new();
            for (name, value) in [("from", &from), ("to", &to)] {
                if let Some(value) = value {
                    let day: jiff::civil::Date = value
                        .parse()
                        .map_err(|e| anyhow::anyhow!("--{name} {value:?} is not a day: {e}"))?;
                    query.push(format!("{name}={day}"));
                }
            }
            let path = format!("/timeboxes/occurrences?{}", query.join("&"));
            let found: Vec<TimeboxOccurrence> =
                serde_json::from_value(client.call("GET", &path, None)?.json()?)?;
            let snapshot = snapshot(&client)?;
            let records: Vec<Value> = found
                .iter()
                .map(|o| {
                    let title = snapshot
                        .timeboxes
                        .iter()
                        .find(|t| t.id == o.timebox)
                        .map_or_else(|| short(&o.timebox), |t| t.title.clone());
                    json!({
                        "timebox": o.timebox,
                        "title": title,
                        "start": o.start,
                        "end": o.end,
                    })
                })
                .collect();
            emit(format, &records, &["start", "end", "title"])?;
        }
        TimeboxCommand::Delete { timebox } => {
            let snapshot = snapshot(&client)?;
            let id = find(&snapshot.timeboxes, &timebox)?.id;
            write(
                &client,
                &[Change::Delete {
                    object: id,
                    hlc: placeholder(),
                }],
            )?;
        }
    }
    Ok(())
}
