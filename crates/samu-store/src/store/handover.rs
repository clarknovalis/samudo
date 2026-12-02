// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The account's note service (ADR 0153 §7): its address and format in
//! the clear, its token sealed with the server's key. Not an object: it
//! is in no change and no export, and reaches no client.

use rusqlite::{OptionalExtension, params};

use super::calendar::{open_bytes, seal_bytes};
use crate::core::api::NoteFormat;
use crate::{AccountStore, Error, Result, SecretKey};

/// What the token is bound to, so that a sealed calendar source can
/// never be read as one.
const AAD: &[u8] = b"handover_service";

/// The note service as it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteService {
    pub url: String,
    pub format: NoteFormat,
    pub has_token: bool,
}

const fn format_name(format: NoteFormat) -> Option<&'static str> {
    match format {
        NoteFormat::Org => Some("org"),
        NoteFormat::Markdown => Some("markdown"),
        _ => None,
    }
}

impl AccountStore {
    /// The account's note service, without its token.
    pub fn note_service(&self) -> Result<Option<NoteService>> {
        let row: Option<(String, String, bool)> = self
            .conn
            .query_row(
                "SELECT url, format, sealed IS NOT NULL FROM handover_service WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        Ok(row.map(|(url, format, has_token)| NoteService {
            url,
            format: if format == "markdown" {
                NoteFormat::Markdown
            } else {
                NoteFormat::Org
            },
            has_token,
        }))
    }

    /// The service's token, opened with `key`. `None` without a service
    /// or without a token; `Err` when the key does not open it.
    pub fn note_service_token(&self, key: &SecretKey) -> Result<Option<String>> {
        let sealed: Option<Option<Vec<u8>>> = self
            .conn
            .query_row(
                "SELECT sealed FROM handover_service WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let Some(Some(sealed)) = sealed else {
            return Ok(None);
        };
        open_bytes(key, AAD, &sealed)
            .and_then(|plain| String::from_utf8(plain).ok())
            .map(Some)
            .ok_or_else(|| Error::Unsupported {
                what: "the key does not open the token of the note service".into(),
            })
    }

    /// Keeps the note service. `token`: `None` keeps the stored one when
    /// the address stays the same and drops it otherwise, so a token is
    /// never sent to an address it was not given for; an empty one means
    /// none.
    pub fn set_note_service(
        &mut self,
        url: &str,
        format: NoteFormat,
        token: Option<&str>,
        key: &SecretKey,
    ) -> Result<()> {
        let Some(format) = format_name(format) else {
            return Err(Error::Unsupported {
                what: "a note is written as org or markdown".into(),
            });
        };
        let tx = self.conn.transaction()?;
        let before: Option<(String, Option<Vec<u8>>)> = tx
            .query_row(
                "SELECT url, sealed FROM handover_service WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let sealed = match token {
            Some("") => None,
            Some(token) => Some(seal_bytes(key, AAD, token.as_bytes())?),
            None => before
                .filter(|(stored, _)| stored == url)
                .and_then(|(_, sealed)| sealed),
        };
        tx.execute(
            "INSERT INTO handover_service (id, url, format, sealed) VALUES (1, ?1, ?2, ?3) \
             ON CONFLICT (id) DO UPDATE SET url = ?1, format = ?2, sealed = ?3",
            params![url, format, sealed],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Forgets the note service; whether there was one.
    pub fn remove_note_service(&mut self) -> Result<bool> {
        Ok(self.conn.execute("DELETE FROM handover_service", [])? > 0)
    }
}
