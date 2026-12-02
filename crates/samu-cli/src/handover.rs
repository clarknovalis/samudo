// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `samu handover` (ADR 0153): hand a task or project over as a note to
//! the account's note service, and manage that service.

use std::io::BufRead as _;

use anyhow::{Result, bail};
use clap::Subcommand;
use samu_api::{HandoverRequest, HandoverResponse, HandoverService, Id, NoteFormat};
use serde_json::json;

use crate::client::Client;
use crate::output::{Format, emit};
use samu_client::Error as Failure;

/// What `samu handover service` does.
#[derive(Debug, Subcommand)]
pub(crate) enum ServiceCommand {
    /// The account's note service (GET /handover); its token is never
    /// shown. Exit code 3 when there is none.
    Show,
    /// Set where notes are sent (PUT /handover): an address that takes
    /// the request described in docs/handover.md.
    Set {
        /// The address, `https://…`.
        url: String,
        /// How the note is written: `org` or `markdown`; without it, as
        /// it was, or `org` for a new service.
        #[arg(long = "note-format", value_parser = ["org", "markdown"])]
        note_format: Option<String>,
        /// Read the bearer token from the first line of stdin. Without
        /// it the token stays as it is while the address stays the same.
        #[arg(long, conflicts_with = "no_token")]
        token_stdin: bool,
        /// The service wants no token: forget the one stored.
        #[arg(long)]
        no_token: bool,
    },
    /// Forget the note service (DELETE /handover).
    Remove,
}

fn shown(format: Format, service: &HandoverService) -> Result<()> {
    let record = json!({
        "url": service.url,
        "format": service.format,
        "token": service.has_token,
    });
    emit(format, &[record], &["url", "format", "token"])
}

fn current(client: &Client) -> Result<Option<HandoverService>> {
    Ok(serde_json::from_value(
        client.call("GET", "/handover", None)?.json()?,
    )?)
}

pub(crate) fn service(client: &Client, format: Format, command: &ServiceCommand) -> Result<()> {
    match command {
        ServiceCommand::Show => match current(client)? {
            Some(service) => shown(format, &service),
            None => Err(Failure::NotFound("the account has no note service".into()).into()),
        },
        ServiceCommand::Set {
            url,
            note_format,
            token_stdin,
            no_token,
        } => {
            let note_format = match note_format.as_deref() {
                Some("markdown") => NoteFormat::Markdown,
                Some(_) => NoteFormat::Org,
                // As it was; a new service is written in Org.
                None => current(client)?.map(|s| s.format).unwrap_or_default(),
            };
            let token = if *token_stdin {
                let mut line = String::new();
                std::io::stdin().lock().read_line(&mut line)?;
                let token = line.trim().to_string();
                if token.is_empty() {
                    bail!("no token on stdin; --no-token forgets the one stored");
                }
                Some(token)
            } else if *no_token {
                Some(String::new())
            } else {
                None
            };
            let body = serde_json::to_value(HandoverService {
                url: url.clone(),
                format: note_format,
                token,
                has_token: false,
            })?;
            let set: HandoverService =
                serde_json::from_value(client.call("PUT", "/handover", Some(&body))?.json()?)?;
            shown(format, &set)
        }
        ServiceCommand::Remove => {
            client.call("DELETE", "/handover", None)?;
            eprintln!("the note service is forgotten");
            Ok(())
        }
    }
}

/// `samu handover <id>`: POST /objects/{id}/handover.
pub(crate) fn hand_over(client: &Client, format: Format, id: Id, all: bool) -> Result<()> {
    let body = serde_json::to_value(HandoverRequest { all })?;
    let answer = client.call("POST", &format!("/objects/{id}/handover"), Some(&body))?;
    let sent: HandoverResponse = serde_json::from_value(answer.json()?)?;
    let record = json!({
        "id": id,
        "tasks": sent.tasks,
        "files": sent.files,
        "bytes": sent.bytes,
        "ref": sent.reference,
        "url": sent.url,
        "link": sent.link,
    });
    emit(
        format,
        &[record],
        &["tasks", "files", "bytes", "ref", "url"],
    )?;
    eprintln!(
        "handed over: {} task(s), {} file(s)",
        sent.tasks, sent.files
    );
    Ok(())
}
