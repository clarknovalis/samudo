// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Handing a task or project over as a note (ADR 0153): the account's
//! note service, and the one request that carries the note and its
//! files to it. What goes into the request is put together in
//! `samu-core`; here it is guarded, sent, and its answer hung on the
//! object as a link.

use std::io::Read as _;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use jiff::Timestamp;
use samu_store::core::api::{
    Access, AnyObject, Change, ChangeOutcome, ErrorCode, HandoverAnswer, HandoverRequest,
    HandoverResponse, HandoverService, Id, Link, LinkKind, NoteFormat, ObjectKind,
};
use samu_store::core::clock::next_stamp;
use samu_store::core::handover::{self, Bundle};

use crate::app::{AppState, Failure, Session, lock, session_reach};

/// How long the service may take (ADR 0153 §9).
const TIMEOUT: Duration = Duration::from_secs(120);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// An answer names a note, it is not one.
const MAX_ANSWER_BYTES: usize = 64 * 1024;
/// What of a refusal's body is kept as the reason.
const REASON_CHARS: usize = 200;
/// A reference or address longer than this is not kept as a link.
const MAX_LINK_CHARS: usize = 2000;

const NO_SERVICE: &str = "the account has no note service: set one with PUT /handover";
const NO_KEY: &str = "the server has no SAMU_SECRET_KEY: it keeps no note service";
const HOST_NOT_ALLOWED: &str = "this server hands no notes over to that address: https only, \
    or a host the server names (SAMU_HANDOVER_HOSTS)";

/// Sends notes; one client, kept for its connections.
#[derive(Debug, Clone)]
pub(crate) struct Sender {
    client: reqwest::Client,
    /// The hosts notes may go to; any without (ADR 0153 §9).
    hosts: Option<Arc<[String]>>,
    /// The bytes of files one request may carry; any without.
    max_bytes: Option<u64>,
}

impl Sender {
    pub(crate) fn new(hosts: Option<Vec<String>>, max_bytes: Option<u64>) -> anyhow::Result<Self> {
        Ok(Self {
            // No redirect is followed: the token and the note go to the
            // address the account named and nowhere else.
            client: reqwest::Client::builder()
                .timeout(TIMEOUT)
                .connect_timeout(CONNECT_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            hosts: hosts.map(Into::into),
            max_bytes,
        })
    }

    /// Whether a note may go to this address: `https` to any host, or
    /// only to the hosts named when there is such a list; plain `http`
    /// to this computer itself or to a host the list names, which is how
    /// an operator vouches for a service in the same private network.
    pub(crate) fn allows(&self, address: &str) -> bool {
        let Ok(url) = reqwest::Url::parse(address.trim()) else {
            return false;
        };
        let Some(host) = url.host_str() else {
            return false;
        };
        let named = self
            .hosts
            .as_deref()
            .map(|hosts| hosts.iter().any(|h| h.eq_ignore_ascii_case(host)));
        let loopback = host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        match url.scheme() {
            "https" => named.unwrap_or(true),
            "http" => named.unwrap_or(false) || (loopback && self.hosts.is_none()),
            _ => false,
        }
    }
}

fn shown(service: samu_store::NoteService) -> HandoverService {
    HandoverService {
        url: service.url,
        format: service.format,
        token: None,
        has_token: service.has_token,
    }
}

/// The note service is the whole account's: a restricted session and an
/// agent neither see nor set it. (The route table refuses a restricted
/// session before this.)
fn may_manage(session: &Session) -> Result<(), Failure> {
    if session.grant.is_some() {
        return Err(crate::grant::forbidden(
            "only a session of the whole account manages the note service (ADR 0153 §7)",
        ));
    }
    Ok(())
}

/// `GET /handover`: the account's note service, without its token;
/// `null` when it has none.
pub(crate) async fn get_service(
    State(state): State<Arc<AppState>>,
    Extension(session): Extension<Session>,
) -> Result<Json<Option<HandoverService>>, Failure> {
    may_manage(&session)?;
    let store = state.account(&session.account)?;
    let service = lock(&store)?.note_service()?;
    Ok(Json(service.map(shown)))
}

/// `PUT /handover`: sets it (ADR 0153 §7).
pub(crate) async fn put_service(
    State(state): State<Arc<AppState>>,
    Extension(session): Extension<Session>,
    Json(service): Json<HandoverService>,
) -> Result<Json<HandoverService>, Failure> {
    may_manage(&session)?;
    if is_demo(&state, &session.account)? {
        return Err(crate::grant::forbidden(
            "a demo account has no note service (ADR 0153 §9)",
        ));
    }
    let url = service.url.trim();
    if !state.handover().allows(url) {
        return Err(Failure::bad_request(HOST_NOT_ALLOWED));
    }
    if !matches!(service.format, NoteFormat::Org | NoteFormat::Markdown) {
        return Err(Failure::bad_request("a note is written as org or markdown"));
    }
    let Some(key) = state.secret_key() else {
        return Err(Failure::status(
            StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::Internal,
            NO_KEY,
        ));
    };
    let store = state.account(&session.account)?;
    let mut store = lock(&store)?;
    store.set_note_service(
        url,
        service.format,
        service.token.as_deref().map(str::trim),
        key,
    )?;
    store
        .note_service()?
        .map(|service| Json(shown(service)))
        .ok_or_else(|| Failure::internal("the note service was not kept"))
}

/// `DELETE /handover`: forgets it.
pub(crate) async fn delete_service(
    State(state): State<Arc<AppState>>,
    Extension(session): Extension<Session>,
) -> Result<StatusCode, Failure> {
    may_manage(&session)?;
    let store = state.account(&session.account)?;
    lock(&store)?.remove_note_service()?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether the account has a note service, for `GET /session`.
pub(crate) fn has_service(state: &AppState, account: &str) -> bool {
    state
        .account(account)
        .ok()
        .and_then(|store| lock(&store).ok()?.note_service().ok()?)
        .is_some()
}

/// A registered demo account, or any account of a public demo.
fn is_demo(state: &AppState, account: &str) -> Result<bool, Failure> {
    if state.demo_reset().is_some() {
        return Ok(true);
    }
    Ok(state
        .server()?
        .account_info(account)?
        .is_some_and(|info| info.registered == samu_store::Registered::Demo))
}

/// What a hand-over needs once the store is let go.
struct Prepared {
    url: String,
    token: Option<String>,
    meta: String,
    text: String,
    format: NoteFormat,
    /// Per file: its name, media type and hash.
    files: Vec<(String, String, String)>,
    answer: HandoverResponse,
}

fn prepare(
    state: &AppState,
    session: &Session,
    headers: &HeaderMap,
    id: Id,
    all: bool,
) -> Result<Prepared, Failure> {
    let store = state.account(&session.account)?;
    let store = lock(&store)?;
    let reach = session_reach(session, &store)?;
    if let Some(reach) = &reach
        && !crate::grant::sees_stored(reach, &store, id)?
    {
        return Err(Failure::not_found(format!("no object {id}")));
    }
    // The answer is written to the object as a link (ADR 0153 §8).
    if session
        .grant
        .as_ref()
        .is_some_and(|grant| grant.access != Access::Rw)
    {
        return Err(crate::grant::forbidden(
            "a read-only session hands nothing over (ADR 0153 §8)",
        ));
    }
    let service = store
        .note_service()?
        .ok_or_else(|| Failure::bad_request(NO_SERVICE))?;
    // Asked again: the list of hosts may be newer than the service.
    if !state.handover().allows(&service.url) {
        return Err(Failure::bad_request(HOST_NOT_ALLOWED));
    }
    let token = if service.has_token {
        let Some(key) = state.secret_key() else {
            return Err(Failure::status(
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::Internal,
                NO_KEY,
            ));
        };
        store.note_service_token(key)?
    } else {
        None
    };
    let objects: Vec<AnyObject> = store
        .live_after(0)?
        .into_iter()
        .map(AnyObject::from)
        .filter(|object| reach.as_ref().is_none_or(|reach| reach.sees(object)))
        .collect();
    let zone = store.settings()?.zone;
    // The object's page in the web UI (ADR 0075 §1), under the address
    // this request came to.
    let address = crate::app::origin(headers, state.trust_proxy())
        .ok()
        .map(|origin| format!("{origin}/o/{id}"));
    let Bundle {
        meta,
        text,
        tasks,
        files,
    } = handover::bundle(&objects, id, all, service.format, &zone, address).map_err(
        |e| match e {
            handover::Error::NotFound(_) => Failure::not_found(format!("no object {id}")),
            other => Failure::bad_request(other.to_string()),
        },
    )?;
    let bytes: u64 = files.iter().map(|a| a.size).sum();
    if let Some(limit) = state.handover().max_bytes
        && bytes > limit
    {
        return Err(Failure::status(
            StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::BadRequest,
            format!(
                "the files are {bytes} bytes together, and this server hands over at most \
                 {limit} (SAMU_HANDOVER_MAX_BYTES): nothing was sent"
            ),
        ));
    }
    Ok(Prepared {
        url: service.url,
        token,
        meta: serde_json::to_string(&meta)
            .map_err(|e| Failure::internal(format!("the meta part: {e}")))?,
        text,
        format: service.format,
        files: meta
            .files
            .iter()
            .map(|f| (f.name.clone(), f.media_type.clone(), f.sha256.clone()))
            .collect(),
        answer: HandoverResponse {
            tasks,
            files: u32::try_from(files.len()).unwrap_or(u32::MAX),
            bytes,
            reference: None,
            url: None,
            link: None,
        },
    })
}

/// A header value that cannot end its line or its quotes.
fn quoted(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c == '"' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// The body of ADR 0153 §2: `meta`, `note`, then one `file` per
/// attachment.
fn form(boundary: &str, prepared: &Prepared, files: Vec<Vec<u8>>) -> Vec<u8> {
    let mut body = Vec::new();
    let mut part = |name: &str, filename: Option<&str>, kind: &str, bytes: &[u8]| {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        let filename = filename
            .map(|f| format!("; filename=\"{}\"", quoted(f)))
            .unwrap_or_default();
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{name}\"{filename}\r\n\
                 Content-Type: {}\r\n\r\n",
                quoted(kind)
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    };
    part("meta", None, "application/json", prepared.meta.as_bytes());
    let (kind, name) = if prepared.format == NoteFormat::Markdown {
        ("text/markdown; charset=utf-8", "note.md")
    } else {
        ("text/org; charset=utf-8", "note.org")
    };
    part("note", Some(name), kind, prepared.text.as_bytes());
    for ((name, kind, _), bytes) in prepared.files.iter().zip(files) {
        part("file", Some(name), kind, &bytes);
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

fn failed(message: String) -> Failure {
    Failure::status(StatusCode::BAD_GATEWAY, ErrorCode::Internal, message)
}

/// Sends the request and reads what the service answers (ADR 0153 §6).
/// An error never names the address: it may carry a secret.
async fn send(
    state: &AppState,
    prepared: &Prepared,
    body: Vec<u8>,
) -> Result<HandoverAnswer, Failure> {
    let boundary_of = |body: &[u8]| -> String {
        // The first line is `--<boundary>`.
        let end = body.iter().position(|b| *b == b'\r').unwrap_or(0);
        String::from_utf8_lossy(body.get(2..end).unwrap_or_default()).into_owned()
    };
    let mut request = state
        .handover()
        .client
        .post(&prepared.url)
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={}", boundary_of(&body)),
        )
        .header(reqwest::header::ACCEPT, "application/json")
        .body(body);
    if let Some(token) = &prepared.token {
        request = request.bearer_auth(token);
    }
    let mut response = request.send().await.map_err(|e| {
        failed(format!(
            "the note service did not answer: {}",
            e.without_url()
        ))
    })?;
    let status = response.status();
    let mut answer = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if answer.len() + chunk.len() > MAX_ANSWER_BYTES {
                    // A long answer to a note taken is still a note taken.
                    break;
                }
                answer.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) if status.is_success() => {
                let _ = e;
                break;
            }
            Err(e) => {
                return Err(failed(format!(
                    "the note service broke off: {}",
                    e.without_url()
                )));
            }
        }
    }
    if !status.is_success() {
        let reason: String = String::from_utf8_lossy(&answer)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(REASON_CHARS)
            .collect();
        let hint = if status.is_redirection() {
            " (a redirect is not followed)"
        } else {
            ""
        };
        return Err(failed(format!(
            "the note service answered {}{hint}{}{reason}: nothing was written",
            status.as_u16(),
            if reason.is_empty() { "" } else { ": " },
        )));
    }
    Ok(serde_json::from_slice(&answer).unwrap_or_default())
}

/// What of an answer becomes the link: the reference when it reads as a
/// URI, else the address when it is one of the web.
fn link_of(answer: &HandoverAnswer) -> Option<String> {
    let plain = |text: &str| {
        text.len() <= MAX_LINK_CHARS && !text.chars().any(|c| c.is_whitespace() || c.is_control())
    };
    let reference = answer
        .reference
        .as_deref()
        .map(str::trim)
        .filter(|r| plain(r))
        .filter(|r| {
            r.split_once(':').is_some_and(|(scheme, rest)| {
                !rest.is_empty()
                    && scheme.chars().all(|c| c.is_ascii_alphanumeric())
                    && !scheme.eq_ignore_ascii_case("javascript")
                    && !scheme.eq_ignore_ascii_case("data")
            })
        });
    let url = answer
        .url
        .as_deref()
        .map(str::trim)
        .filter(|u| plain(u))
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
    reference.or(url).map(str::to_owned)
}

/// Hangs `uri` on the object as a link, unless it has that link already.
fn keep_link(
    state: &AppState,
    session: &Session,
    owner: Id,
    uri: &str,
) -> Result<Option<Id>, Failure> {
    let store = state.account(&session.account)?;
    let mut store = lock(&store)?;
    let snapshot = store.snapshot()?;
    if snapshot
        .links
        .iter()
        .any(|link| link.owner == owner && link.uri == uri)
    {
        return Ok(None);
    }
    let now = Timestamp::now();
    let link = Link {
        id: Id::new(),
        created: now,
        modified: now,
        owner,
        uri: uri.to_owned(),
        label: None,
        kind: LinkKind::Ref,
    };
    let change = Change::Create {
        object: link.id,
        kind: ObjectKind::Link,
        value: serde_json::to_value(&link)
            .map_err(|e| Failure::internal(format!("the link: {e}")))?,
        hlc: next_stamp(&session.device, None, store.observed()?.as_ref(), now),
    };
    if let Some(reach) = session_reach(session, &store)?
        && !crate::grant::may_apply(&reach, &store, &change)?
    {
        // The note is with the service; only the way back is not kept.
        return Ok(None);
    }
    match store.apply_all(&[change], &session.author(), now)? {
        Ok(outcomes)
            if outcomes
                .iter()
                .any(|o| matches!(o, ChangeOutcome::Applied { .. })) =>
        {
            Ok(Some(link.id))
        }
        _ => Ok(None),
    }
}

/// `POST /objects/{id}/handover`: the task or project as a note to the
/// account's note service, in one request (ADR 0153 §8).
pub(crate) async fn post(
    State(state): State<Arc<AppState>>,
    Extension(session): Extension<Session>,
    UrlPath(id): UrlPath<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<HandoverResponse>, Failure> {
    let id: Id = id
        .parse()
        .map_err(|_| Failure::bad_request(format!("{id:?} is not an id")))?;
    // No body is a request without options.
    let request: HandoverRequest = if body.iter().all(u8::is_ascii_whitespace) {
        HandoverRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|e| Failure::bad_request(format!("the request is not read: {e}")))?
    };
    let all = request.all;
    let mut prepared = prepare(&state, &session, &headers, id, all)?;

    // The files, read off the async threads; one that is not there fails
    // the hand-over, because a note with a file missing looks complete.
    let blobs = crate::blobs::blob_dir(&state, &session);
    let hashes: Vec<(String, String)> = prepared
        .files
        .iter()
        .map(|(name, _, hash)| (name.clone(), hash.clone()))
        .collect();
    let files = tokio::task::spawn_blocking(move || -> Result<Vec<Vec<u8>>, String> {
        hashes
            .iter()
            .map(|(name, hash)| {
                let mut file = blobs
                    .open(hash)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("the file of {name} is not on the server"))?;
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                Ok(bytes)
            })
            .collect()
    })
    .await
    .map_err(|e| Failure::internal(format!("reading the files: {e}")))?
    .map_err(|e| Failure::internal(format!("{e}: nothing was sent")))?;

    let boundary = format!("samu-{}", Id::new());
    let body = form(&boundary, &prepared, files);
    let answer = send(&state, &prepared, body).await?;
    prepared.answer.link = match link_of(&answer) {
        Some(uri) => keep_link(&state, &session, id, &uri)?,
        None => None,
    };
    prepared.answer.reference = answer.reference;
    prepared.answer.url = answer.url;
    Ok(Json(prepared.answer))
}
