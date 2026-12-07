// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `samu focus …` (ADR 0155): narrow every view to one folder, project or
//! tag inside the scope, and widen again. The focus belongs to this device
//! (§6) and is kept next to the session token, never on the server; the
//! views only send `focus=`.

use anyhow::Result;
use clap::Args;
use samu_api::Id;
use serde_json::json;

use crate::client::Client;
use crate::config::Config;
use crate::output::{Format, emit};
use crate::scopes::{describe, find_member, snapshot};
use crate::signed_in;

/// `--focus` and `--no-focus` of every command that takes `--scope`.
#[derive(Debug, Clone, Default, Args)]
pub(crate) struct FocusArgs {
    /// Narrowed to this folder, project or tag instead of the focus chosen
    /// here (ADR 0155); `folder:`, `project:` or `tag:` in front decides
    /// between equal titles.
    #[arg(long, conflicts_with = "no_focus")]
    pub(crate) focus: Option<String>,
    /// Without a focus, whatever is chosen here.
    #[arg(long)]
    pub(crate) no_focus: bool,
}

/// The focus a command looks through: the one named, none with
/// `--no-focus`, else the one chosen here. A chosen one that is gone
/// counts as none and is cleared (ADR 0155 §6).
pub(crate) fn query_focus(
    client: &Client,
    config: &Config,
    args: &FocusArgs,
) -> Result<Option<Id>> {
    if args.no_focus {
        return Ok(None);
    }
    if let Some(name) = &args.focus {
        return Ok(Some(find_member(&snapshot(client)?, name)?));
    }
    let Some(chosen) = config.chosen_focus()? else {
        return Ok(None);
    };
    if describe(&snapshot(client)?, chosen).0 == "gone" {
        eprintln!("the focus chosen here is gone; widened");
        config.choose_focus(None)?;
        return Ok(None);
    }
    Ok(Some(chosen))
}

/// `path` with `focus=<id>` added to its query, or as it is.
pub(crate) fn with_focus(path: String, focus: Option<Id>) -> String {
    match focus {
        Some(id) if path.contains('?') => format!("{path}&focus={id}"),
        Some(id) => format!("{path}?focus={id}"),
        None => path,
    }
}

/// `samu focus [<name>] [--widen]`: set, widen or print the focus here.
pub(crate) fn run(config: &Config, format: Format, name: Option<&str>, widen: bool) -> Result<()> {
    if widen {
        config.choose_focus(None)?;
        eprintln!("widened");
        return Ok(());
    }
    let client = signed_in(config)?;
    let snapshot = snapshot(&client)?;
    let id = match name {
        Some(name) => {
            let id = find_member(&snapshot, name)?;
            config.choose_focus(Some(id))?;
            Some(id)
        }
        None => config.chosen_focus()?,
    };
    let Some(id) = id else {
        eprintln!("no focus");
        return Ok(());
    };
    let (kind, title) = describe(&snapshot, id);
    emit(
        format,
        &[json!({"id": id, "kind": kind, "title": title})],
        &["kind", "title"],
    )
}
