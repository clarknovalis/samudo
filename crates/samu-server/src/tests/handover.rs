// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Handing over as a note (ADR 0153) against a note service that runs in
//! the test: what it is sent, and what the server makes of its answers.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use samu_store::SecretKey;
use serde_json::{Value, json};

use super::{call, call_bytes, create, new_task, sha256, sign_in, start_with};
use crate::app::AppState;
use crate::handover::Sender;

const PICTURE: &[u8] = b"\x89PNG not really, but nobody looks";

/// One request as the service got it.
#[derive(Debug, Clone)]
struct Heard {
    authorization: Option<String>,
    content_type: String,
    body: Vec<u8>,
}

#[derive(Clone)]
struct Fake {
    answer: Arc<Mutex<(u16, String)>>,
    heard: Arc<Mutex<Vec<Heard>>>,
}

impl Fake {
    fn answers(&self, status: u16, body: &str) {
        *self.answer.lock().unwrap() = (status, body.to_string());
    }

    fn heard(&self) -> Vec<Heard> {
        self.heard.lock().unwrap().clone()
    }
}

/// A note service on a free port.
async fn service() -> (SocketAddr, Fake) {
    let fake = Fake {
        answer: Arc::new(Mutex::new((
            201,
            json!({"ref": "catastr:01936f5e-8a00-7c3e-9b1a-0000000000aa",
                   "url": "https://notes.example/n/42"})
            .to_string(),
        ))),
        heard: Arc::new(Mutex::new(Vec::new())),
    };
    let served = fake.clone();
    let app = Router::new()
        .route(
            "/in",
            post(move |headers: HeaderMap, body: Bytes| {
                let fake = served.clone();
                async move {
                    let header = |name: &str| {
                        headers
                            .get(name)
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_string)
                    };
                    fake.heard.lock().unwrap().push(Heard {
                        authorization: header("authorization"),
                        content_type: header("content-type").unwrap_or_default(),
                        body: body.to_vec(),
                    });
                    let (status, body) = fake.answer.lock().unwrap().clone();
                    let mut headers = HeaderMap::new();
                    headers.insert("content-type", "application/json".parse().unwrap());
                    if (300..400).contains(&status) {
                        headers.insert("location", "/elsewhere".parse().unwrap());
                    }
                    (StatusCode::from_u16(status).unwrap(), headers, body)
                }
            }),
        )
        .layer(axum::extract::DefaultBodyLimit::max(4 * 1024 * 1024));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (address, fake)
}

fn keyed(state: AppState) -> AppState {
    state.with_secret_key(Some(SecretKey::new([5; 32])))
}

async fn set_service(address: SocketAddr, token: &str, at: SocketAddr, body: Value) -> Value {
    let mut body = body;
    body["url"] = json!(format!("http://{at}/in"));
    let answer = call(address, "PUT", "/handover", Some(token), Some(&body)).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.json()
}

async fn write(address: SocketAddr, token: &str, changes: Value) {
    let answer = call(
        address,
        "POST",
        "/changes?stamp=server",
        Some(token),
        Some(&changes),
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    for outcome in answer.json().as_array().unwrap() {
        assert_eq!(outcome["outcome"], "applied", "{}", answer.body);
    }
}

fn made(kind: &str, value: &Value) -> Value {
    json!({"op": "create", "object": value["id"], "kind": kind, "value": value,
           "hlc": {"wall": 0, "counter": 0, "device": "ignored"}})
}

/// A task with a note that shows its picture, a comment, and the picture
/// attached; a child that is done. The task and the attachment.
async fn task_with_picture(address: SocketAddr, token: &str) -> (String, String) {
    let hash = sha256(PICTURE);
    let (status, _, body) = call_bytes(
        address,
        "PUT",
        &format!("/blobs/{hash}"),
        &format!("Authorization: Bearer {token}\r\nContent-Type: image/png\r\n"),
        PICTURE,
    )
    .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let at = "2026-12-02T09:00:00Z";
    let attachment = samu_store::core::api::Id::new().to_string();
    let (task, mut value) = new_task("Fix the gutter");
    value["note"] = json!(format!("As seen: ![](samu:{attachment})"));
    let (child, mut below) = new_task("Measure it");
    below["parent"] = json!(task);
    below["completed_at"] = json!("2026-12-02T10:00:00Z");
    let comment = json!({"id": samu_store::core::api::Id::new().to_string(), "created": at,
        "modified": at, "owner": task, "body": "Called the roofer"});
    let file = json!({"id": attachment, "created": at, "modified": at, "owner": task,
        "blob": hash, "name": "the roof.png", "media_type": "image/png",
        "size": PICTURE.len()});
    write(
        address,
        token,
        json!([
            create(&task, &value),
            create(&child, &below),
            made("comment", &comment),
            made("attachment", &file)
        ]),
    )
    .await;
    (task, attachment)
}

fn find(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

async fn links_of(address: SocketAddr, token: &str, owner: &str) -> Vec<String> {
    let answer = call(address, "GET", "/changes?after=0", Some(token), None).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.json()["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "link" && o["object"]["owner"] == owner)
        .map(|o| o["object"]["uri"].as_str().unwrap().to_string())
        .collect()
}

/// §2 to §6, §8: one request with `meta`, the note and the file; the
/// token as a bearer; the service's reference becomes a link, once.
#[tokio::test]
async fn a_task_goes_to_the_service_in_one_request_and_gets_its_link() {
    let (at, fake) = service().await;
    let (address, _dir) = start_with(true, keyed).await;
    let token = sign_in(address).await;

    // Without a service: nothing to hand over to, and the session says so.
    let session = call(address, "GET", "/session", Some(&token), None).await;
    assert_eq!(session.json()["handover"], Value::Null, "{}", session.body);
    let none = call(address, "GET", "/handover", Some(&token), None).await;
    assert_eq!(none.status, 200, "{}", none.body);
    assert_eq!(none.json(), Value::Null, "{}", none.body);
    let (task, attachment) = task_with_picture(address, &token).await;
    let early = call(
        address,
        "POST",
        &format!("/objects/{task}/handover"),
        Some(&token),
        Some(&json!({})),
    )
    .await;
    assert_eq!(early.status, 400, "{}", early.body);
    assert!(early.body.contains("no note service"), "{}", early.body);

    let shown = set_service(
        address,
        &token,
        at,
        json!({"format": "markdown", "token": "s3cret"}),
    )
    .await;
    assert_eq!(shown["has_token"], true, "{shown}");
    assert_eq!(shown["token"], Value::Null, "the token is never answered");
    let session = call(address, "GET", "/session", Some(&token), None).await;
    assert_eq!(session.json()["handover"], true, "{}", session.body);

    let answer = call(
        address,
        "POST",
        &format!("/objects/{task}/handover"),
        Some(&token),
        Some(&json!({})),
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let sent = answer.json();
    assert_eq!(sent["tasks"], 1, "the completed child stays: {sent}");
    assert_eq!(sent["files"], 1, "{sent}");
    assert_eq!(sent["bytes"], PICTURE.len(), "{sent}");
    assert_eq!(sent["ref"], "catastr:01936f5e-8a00-7c3e-9b1a-0000000000aa");
    assert!(sent["link"].is_string(), "{sent}");

    // What the service was sent — asked of the service, not the answer.
    let heard = fake.heard();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].authorization.as_deref(), Some("Bearer s3cret"));
    assert!(
        heard[0]
            .content_type
            .starts_with("multipart/form-data; boundary=samu-"),
        "{}",
        heard[0].content_type
    );
    let body = &heard[0].body;
    let text = String::from_utf8_lossy(body);
    let meta_at = text.find("name=\"meta\"").unwrap();
    let note_at = text.find("name=\"note\"").unwrap();
    let file_at = text.find("name=\"file\"").unwrap();
    assert!(meta_at < note_at && note_at < file_at, "the parts in order");
    let meta: Value = serde_json::from_str(
        text[meta_at..note_at]
            .split("\r\n\r\n")
            .nth(1)
            .unwrap()
            .split("\r\n--samu-")
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(meta["version"], 1, "{meta}");
    assert_eq!(meta["id"], task.as_str(), "{meta}");
    assert_eq!(meta["kind"], "task");
    assert_eq!(meta["title"], "Fix the gutter");
    assert_eq!(meta["source"], format!("samu:{task}"));
    assert_eq!(meta["url"], format!("http://localhost/o/{task}"));
    assert_eq!(meta["format"], "markdown");
    assert_eq!(
        meta["files"],
        json!([{"name": "the roof.png", "media_type": "image/png",
                "sha256": sha256(PICTURE), "size": PICTURE.len()}])
    );
    assert!(
        text.contains("Content-Type: text/markdown; charset=utf-8"),
        "{text}"
    );
    assert!(text.contains("- [ ] Fix the gutter"), "{text}");
    assert!(text.contains("As seen: ![](<the roof.png>)"), "{text}");
    assert!(text.contains("Called the roofer"), "{text}");
    assert!(!text.contains("Measure it"), "{text}");
    assert!(!text.contains(&attachment), "no samu: link is left: {text}");
    assert!(
        text.contains("name=\"file\"; filename=\"the roof.png\"\r\nContent-Type: image/png"),
        "{text}"
    );
    assert!(find(body, PICTURE), "the bytes of the file went along");

    // The way back hangs on the task; a second hand-over sends again and
    // does not double it.
    let uri = "catastr:01936f5e-8a00-7c3e-9b1a-0000000000aa";
    assert_eq!(links_of(address, &token, &task).await, [uri]);
    let again = call(
        address,
        "POST",
        &format!("/objects/{task}/handover"),
        Some(&token),
        Some(&json!({"all": true})),
    )
    .await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.json()["tasks"], 2, "with all, the child too");
    assert_eq!(again.json()["link"], Value::Null, "{}", again.body);
    assert_eq!(fake.heard().len(), 2);
    assert!(
        String::from_utf8_lossy(&fake.heard()[1].body).contains("- [x] Measure it"),
        "the second note has the child"
    );
    assert_eq!(links_of(address, &token, &task).await, [uri]);

    // Removed: nothing to hand over to again.
    let gone = call(address, "DELETE", "/handover", Some(&token), None).await;
    assert_eq!(gone.status, 204, "{}", gone.body);
    let session = call(address, "GET", "/session", Some(&token), None).await;
    assert_eq!(session.json()["handover"], Value::Null, "{}", session.body);
}

/// §4, §6: Org unless set otherwise; a refusal, a redirect and a silent
/// service write nothing, and an answer without a reference is a note
/// taken all the same.
#[tokio::test]
async fn a_refusal_writes_nothing_and_a_bare_answer_is_taken() {
    let (at, fake) = service().await;
    let (address, _dir) = start_with(true, keyed).await;
    let token = sign_in(address).await;
    let (task, _) = task_with_picture(address, &token).await;
    let shown = set_service(address, &token, at, json!({})).await;
    assert_eq!(shown["has_token"], Value::Null, "{shown}");
    let hand = || async {
        call(
            address,
            "POST",
            &format!("/objects/{task}/handover"),
            Some(&token),
            None,
        )
        .await
    };

    fake.answers(403, "not\nfor you");
    let refused = hand().await;
    assert_eq!(refused.status, 502, "{}", refused.body);
    assert!(
        refused.body.contains("answered 403") && refused.body.contains("not for you"),
        "{}",
        refused.body
    );
    assert!(
        !refused.body.contains(&at.to_string()),
        "the address is not in the error: {}",
        refused.body
    );
    fake.answers(307, "");
    let moved = hand().await;
    assert_eq!(moved.status, 502, "{}", moved.body);
    assert!(moved.body.contains("redirect"), "{}", moved.body);
    assert_eq!(fake.heard().len(), 2, "the redirect was not followed");
    assert!(links_of(address, &token, &task).await.is_empty());

    fake.answers(204, "");
    let taken = hand().await;
    assert_eq!(taken.status, 200, "{}", taken.body);
    assert_eq!(taken.json()["link"], Value::Null);
    let heard = fake.heard();
    let text = String::from_utf8_lossy(&heard[2].body).into_owned();
    assert_eq!(heard[2].authorization, None, "no token, no header");
    assert!(
        text.contains("Content-Type: text/org; charset=utf-8"),
        "{text}"
    );
    assert!(text.contains("* TODO Fix the gutter\n"), "{text}");
    assert!(
        text.contains("As seen: ![](<the roof.png>)")
            && text.contains("- [[file:the roof.png][the roof.png]] (image/png)"),
        "{text}"
    );

    // A reference that is no URI is not kept; the address is.
    fake.answers(
        200,
        "{\"ref\": \"javascript:alert(1)\", \"url\": \"https://notes.example/n/7\"}",
    );
    assert_eq!(hand().await.status, 200);
    assert_eq!(
        links_of(address, &token, &task).await,
        ["https://notes.example/n/7"]
    );

    // A service that is not there.
    let nowhere = json!({"url": "http://127.0.0.1:1/in"});
    let put = call(address, "PUT", "/handover", Some(&token), Some(&nowhere)).await;
    assert_eq!(put.status, 200, "{}", put.body);
    let silent = hand().await;
    assert_eq!(silent.status, 502, "{}", silent.body);
    assert!(silent.body.contains("did not answer"), "{}", silent.body);
}

/// §7, §9: where a note may go, how much, and who may say so.
#[tokio::test]
async fn the_guards_hold() {
    // The addresses a server takes, asked of the sender itself.
    let open = Sender::new(None, None).unwrap();
    assert!(open.allows("https://notes.example/in"));
    assert!(open.allows("http://127.0.0.1:8080/in"));
    assert!(open.allows("http://localhost/in"));
    assert!(open.allows("http://[::1]:9/in"));
    assert!(!open.allows("http://notes.example/in"), "plain http");
    assert!(!open.allows("ftp://notes.example/in"));
    assert!(!open.allows("notes.example/in"));
    let listed = Sender::new(Some(vec!["notes".into()]), None).unwrap();
    assert!(listed.allows("http://notes:8080/in"), "a named host, http");
    assert!(listed.allows("https://NOTES/in"));
    assert!(!listed.allows("https://other.example/in"));
    assert!(!listed.allows("http://127.0.0.1/in"), "not on the list");

    // Without a key the server keeps no service.
    let (address, _dir) = start_with(true, |state| state).await;
    let token = sign_in(address).await;
    let body = json!({"url": "https://notes.example/in"});
    let put = call(address, "PUT", "/handover", Some(&token), Some(&body)).await;
    assert_eq!(put.status, 503, "{}", put.body);
    assert!(put.body.contains("SAMU_SECRET_KEY"), "{}", put.body);

    let (at, fake) = service().await;
    let (address, _dir) = start_with(true, |state| {
        keyed(state).with_handover(Sender::new(None, Some(10)).unwrap())
    })
    .await;
    let token = sign_in(address).await;
    for (body, why) in [
        (json!({"url": "http://notes.example/in"}), "https only"),
        (
            json!({"url": "https://notes.example/in", "format": "docx"}),
            "org or markdown",
        ),
    ] {
        let put = call(address, "PUT", "/handover", Some(&token), Some(&body)).await;
        assert_eq!(put.status, 400, "{}", put.body);
        assert!(put.body.contains(why), "{}", put.body);
    }
    set_service(address, &token, at, json!({})).await;
    let (task, attachment) = task_with_picture(address, &token).await;

    // More bytes than the server hands over: refused, nothing sent.
    let big = call(
        address,
        "POST",
        &format!("/objects/{task}/handover"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(big.status, 413, "{}", big.body);
    assert!(big.body.contains("nothing was sent"), "{}", big.body);
    assert!(fake.heard().is_empty(), "nothing reached the service");

    // What is no task or project, and what is not there.
    for (id, status) in [
        (attachment, 400),
        (samu_store::core::api::Id::new().to_string(), 404),
        ("no-id".to_string(), 400),
    ] {
        let answer = call(
            address,
            "POST",
            &format!("/objects/{id}/handover"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(answer.status, status, "{id}: {}", answer.body);
    }
    assert!(fake.heard().is_empty());
}

/// §7, §8 with ADR 0095: a restricted session neither sees nor sets the
/// note service; one that only reads hands nothing over, one that writes
/// hands over what it sees and nothing else.
#[tokio::test]
async fn a_restricted_session_hands_over_only_what_it_may() {
    let (at, fake) = service().await;
    let (address, _dir) = start_with(true, keyed).await;
    let token = sign_in(address).await;
    set_service(address, &token, at, json!({})).await;
    let (task, _) = task_with_picture(address, &token).await;
    let (other, value) = new_task("Not for the agent");
    write(address, &token, json!([create(&other, &value)])).await;
    // A grant names folders and projects: the task goes into one.
    let project = samu_store::core::api::Id::new().to_string();
    let at_day = "2026-12-02T09:00:00Z";
    write(
        address,
        &token,
        json!([
            made("project", &json!({"id": project, "created": at_day, "modified": at_day,
                "title": "House", "kind": "parallel", "status": "active", "flagged": false,
                "position": 0})),
            {"op": "set", "object": task, "field": "project", "value": project,
             "hlc": {"wall": 0, "counter": 0, "device": "ignored"}}
        ]),
    )
    .await;

    let restricted = |access: &'static str| {
        let task = project.clone();
        async move {
            let answer = call(
                address,
                "POST",
                "/login",
                None,
                Some(&json!({"account": "privat", "password": super::PASSWORD,
                    "device": "claude", "kind": "agent",
                    "only": {"objects": [task], "access": access}})),
            )
            .await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.json()["token"].as_str().unwrap().to_string()
        }
    };
    let reader = restricted("ro").await;
    let writer = restricted("rw").await;
    for agent in [&reader, &writer] {
        for method in ["GET", "DELETE"] {
            let answer = call(address, method, "/handover", Some(agent), None).await;
            assert_eq!(answer.status, 403, "{method}: {}", answer.body);
        }
        let body = json!({"url": "https://notes.example/in"});
        let put = call(address, "PUT", "/handover", Some(agent), Some(&body)).await;
        assert_eq!(put.status, 403, "{}", put.body);
    }
    let hand = |agent: String, id: String| async move {
        call(
            address,
            "POST",
            &format!("/objects/{id}/handover"),
            Some(&agent),
            None,
        )
        .await
    };
    let read_only = hand(reader.clone(), task.clone()).await;
    assert_eq!(read_only.status, 403, "{}", read_only.body);
    let outside = hand(writer.clone(), other.clone()).await;
    assert_eq!(outside.status, 404, "{}", outside.body);
    assert!(fake.heard().is_empty(), "nothing was sent so far");

    let sent = hand(writer, task.clone()).await;
    assert_eq!(sent.status, 200, "{}", sent.body);
    assert!(sent.json()["link"].is_string(), "{}", sent.body);
    assert_eq!(fake.heard().len(), 1);
    assert!(
        !String::from_utf8_lossy(&fake.heard()[0].body).contains("Not for the agent"),
        "what the session does not see is not in the note"
    );
    // The service is still the account's.
    let still = call(address, "GET", "/handover", Some(&token), None).await;
    assert_eq!(still.status, 200, "{}", still.body);
}
