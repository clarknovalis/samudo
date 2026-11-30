// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `samu perspective` (ADR 0090): saved views of the search, made and
//! changed over `/changes` like a scope. `samu list --perspective name`
//! shows what one holds, computed by samu-core on the server.

use anyhow::{Result, bail};
use clap::Subcommand;
use samu_api::{
    BlockQuery, Change, Id, ObjectKind, Perspective, PerspectiveArrange, PerspectiveBlock,
    PerspectiveFilter, PerspectiveGroup, PerspectiveMatrix, PerspectiveSort, PerspectiveTable,
    PerspectiveView, Priority, ScopeChip, ScopeChipKind,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::client::Client;
use crate::config::Config;
use crate::output::{Format, emit};
use crate::scopes::{Snapshot, parse_chips, refused, snapshot};
use crate::{placeholder, short, signed_in, write};
use samu_client::Error as Failure;
use samu_core::query::{self, ParseError};

#[derive(Debug, Subcommand)]
pub(crate) enum PerspectiveCommand {
    /// Every perspective with its search, filter and arrangement.
    List,
    /// Make a perspective from words of the search language, like
    /// `@Büro ~<15m angebot`: chips become chips, other words free text.
    /// A negated chip like `-@Warten` goes after `--`.
    Add {
        name: String,
        /// The search; several words are joined.
        words: Vec<String>,
        /// One emoji for the sidebar.
        #[arg(long)]
        icon: Option<String>,
        /// available, remaining or all.
        #[arg(long)]
        filter: Option<String>,
        /// project, folder, tag, state, priority, date, quadrant or none.
        #[arg(long)]
        group: Option<String>,
        /// position, due, planned, defer, title, created, modified,
        /// estimate or priority.
        #[arg(long)]
        sort: Option<String>,
        /// Show it as a board.
        #[arg(long, conflicts_with_all = ["table", "matrix"])]
        board: bool,
        /// Show it as an Eisenhower matrix (ADR 0149); its settings with
        /// `samu perspective matrix`.
        #[arg(long, conflicts_with = "table")]
        matrix: bool,
        /// Show it as a table (ADR 0115).
        #[arg(long)]
        table: bool,
        /// The table's columns, like `state,due,worked,prop:jira`; the
        /// default ones without.
        #[arg(long, requires = "table")]
        columns: Option<String>,
        /// Make a block perspective (ADR 0116) of these blocks, as in
        /// `samu perspective blocks`.
        #[arg(
            long,
            num_args = 1..,
            conflicts_with_all = ["words", "filter", "group", "sort", "board", "table", "matrix"]
        )]
        blocks: Vec<String>,
    },
    /// Set the blocks of a block perspective (ADR 0116, ADR 0143, ADR
    /// 0146), one argument per block: a fixed view as `:inbox`, `:today`
    /// or `:flagged`; the note of a project or task as `:note #Project` or
    /// `:note <id>`; a plain perspective's name; any other text a search of
    /// the block's own, like `"@Büro ~<15m"`. ` | Heading` after it gives
    /// a heading of its own, like `"Büro | Kurz im Büro"`; `Büro=Kurz im
    /// Büro` still works for a name or a view. Without blocks it prints
    /// them.
    Blocks {
        name: String,
        #[arg(conflicts_with = "clear")]
        blocks: Vec<String>,
        /// No blocks: a plain perspective again.
        #[arg(long)]
        clear: bool,
    },
    /// on: a task several blocks show stands only in the first; off: in
    /// every one, as in org.
    Dedupe { name: String, value: String },
    /// Turn the n-th block (1 the first), a reference to a perspective,
    /// into a search of the block's own, a copy of that perspective's;
    /// its heading stays (ADR 0143 §4).
    Detach { name: String, block: usize },
    /// Make the n-th block's own search a new plain perspective called
    /// `title`, and the block a reference to it; its heading stays
    /// (ADR 0143 §4).
    Extract {
        name: String,
        block: usize,
        title: String,
    },
    /// Replace a perspective's search: chips and free text together, as
    /// in `add`; without words it prints them.
    Search {
        name: String,
        #[arg(allow_hyphen_values = true, conflicts_with = "clear")]
        words: Vec<String>,
        /// No chips and no free text: everything in the scope.
        #[arg(long)]
        clear: bool,
    },
    /// Replace only the chips; a word that is no chip is refused.
    Chips {
        name: String,
        #[arg(allow_hyphen_values = true, required_unless_present = "clear")]
        words: Vec<String>,
        #[arg(long, conflicts_with = "words")]
        clear: bool,
    },
    /// Replace only the free text.
    Text {
        name: String,
        #[arg(allow_hyphen_values = true, required_unless_present = "clear")]
        words: Vec<String>,
        #[arg(long, conflicts_with = "words")]
        clear: bool,
    },
    /// available, remaining or all.
    Filter { name: String, filter: String },
    /// Group and sort; `--clear` goes back to project and own order.
    Arrange {
        name: String,
        #[arg(long, required_unless_present = "clear")]
        group: Option<String>,
        #[arg(long)]
        sort: Option<String>,
        /// Sort downward.
        #[arg(long)]
        desc: bool,
        /// A second key for what the first leaves equal.
        #[arg(long)]
        then: Option<String>,
        #[arg(long)]
        then_desc: bool,
        #[arg(long, conflicts_with_all = ["group", "sort", "desc", "then", "then_desc"])]
        clear: bool,
    },
    /// list, board, table or matrix; `--columns` sets the table's columns, which
    /// stay while it shows a list or board. Without a value the default
    /// ones.
    View {
        name: String,
        view: String,
        #[arg(long, num_args = 0..=1, default_missing_value = "")]
        columns: Option<String>,
    },
    /// The matrix settings a perspective holds of its own (ADR 0149 §9);
    /// what it does not hold is the account's (`samu settings`). Without
    /// options it prints them. An option changes that one and leaves the
    /// others; the value `account` takes it off again.
    Matrix {
        name: String,
        /// A or B: from which priority on a task is important.
        #[arg(long, conflicts_with = "clear")]
        important: Option<String>,
        /// The tag that makes a task urgent, it or one below it, by name,
        /// path or id.
        #[arg(long, conflicts_with = "clear")]
        urgent_tag: Option<String>,
        /// on or off: a flagged task is urgent.
        #[arg(long, conflicts_with = "clear")]
        flag: Option<String>,
        /// None of its own: the account's settings.
        #[arg(long)]
        clear: bool,
    },
    /// Give a perspective another name.
    Rename { name: String, title: String },
    /// Give a perspective an emoji, or take it off with `--none`.
    Icon {
        name: String,
        #[arg(required_unless_present = "none")]
        icon: Option<String>,
        #[arg(long, conflicts_with = "icon")]
        none: bool,
    },
    /// Move a perspective to a place in the sidebar, 1 the first.
    Move { name: String, place: usize },
    /// Delete a perspective; nothing it showed changes.
    Delete { name: String },
}

/// A perspective by its name (any case) or the start or end of its id.
pub(crate) fn find<'a>(perspectives: &'a [Perspective], name: &str) -> Result<&'a Perspective> {
    let lower = name.to_lowercase();
    if let Some(p) = perspectives
        .iter()
        .find(|p| p.title.to_lowercase() == lower)
    {
        return Ok(p);
    }
    let by_id: Vec<&Perspective> = perspectives
        .iter()
        .filter(|p| crate::id_matches(&p.id, &lower))
        .collect();
    match by_id.as_slice() {
        [one] => Ok(one),
        [] => Err(Failure::NotFound(format!("no perspective {name:?}")).into()),
        _ => bail!("{name:?} names several perspectives; take more of the id"),
    }
}

/// The perspective `name` names, for `samu list --perspective`.
pub(crate) fn resolve(client: &Client, name: &str) -> Result<Perspective> {
    let snapshot = snapshot(client)?;
    Ok(find(&snapshot.perspectives, name)?.clone())
}

/// A word the server knows for one of the enums, never a newer one.
fn word<T: DeserializeOwned + serde::Serialize>(text: &str, what: &str, known: &str) -> Result<T> {
    let parsed: Option<T> = serde_json::from_value(json!(text.to_lowercase())).ok();
    // `Unknown` is what serde makes of any other word: compare by name.
    match parsed {
        Some(value) if serde_json::to_value(&value)? == json!(text.to_lowercase()) => Ok(value),
        _ => bail!("{text:?} is no {what}: {known}"),
    }
}

const FILTERS: &str = "available, remaining or all";
const GROUPS: &str = "project, folder, tag, state, priority, date, quadrant or none";
const SORTS: &str = "position, due, planned, defer, title, created, modified, estimate or priority";
const VIEWS: &str = "list, board, table or matrix";

/// `A` or `B`, where "important" starts in a matrix (ADR 0149 §2).
pub(crate) fn threshold_of(text: &str) -> Result<Priority> {
    match text.to_uppercase().as_str() {
        "A" => Ok(Priority::A),
        "B" => Ok(Priority::B),
        _ => bail!("{text:?}: important starts at A or B"),
    }
}

/// A perspective's own matrix settings in words, empty where the
/// account's hold.
fn matrix_record(snapshot: &Snapshot, p: &Perspective) -> Value {
    let own = p.matrix.clone().unwrap_or_default();
    json!({
        "id": p.id,
        "important": own.important.map(|i| name_of(&i)).unwrap_or_default(),
        "urgent_tag": own
            .urgent_tag
            .map(|t| crate::tags::tag_path(&snapshot.tags, t))
            .unwrap_or_default(),
        "flag": own.flag.map(|f| if f { "on" } else { "off" }).unwrap_or_default(),
        "matrix": p.matrix,
    })
}

fn filter_of(text: &str) -> Result<PerspectiveFilter> {
    word(text, "filter", FILTERS)
}

fn group_of(text: &str) -> Result<PerspectiveGroup> {
    word(text, "grouping", GROUPS)
}

fn sort_of(text: &str) -> Result<PerspectiveSort> {
    word(text, "sorting", SORTS)
}

/// Words as chips and free text, names resolved to ids: a word samu-core
/// takes for no chip at all stays text, a chip that does not hold (an
/// unknown tag, a wrong value) is refused.
pub(crate) fn split_search(
    snapshot: &Snapshot,
    words: &[String],
) -> Result<(Vec<ScopeChip>, String)> {
    let mut groups = query::Groups::default();
    let mut text = Vec::new();
    for word in words.iter().flat_map(|w| query::split_marked(w)) {
        if !word.quoted && query::is_or(&word.text) {
            groups.or();
            continue;
        }
        match query::parse_chip(&word.text, &snapshot.core()) {
            Err(ParseError::Free(_)) => text.push(word.text),
            Err(e) => return Err(refused(&word.text, e)),
            Ok(chip) => groups.push(chip),
        }
    }
    Ok((groups.into_chips(), query::join_free(&text)))
}

/// A block as a line of `samu perspective blocks` (ADR 0143 §3): the
/// view, the perspective's name, the search or `:note` with a project as
/// the search writes it or a task's short id (ADR 0146 §4), then
/// ` | Heading`.
fn block_word(snapshot: &Snapshot, block: &PerspectiveBlock) -> String {
    if let Some(id) = block.note {
        let target = if snapshot.projects.iter().any(|p| p.id == id) {
            let chip = ScopeChip {
                kind: ScopeChipKind::Project,
                value: id.to_string(),
                not: false,
                group: 0,
            };
            query::words(&[chip], &snapshot.core())
        } else {
            short(&id)
        };
        let name = format!(":note {target}");
        return match &block.title {
            Some(title) => format!("{name} | {title}"),
            None => name,
        };
    }
    let name = match (&block.perspective, &block.view, &block.query) {
        (Some(id), None, None) => snapshot
            .perspectives
            .iter()
            .find(|p| p.id == *id)
            .map_or_else(|| short(id), |p| p.title.clone()),
        (None, Some(view), None) => format!(":{view}"),
        (None, None, Some(query)) => query_words(snapshot, query),
        _ => "?".into(),
    };
    match &block.title {
        Some(title) => format!("{name} | {title}"),
        None => name,
    }
}

/// A block's own search as the words that make it, as the search field
/// reads it.
fn query_words(snapshot: &Snapshot, query: &BlockQuery) -> String {
    let mut words = vec![query::words(&query.chips, &snapshot.core())];
    if !query.text.is_empty() {
        words.push(query.text.clone());
    }
    words.retain(|w| !w.is_empty());
    words.join(" ")
}

/// A block perspective's blocks as words, comma-separated; empty for a
/// plain one.
fn blocks_words(snapshot: &Snapshot, p: &Perspective) -> String {
    p.blocks
        .iter()
        .map(|b| block_word(snapshot, b))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The perspective a line names by its title, any case, quotes allowed
/// (ADR 0143 §3). Only the title: a search word is never taken for the
/// end of an id.
fn named<'a>(perspectives: &'a [Perspective], line: &str) -> Option<&'a Perspective> {
    let line = line.trim();
    let line = line
        .strip_prefix('"')
        .and_then(|l| l.strip_suffix('"'))
        .unwrap_or(line)
        .to_lowercase();
    perspectives.iter().find(|p| p.title.to_lowercase() == line)
}

/// Blocks from lines (ADR 0116 §7, ADR 0143 §3, §6). `of` is the
/// perspective that gets them, which is no block of itself.
fn parse_blocks(
    snapshot: &Snapshot,
    of: Option<Id>,
    lines: &[String],
) -> Result<Vec<PerspectiveBlock>> {
    lines
        .iter()
        .map(|line| parse_block(snapshot, of, line))
        .collect()
}

/// One block from one line: `:view`, `:note` with a project or task
/// (ADR 0146 §4), a plain perspective's name, or a search of its own;
/// ` | Heading` or, after a name or view, `=Heading`.
fn parse_block(snapshot: &Snapshot, of: Option<Id>, line: &str) -> Result<PerspectiveBlock> {
    let heading = |title: &str| -> Result<String> {
        let title = title.trim();
        if title.is_empty() {
            bail!("{line:?}: a heading is not blank");
        }
        Ok(title.to_owned())
    };
    let (body, title) = match line.rsplit_once(" | ") {
        Some((body, title)) => (body.trim(), Some(heading(title)?)),
        None => match line.trim_end().strip_suffix(" |") {
            Some(_) => bail!("{line:?}: a heading is not blank"),
            None => match line.split_once('=') {
                Some((name, title))
                    if name.trim().starts_with(':')
                        || named(&snapshot.perspectives, name).is_some() =>
                {
                    (name.trim(), Some(heading(title)?))
                }
                _ => (line.trim(), None),
            },
        },
    };
    if let Some(target) = body
        .strip_prefix(":note")
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        return Ok(PerspectiveBlock {
            note: Some(note_target(snapshot, target.trim())?),
            title,
            ..PerspectiveBlock::default()
        });
    }
    if let Some(view) = body.strip_prefix(':') {
        if !samu_core::blocks::known_view(view) {
            bail!(
                "{view:?} is no view a block shows: {}",
                samu_core::blocks::VIEWS.join(", ")
            );
        }
        return Ok(PerspectiveBlock {
            view: Some(view.to_owned()),
            title,
            ..PerspectiveBlock::default()
        });
    }
    if let Some(found) = named(&snapshot.perspectives, body) {
        if Some(found.id) == of {
            bail!("a perspective is no block of itself");
        }
        if !found.blocks.is_empty() {
            bail!("{:?} has blocks itself and is no block", found.title);
        }
        return Ok(PerspectiveBlock {
            perspective: Some(found.id),
            title,
            ..PerspectiveBlock::default()
        });
    }
    let (chips, text) = split_search(snapshot, &[body.to_owned()])?;
    Ok(PerspectiveBlock {
        query: Some(BlockQuery {
            text,
            chips,
            ..BlockQuery::default()
        }),
        title,
        ..PerspectiveBlock::default()
    })
}

/// The project or task a note block shows (ADR 0146 §4): `#Project` as
/// the search writes it, or a full id, a `samu:` URI, or the start or end
/// of the id of a project or task.
fn note_target(snapshot: &Snapshot, target: &str) -> Result<Id> {
    if target.is_empty() {
        bail!(":note names no project or task: `:note #Project` or `:note <id>`");
    }
    if target.starts_with('#') {
        let [word] = query::split_marked(target).try_into().map_err(|_| {
            anyhow::anyhow!("{target:?}: one project, its name in quotes when it has spaces")
        })?;
        return match query::parse_chip(&word.text, &snapshot.core()) {
            Ok(chip) if chip.kind == ScopeChipKind::Project && !chip.not => chip
                .value
                .parse::<Id>()
                .map_err(|_| anyhow::anyhow!("{target:?} names no project")),
            Ok(_) => bail!("{target:?} names no project"),
            Err(e) => Err(refused(target, e)),
        };
    }
    let wanted = target.to_ascii_lowercase();
    let exact = target.parse::<Id>().ok().or_else(|| Id::from_uri(target));
    let found: Vec<Id> = snapshot
        .projects
        .iter()
        .map(|p| p.id)
        .chain(snapshot.tasks.iter().copied())
        .filter(|id| exact.map_or_else(|| crate::id_matches(id, &wanted), |e| *id == e))
        .collect();
    match found.as_slice() {
        [id] => Ok(*id),
        [] => Err(Failure::NotFound(format!("no project or task {target:?}")).into()),
        many => bail!(
            "{target:?} names {} projects and tasks: {}",
            many.len(),
            many.iter().map(short).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// The n-th block of a block perspective, 1 the first.
fn nth(p: &Perspective, n: usize) -> Result<usize> {
    if n == 0 || n > p.blocks.len() {
        bail!(
            "{:?} has {} blocks; {n} is none of them",
            p.title,
            p.blocks.len()
        );
    }
    Ok(n - 1)
}

/// A plain perspective, for the commands that change what only a plain
/// one has (ADR 0116 §7).
fn plain<'a>(perspectives: &'a [Perspective], name: &str) -> Result<&'a Perspective> {
    let found = find(perspectives, name)?;
    if !found.blocks.is_empty() {
        bail!(
            "{:?} is a block perspective: change its blocks with `samu perspective blocks`",
            found.title
        );
    }
    Ok(found)
}

/// A perspective's search as the words that make it, `oder` between
/// groups (ADR 0121 §3).
fn search_words(snapshot: &Snapshot, p: &Perspective) -> String {
    let mut words = vec![query::words(&p.chips, &snapshot.core())];
    if !p.text.is_empty() {
        words.push(p.text.clone());
    }
    words.retain(|w| !w.is_empty());
    words.join(" ")
}

fn name_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The columns of a table perspective, comma-separated; empty for the
/// others.
fn columns_words(p: &Perspective) -> String {
    if p.view != PerspectiveView::Table {
        return String::new();
    }
    crate::table::or_default(
        p.table
            .as_ref()
            .map(|t| t.columns.clone())
            .unwrap_or_default(),
    )
    .join(",")
}

fn arrange_words(arrange: Option<&PerspectiveArrange>) -> String {
    let a = arrange.cloned().unwrap_or_default();
    let arrow = |desc: bool| if desc { "↓" } else { "↑" };
    let mut text = format!(
        "{} · {} {}",
        name_of(&a.group),
        name_of(&a.sort),
        arrow(a.desc)
    );
    if let Some(then) = a.then {
        text.push_str(&format!(", {} {}", name_of(&then), arrow(a.then_desc)));
    }
    text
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

pub(crate) fn run(config: &Config, format: Format, command: PerspectiveCommand) -> Result<()> {
    let client = signed_in(config)?;
    let snapshot = snapshot(&client)?;
    let all = &snapshot.perspectives;
    match command {
        PerspectiveCommand::List => {
            let records: Vec<Value> = all
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id,
                        "short": short(&p.id),
                        "icon": p.icon,
                        "title": p.title,
                        "search": search_words(&snapshot, p),
                        "filter": name_of(&p.filter),
                        "arrange": arrange_words(p.arrange.as_ref()),
                        "view": name_of(&p.view),
                        "columns": columns_words(p),
                        "blocks": blocks_words(&snapshot, p),
                        "perspective": p,
                    })
                })
                .collect();
            emit(
                format,
                &records,
                &[
                    "short", "icon", "title", "search", "filter", "arrange", "view", "columns",
                    "blocks",
                ],
            )?;
        }
        PerspectiveCommand::Add {
            name,
            words,
            icon,
            filter,
            group,
            sort,
            board,
            matrix,
            table,
            columns,
            blocks,
        } => {
            let columns = columns.as_deref().map(crate::table::parse).transpose()?;
            let blocks = parse_blocks(&snapshot, None, &blocks)?;
            if all
                .iter()
                .any(|p| p.title.to_lowercase() == name.to_lowercase())
            {
                bail!("there is a perspective {name:?} already");
            }
            let (chips, text) = split_search(&snapshot, &words)?;
            let arrange = if group.is_some() || sort.is_some() {
                Some(PerspectiveArrange {
                    group: group
                        .as_deref()
                        .map(group_of)
                        .transpose()?
                        .unwrap_or_default(),
                    sort: sort
                        .as_deref()
                        .map(sort_of)
                        .transpose()?
                        .unwrap_or_default(),
                    ..PerspectiveArrange::default()
                })
            } else {
                None
            };
            let position = all.iter().map(|p| p.position + 1).max().unwrap_or(0);
            let now = jiff::Timestamp::now();
            let perspective = Perspective {
                id: Id::new(),
                created: now,
                modified: now,
                title: name,
                icon,
                text,
                chips,
                filter: filter
                    .as_deref()
                    .map(filter_of)
                    .transpose()?
                    .unwrap_or_default(),
                arrange,
                view: if board {
                    PerspectiveView::Board
                } else if table {
                    PerspectiveView::Table
                } else if matrix {
                    PerspectiveView::Matrix
                } else {
                    PerspectiveView::List
                },
                board: None,
                table: columns.map(|columns| PerspectiveTable { columns }),
                matrix: None,
                blocks,
                dedupe: true,
                position,
            };
            write(
                &client,
                &[Change::Create {
                    object: perspective.id,
                    kind: ObjectKind::Perspective,
                    value: serde_json::to_value(&perspective)?,
                    hlc: placeholder(),
                }],
            )?;
            emit(
                format,
                &[json!({"id": perspective.id, "title": perspective.title})],
                &["id"],
            )?;
        }
        PerspectiveCommand::Search { name, words, clear } => {
            let found = plain(all, &name)?;
            if !clear && words.is_empty() {
                emit(
                    format,
                    &[json!({
                        "id": found.id,
                        "search": search_words(&snapshot, found),
                        "chips": found.chips,
                        "text": found.text,
                    })],
                    &["search"],
                )?;
                return Ok(());
            }
            let (chips, text) = split_search(&snapshot, &words)?;
            write(
                &client,
                &[
                    set(found.id, "chips", serde_json::to_value(&chips)?),
                    set(found.id, "text", json!(text)),
                ],
            )?;
        }
        PerspectiveCommand::Chips { name, words, clear } => {
            let found = plain(all, &name)?;
            let chips = if clear {
                Vec::new()
            } else {
                parse_chips(&snapshot, &words)?
            };
            write(
                &client,
                &[set(found.id, "chips", serde_json::to_value(&chips)?)],
            )?;
        }
        PerspectiveCommand::Text { name, words, clear } => {
            let found = plain(all, &name)?;
            let text = if clear {
                String::new()
            } else {
                words.join(" ")
            };
            write(&client, &[set(found.id, "text", json!(text))])?;
        }
        PerspectiveCommand::Filter { name, filter } => {
            let found = plain(all, &name)?;
            let filter = filter_of(&filter)?;
            write(
                &client,
                &[set(found.id, "filter", serde_json::to_value(filter)?)],
            )?;
        }
        PerspectiveCommand::Arrange {
            name,
            group,
            sort,
            desc,
            then,
            then_desc,
            clear,
        } => {
            let found = plain(all, &name)?;
            let value = if clear {
                Value::Null
            } else {
                let sort = sort
                    .as_deref()
                    .map(sort_of)
                    .transpose()?
                    .unwrap_or_default();
                let then = then.as_deref().map(sort_of).transpose()?;
                serde_json::to_value(PerspectiveArrange {
                    group: group
                        .as_deref()
                        .map(group_of)
                        .transpose()?
                        .unwrap_or_default(),
                    sort,
                    desc,
                    // Ordnung is unique; a key twice says nothing (ADR 0064 §2).
                    then: then.filter(|t| sort != PerspectiveSort::Position && *t != sort),
                    then_desc,
                })?
            };
            write(&client, &[set(found.id, "arrange", value)])?;
        }
        PerspectiveCommand::View {
            name,
            view,
            columns,
        } => {
            let found = plain(all, &name)?;
            let view: PerspectiveView = word(&view, "presentation", VIEWS)?;
            let mut changes = vec![set(found.id, "view", serde_json::to_value(view)?)];
            if let Some(columns) = columns {
                let columns = crate::table::parse(&columns)?;
                changes.push(set(
                    found.id,
                    "table",
                    serde_json::to_value(PerspectiveTable { columns })?,
                ));
            }
            write(&client, &changes)?;
        }
        PerspectiveCommand::Matrix {
            name,
            important,
            urgent_tag,
            flag,
            clear,
        } => {
            let found = plain(all, &name)?;
            if !clear && important.is_none() && urgent_tag.is_none() && flag.is_none() {
                emit(
                    format,
                    &[matrix_record(&snapshot, found)],
                    &["important", "urgent_tag", "flag"],
                )?;
                return Ok(());
            }
            let mut own = if clear {
                PerspectiveMatrix::default()
            } else {
                found.matrix.clone().unwrap_or_default()
            };
            let account = |text: &str| text.eq_ignore_ascii_case("account");
            if let Some(text) = important {
                own.important = if account(&text) {
                    None
                } else {
                    Some(threshold_of(&text)?)
                };
            }
            if let Some(text) = urgent_tag {
                own.urgent_tag = if account(&text) {
                    None
                } else {
                    Some(crate::tags::find_tag(&snapshot.tags, &text)?.id)
                };
            }
            if let Some(text) = flag {
                own.flag = if account(&text) {
                    None
                } else {
                    Some(crate::forecast::on_off(&text)?)
                };
            }
            // With nothing of its own left, the field goes.
            let value = if own == PerspectiveMatrix::default() {
                Value::Null
            } else {
                serde_json::to_value(&own)?
            };
            write(&client, &[set(found.id, "matrix", value)])?;
        }
        PerspectiveCommand::Blocks {
            name,
            blocks,
            clear,
        } => {
            let found = find(all, &name)?;
            if !clear && blocks.is_empty() {
                let records: Vec<Value> = found
                    .blocks
                    .iter()
                    .map(|b| json!({"block": block_word(&snapshot, b), "value": b}))
                    .collect();
                emit(format, &records, &["block"])?;
                return Ok(());
            }
            if !clear
                && all
                    .iter()
                    .any(|p| p.blocks.iter().any(|b| b.perspective == Some(found.id)))
            {
                bail!(
                    "{:?} is a block of another perspective and gets no blocks",
                    found.title
                );
            }
            let blocks = parse_blocks(&snapshot, Some(found.id), &blocks)?;
            write(
                &client,
                &[set(found.id, "blocks", serde_json::to_value(&blocks)?)],
            )?;
        }
        PerspectiveCommand::Dedupe { name, value } => {
            let found = find(all, &name)?;
            let dedupe = match value.to_lowercase().as_str() {
                "on" | "true" | "yes" => true,
                "off" | "false" | "no" => false,
                _ => bail!("{value:?} is neither on nor off"),
            };
            write(&client, &[set(found.id, "dedupe", json!(dedupe))])?;
        }
        PerspectiveCommand::Detach { name, block } => {
            let found = find(all, &name)?;
            let i = nth(found, block)?;
            let mut blocks = found.blocks.clone();
            let Some(target) = blocks[i]
                .perspective
                .and_then(|id| all.iter().find(|p| p.id == id))
            else {
                bail!(
                    "block {block} of {:?} points at no perspective",
                    found.title
                );
            };
            let title = blocks[i].title.clone().unwrap_or(target.title.clone());
            blocks[i] = PerspectiveBlock {
                query: Some(BlockQuery::of(target)),
                title: Some(title),
                ..PerspectiveBlock::default()
            };
            write(
                &client,
                &[set(found.id, "blocks", serde_json::to_value(&blocks)?)],
            )?;
        }
        PerspectiveCommand::Extract { name, block, title } => {
            let found = find(all, &name)?;
            let i = nth(found, block)?;
            let mut blocks = found.blocks.clone();
            let Some(query) = blocks[i].query.clone() else {
                bail!(
                    "block {block} of {:?} has no search of its own",
                    found.title
                );
            };
            if all
                .iter()
                .any(|p| p.title.to_lowercase() == title.to_lowercase())
            {
                bail!("there is a perspective {title:?} already");
            }
            let heading = blocks[i]
                .title
                .clone()
                .unwrap_or_else(|| query_words(&snapshot, &query));
            let mut made = query.into_perspective(Id::new(), jiff::Timestamp::now(), title);
            made.position = all.iter().map(|p| p.position + 1).max().unwrap_or(0);
            blocks[i] = PerspectiveBlock {
                perspective: Some(made.id),
                title: (heading != made.title).then_some(heading),
                ..PerspectiveBlock::default()
            };
            write(
                &client,
                &[
                    Change::Create {
                        object: made.id,
                        kind: ObjectKind::Perspective,
                        value: serde_json::to_value(&made)?,
                        hlc: placeholder(),
                    },
                    set(found.id, "blocks", serde_json::to_value(&blocks)?),
                ],
            )?;
            emit(
                format,
                &[json!({"id": made.id, "title": made.title})],
                &["id"],
            )?;
        }
        PerspectiveCommand::Rename { name, title } => {
            let found = find(all, &name)?;
            if title.trim().is_empty() {
                bail!("a perspective needs a name");
            }
            write(&client, &[set(found.id, "title", json!(title))])?;
        }
        PerspectiveCommand::Icon { name, icon, none } => {
            let found = find(all, &name)?;
            let value = icon.filter(|_| !none).map_or(Value::Null, |i| json!(i));
            write(&client, &[set(found.id, "icon", value)])?;
        }
        PerspectiveCommand::Move { name, place } => {
            let found = find(all, &name)?.id;
            if place == 0 {
                bail!("places count from 1");
            }
            let mut order: Vec<&Perspective> = all.iter().filter(|p| p.id != found).collect();
            let at = (place - 1).min(order.len());
            let moved = all.iter().find(|p| p.id == found);
            if let Some(moved) = moved {
                order.insert(at, moved);
            }
            // Only what changes is written; each position is its own field.
            let changes: Vec<Change> = order
                .iter()
                .zip(0_i64..)
                .filter(|(p, position)| p.position != *position)
                .map(|(p, position)| set(p.id, "position", json!(position)))
                .collect();
            if !changes.is_empty() {
                write(&client, &changes)?;
            }
        }
        PerspectiveCommand::Delete { name } => {
            let found = find(all, &name)?;
            write(
                &client,
                &[Change::Delete {
                    object: found.id,
                    hlc: placeholder(),
                }],
            )?;
        }
    }
    Ok(())
}
