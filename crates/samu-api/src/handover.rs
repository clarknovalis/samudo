// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later OR MIT OR Apache-2.0

//! Handing a task or project over as a note (ADR 0153): the account's
//! note service, the route that sends, and the contract the service is
//! sent, version [`HANDOVER_VERSION`].
//!
//! [`HandoverMeta`], [`HandoverFile`] and [`HandoverAnswer`] are what a
//! receiver reads and answers; the rest is between samudo's clients and
//! its server.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::Id;

/// The version of the contract in [`HandoverMeta::version`].
pub const HANDOVER_VERSION: u32 = 1;

/// How the note is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteFormat {
    /// `text/org`.
    #[default]
    Org,
    /// `text/markdown`.
    Markdown,
    /// A format from a newer samu (ADR 0015). The server rejects it.
    #[serde(other)]
    Unknown,
}

impl NoteFormat {
    #[must_use]
    pub const fn is_org(&self) -> bool {
        matches!(self, Self::Org)
    }
}

/// The account's note service as `GET /handover` answers it and
/// `PUT /handover` sets it (ADR 0153 §7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverService {
    /// Where the note is sent.
    pub url: String,
    #[serde(default, skip_serializing_if = "NoteFormat::is_org")]
    pub format: NoteFormat,
    /// Only in `PUT`: the bearer token. Absent keeps the one stored for
    /// the same address, empty means none. Never answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Only in `GET`: whether a token is stored.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_token: bool,
}

/// `POST /objects/{id}/handover` (ADR 0153 §8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverRequest {
    /// The completed and dropped tasks below too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
}

/// What `POST /objects/{id}/handover` sent and got back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverResponse {
    /// How many tasks the note has, the one handed over among them.
    pub tasks: u32,
    /// How many files went with it, and their bytes together.
    pub files: u32,
    pub bytes: u64,
    /// What the service answered (ADR 0153 §6).
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The link the server hung on the object for it; none when the
    /// service named nothing or the object had that link already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Id>,
}

/// The `meta` part a note service is sent (ADR 0153 §3). A receiver
/// ignores fields it does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverMeta {
    /// [`HANDOVER_VERSION`].
    pub version: u32,
    /// The task or project handed over. The same object handed over
    /// again has the same id.
    pub id: Id,
    /// `task` or `project`.
    pub kind: String,
    pub title: String,
    /// `samu:<id>`.
    pub source: String,
    /// The object's address in the web UI, where the server knows its
    /// own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// How the `note` part is written.
    pub format: NoteFormat,
    /// The names of the object's tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub created: Timestamp,
    pub modified: Timestamp,
    /// One entry per `file` part, in the order of the parts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<HandoverFile>,
}

/// One file of a hand-over: the `filename` of its part and what the note
/// links it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverFile {
    pub name: String,
    pub media_type: String,
    pub sha256: String,
    pub size: u64,
}

/// What a note service may answer with a `2xx` (ADR 0153 §6); every
/// field is optional, and so is the body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverAnswer {
    /// A reference samudo can open, such as `catastr:<id>`.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The note's address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
