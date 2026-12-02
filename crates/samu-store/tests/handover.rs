// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The account's note service in the store (ADR 0153 §7).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]

use samu_store::core::api::NoteFormat;
use samu_store::{AccountStore, NoteService, SecretKey};

const URL: &str = "https://notes.example/handover";

#[test]
fn the_service_is_kept_and_its_token_opens_with_the_key_only() {
    let key = SecretKey::new([7; 32]);
    let mut store = AccountStore::open_in_memory().unwrap();
    assert_eq!(store.note_service().unwrap(), None);
    assert_eq!(store.note_service_token(&key).unwrap(), None);

    store
        .set_note_service(URL, NoteFormat::Markdown, Some("s3cret"), &key)
        .unwrap();
    assert_eq!(
        store.note_service().unwrap(),
        Some(NoteService {
            url: URL.into(),
            format: NoteFormat::Markdown,
            has_token: true,
        })
    );
    assert_eq!(
        store.note_service_token(&key).unwrap().as_deref(),
        Some("s3cret")
    );
    assert!(
        store.note_service_token(&SecretKey::new([8; 32])).is_err(),
        "another key opens nothing"
    );
}

#[test]
fn a_token_stays_with_its_address_and_goes_with_another() {
    let key = SecretKey::new([7; 32]);
    let mut store = AccountStore::open_in_memory().unwrap();
    store
        .set_note_service(URL, NoteFormat::Org, Some("s3cret"), &key)
        .unwrap();
    // Only the format changes: the token is kept.
    store
        .set_note_service(URL, NoteFormat::Markdown, None, &key)
        .unwrap();
    assert_eq!(
        store.note_service_token(&key).unwrap().as_deref(),
        Some("s3cret")
    );
    // Another address without a token: the old one is not sent there.
    store
        .set_note_service("https://other.example/in", NoteFormat::Org, None, &key)
        .unwrap();
    assert_eq!(store.note_service_token(&key).unwrap(), None);
    assert!(!store.note_service().unwrap().unwrap().has_token);
    // An empty token means none.
    store
        .set_note_service(URL, NoteFormat::Org, Some("t"), &key)
        .unwrap();
    store
        .set_note_service(URL, NoteFormat::Org, Some(""), &key)
        .unwrap();
    assert_eq!(store.note_service_token(&key).unwrap(), None);
}

#[test]
fn an_unknown_format_is_refused_and_removing_forgets() {
    let key = SecretKey::new([7; 32]);
    let mut store = AccountStore::open_in_memory().unwrap();
    assert!(
        store
            .set_note_service(URL, NoteFormat::Unknown, None, &key)
            .is_err()
    );
    assert!(!store.remove_note_service().unwrap());
    store
        .set_note_service(URL, NoteFormat::Org, Some("t"), &key)
        .unwrap();
    assert!(store.remove_note_service().unwrap());
    assert_eq!(store.note_service().unwrap(), None);
}
