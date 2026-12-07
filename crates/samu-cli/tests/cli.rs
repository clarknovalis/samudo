// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The command line against a real `samu-server`, started from its binary
//! with a data directory of its own and stopped by its PID, never by name:
//! a kill by name would hit every samu-server on the machine. Exit codes
//! are part of the interface (ADR 0019 §7).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

const PASSWORD: &str = "correct horse";

/// A number unique in this test process: tests run as threads of one
/// process, and the clock can give two of them the same directory.
fn unique() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// `samu-server` beside `samu`: `cargo test --workspace` builds both.
fn server_binary() -> PathBuf {
    let path = Path::new(env!("CARGO_BIN_EXE_samu"))
        .parent()
        .unwrap()
        .join("samu-server");
    assert!(
        path.exists(),
        "{} is missing: run `cargo build -p samu-server` (make check does)",
        path.display()
    );
    path
}

struct Server {
    child: Child,
    url: String,
    dir: PathBuf,
}

impl Server {
    /// A server with one account `privat`, or none.
    fn start(with_account: bool) -> Self {
        Self::start_with_env(with_account, &[])
    }

    /// The same, with settings from the environment.
    fn start_with_env(with_account: bool, env: &[(&str, &str)]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("samu-cli-{}-{}", std::process::id(), unique()));
        std::fs::create_dir_all(&dir).unwrap();
        if with_account {
            let mut add = Command::new(server_binary())
                .args(["--data"])
                .arg(dir.join("data"))
                .args(["account", "add", "privat", "--password-stdin"])
                .stdin(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            writeln!(add.stdin.take().unwrap(), "{PASSWORD}").unwrap();
            let added = add.wait_with_output().unwrap();
            assert!(
                added.status.success(),
                "account add: {}",
                String::from_utf8_lossy(&added.stderr)
            );
        }
        let mut child = Command::new(server_binary())
            .arg("--data")
            .arg(dir.join("data"))
            .args(["serve", "--listen", "127.0.0.1:0"])
            // 32 bytes of 3: seals calendar sources (ADR 0047 §3).
            .env(
                "SAMU_SECRET_KEY",
                "AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=",
            )
            // The calendars of the tests are served on this computer, which a
            // server fetches from only when its operator vouches for the host
            // (ADR 0097 §3).
            .env("SAMU_CALENDAR_PRIVATE_HOSTS", "127.0.0.1")
            .envs(env.iter().copied())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // The server says where it listens on its first line.
        let mut line = String::new();
        BufReader::new(child.stderr.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let address = line.trim().rsplit(' ').next().unwrap().to_string();
        Self {
            child,
            url: format!("http://{address}"),
            dir,
        }
    }

    fn samu(&self, args: &[&str], stdin: Option<&str>) -> Output {
        run_samu(&self.url, &self.dir, args, stdin)
    }

    /// As `samu`, on a computer in the zone `tz`.
    fn samu_in_zone(&self, tz: &str, args: &[&str]) -> Output {
        run_samu_env(&self.url, &self.dir, args, None, &[("TZ", tz)])
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // By its PID, never by name: catastr's real daemons run here.
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn run_samu(url: &str, dir: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    run_samu_env(url, dir, args, stdin, &[])
}

fn run_samu_env(
    url: &str,
    dir: &Path,
    args: &[&str],
    stdin: Option<&str>,
    env: &[(&str, &str)],
) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_samu"))
        .args(args)
        .envs(env.iter().copied())
        .env("SAMU_SERVER", url)
        .env("SAMU_ACCOUNT", "privat")
        .env("SAMU_DEVICE", "test")
        .env("SAMU_STATE", dir.join("state"))
        .env("SAMU_CONFIG", dir.join("no-config.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        writeln!(child.stdin.take().unwrap(), "{text}").unwrap();
    } else {
        drop(child.stdin.take());
    }
    child.wait_with_output().unwrap()
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn health_answers() {
    let server = Server::start(false);
    let out = server.samu(&["health", "--format", "json"], None);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    let records: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(records[0]["status"], "ok");
}

#[test]
fn login_session_logout() {
    let server = Server::start(true);
    let login = server.samu(&["login", "--password-stdin"], Some(PASSWORD));
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );

    let token = server.dir.join("state/privat.token");
    let mode =
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&token).unwrap().permissions());
    assert_eq!(mode & 0o777, 0o600, "the token is the user's alone");

    let session = server.samu(&["session", "--format", "tsv"], None);
    assert_eq!(code(&session), 0);
    assert!(
        stdout(&session).starts_with("privat\ttest\t"),
        "{}",
        stdout(&session)
    );

    assert_eq!(code(&server.samu(&["logout"], None)), 0);
    assert!(!token.exists());
    assert_eq!(
        code(&server.samu(&["session"], None)),
        6,
        "signed out is exit 6"
    );
}

/// ADR 0095 §7: `samu sessions` lists the account's sessions without
/// tokens, `samu session end` ends one by its id; an unknown id is exit 3,
/// and an agent may do neither.
#[test]
fn sessions_are_listed_and_ended() {
    let server = Server::start(true);
    assert_eq!(
        code(&server.samu(&["login", "--password-stdin"], Some(PASSWORD))),
        0
    );
    let agent_dir = server.dir.join("agent");
    let agent = |args: &[&str], stdin| run_samu(&server.url, &agent_dir, args, stdin);
    assert_eq!(
        code(&agent(
            &["login", "--agent", "--password-stdin"],
            Some(PASSWORD)
        )),
        0
    );
    assert_eq!(code(&agent(&["sessions"], None)), 1, "not an agent's");

    let listed = json_out(&server.samu(&["sessions", "--format", "json"], None));
    assert_eq!(listed.as_array().unwrap().len(), 2, "{listed}");
    let token = std::fs::read_to_string(server.dir.join("state/privat.token")).unwrap();
    assert!(!listed.to_string().contains(token.trim()));
    let theirs = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["current"] == false)
        .unwrap();
    assert_eq!(theirs["kind"], "agent");
    let id = theirs["id"].as_str().unwrap();

    assert_eq!(
        code(&server.samu(&["session", "end", "ffffffffffff"], None)),
        3
    );
    assert_eq!(code(&agent(&["session"], None)), 0, "the probe");
    let ended = server.samu(&["session", "end", id], None);
    assert_eq!(
        code(&ended),
        0,
        "{}",
        String::from_utf8_lossy(&ended.stderr)
    );
    assert_eq!(code(&agent(&["session"], None)), 6);
    let tsv = stdout(&server.samu(&["sessions", "--format", "tsv"], None));
    assert_eq!(tsv.lines().count(), 1, "{tsv}");
}

/// `samu login --only` (ADR 0095 §8): a path is looked up before, the
/// session sees only its grant, `samu session` shows it, and the session
/// used for the lookup is gone afterwards.
#[test]
fn a_login_only_for_a_folder_sees_only_that() {
    let server = signed_in_server();
    let made = |args: &[&str]| {
        json_out(&server.samu(args, None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    made(&["folder", "add", "tec", "--format", "json"]);
    let ai = made(&["folder", "add", "ai", "--parent", "tec", "--format", "json"]);
    // The second folder's title alone is ambiguous; its path is not.
    made(&["folder", "add", "priv", "--format", "json"]);
    made(&[
        "folder", "add", "ai", "--parent", "priv", "--format", "json",
    ]);
    let inside = made(&[
        "project", "add", "Werkbank", "--folder", &ai, "--format", "json",
    ]);
    made(&["project", "add", "Draußen", "--format", "json"]);

    let agent_dir = server.dir.join("agent");
    let agent = |args: &[&str], stdin| run_samu(&server.url, &agent_dir, args, stdin);
    let ambiguous = agent(
        &["login", "--agent", "--only", "ai", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&ambiguous),
        1,
        "{}",
        String::from_utf8_lossy(&ambiguous.stderr)
    );
    assert_eq!(
        code(&agent(
            &[
                "login",
                "--agent",
                "--only",
                "tec/nichts",
                "--password-stdin"
            ],
            Some(PASSWORD)
        )),
        3
    );
    let login = agent(
        &[
            "login",
            "--agent",
            "--only",
            "tec/ai",
            "--read-only",
            "--password-stdin",
        ],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    assert!(
        String::from_utf8_lossy(&login.stderr).contains("only tec/ai (read-only)"),
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );

    let session = json_out(&agent(&["session", "--format", "json"], None));
    assert_eq!(session[0]["access"], "ro", "{session}");
    assert_eq!(session[0]["only"], serde_json::json!([ai]), "{session}");
    assert_eq!(session[0]["grant"], "read-only: ai", "{session}");
    let projects = json_out(&agent(&["projects", "--format", "json"], None));
    let ids: Vec<&str> = projects
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [inside.as_str()], "{projects}");
    assert_eq!(
        code(&agent(&["add", "Hobeln", "--project", &inside], None)),
        1,
        "read-only"
    );

    // The person's own and the agent's: no session left from the lookups.
    let sessions = json_out(&server.samu(&["sessions", "--format", "json"], None));
    assert_eq!(sessions.as_array().unwrap().len(), 2, "{sessions}");
    // A whole account's session shows no grant.
    let own = json_out(&server.samu(&["session", "--format", "json"], None));
    assert!(
        own[0]["access"].is_null() && own[0].get("grant").is_none(),
        "{own}"
    );
}

/// A session with a grant does not see the account's settings: `samu prop`
/// shows the properties all the same, and a value leads where it is a URI
/// itself.
#[test]
fn prop_works_in_a_session_with_a_grant() {
    let server = signed_in_server();
    let made = |args: &[&str]| {
        json_out(&server.samu(args, None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let folder = made(&["folder", "add", "ai", "--format", "json"]);
    let project = made(&[
        "project", "add", "Werkbank", "--folder", &folder, "--format", "json",
    ]);
    let task = made(&["add", "Hobeln", "--project", &project, "--format", "json"]);
    for (id, key, value) in [
        (&project, "properties.site", "https://example.org/werkbank"),
        (&project, "properties.jira", "HAUS-12"),
        (&task, "properties.team", "blau"),
    ] {
        assert_eq!(code(&server.samu(&["set", id, key, value], None)), 0);
    }
    assert_eq!(
        code(&server.samu(
            &[
                "settings",
                "link",
                "jira",
                "https://jira.example.org/{value}"
            ],
            None
        )),
        0
    );

    let agent_dir = server.dir.join("agent");
    let agent = |args: &[&str], stdin| run_samu(&server.url, &agent_dir, args, stdin);
    let login = agent(
        &["login", "--agent", "--only", "ai", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    let out = agent(&["prop", &task, "--format", "json"], None);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    let props = json_out(&out);
    let by_key = |key: &str| {
        props
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["key"] == key)
            .cloned()
            .unwrap_or_else(|| panic!("no {key} in {props:#}"))
    };
    assert_eq!(by_key("team")["value"], "blau");
    assert_eq!(by_key("site")["link"], "https://example.org/werkbank");
    assert_eq!(by_key("jira")["value"], "HAUS-12");
    assert!(by_key("jira")["link"].is_null(), "the template is unseen");
    let full = json_out(&agent(&["show", &task, "--full", "--format", "json"], None));
    assert_eq!(full[0]["props"], props);
    // The person's own session sees the template.
    let own = json_out(&server.samu(&["prop", &task, "--format", "json"], None));
    let jira = own.as_array().unwrap().iter().find(|p| p["key"] == "jira");
    assert_eq!(jira.unwrap()["link"], "https://jira.example.org/HAUS-12");
}

/// `samu show <id> --full`: every part is the record of the command that
/// shows it alone, for a task with all of them and for a project.
#[test]
fn show_full_holds_what_the_single_commands_show() {
    let server = signed_in_server();
    let get = |args: &[&str]| json_out(&server.samu(args, None));
    let made = |args: &[&str]| get(args)[0]["id"].as_str().unwrap().to_string();
    let by_id = |records: &serde_json::Value, id: &str| {
        records
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id} in {records:#}"))
    };
    let project = made(&["project", "add", "Haus", "--format", "json"]);
    let task = made(&[
        "add",
        "Rinne",
        "--project",
        &project,
        "--note",
        "* Stand\nnoch offen",
        "--format",
        "json",
    ]);
    let child = made(&["add", "Leiter holen", "--parent", &task, "--format", "json"]);
    let grandchild = made(&[
        "add",
        "Nachbarn fragen",
        "--parent",
        &child,
        "--format",
        "json",
    ]);
    let habit = made(&["add", "Laub fegen", "--parent", &task, "--format", "json"]);
    let closed = made(&["add", "Angebot", "--parent", &task, "--format", "json"]);
    made(&["add", "Etwas anderes", "--format", "json"]);
    assert_eq!(
        code(&server.samu(&["done", &closed, "--note", "kam per Post"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["habit", "set", &habit, "1/d"], None)),
        0
    );
    for (id, key, value) in [
        (&project, "properties.jira", "HAUS-12"),
        (&task, "properties.site", "https://example.org/rinne"),
    ] {
        assert_eq!(code(&server.samu(&["set", id, key, value], None)), 0);
    }
    assert_eq!(
        code(&server.samu(
            &[
                "settings",
                "link",
                "jira",
                "https://jira.example.org/{value}"
            ],
            None
        )),
        0
    );
    let first = made(&["comment", &task, "Erster *Stand*", "--format", "json"]);
    made(&[
        "comment",
        &task,
        "* Zweiter\n** mit Org",
        "--format",
        "json",
    ]);
    let file = server.dir.join("rinne.png");
    std::fs::write(&file, b"no real picture").unwrap();
    let file = file.to_str().unwrap();
    get(&["attach", &task, file, "--format", "json"]);
    get(&[
        "attach",
        &task,
        file,
        "--to-comment",
        &first,
        "--format",
        "json",
    ]);
    get(&[
        "remind",
        &task,
        "--at",
        "2030-01-02T07:30:00Z",
        "--format",
        "json",
    ]);
    get(&[
        "remind",
        &child,
        "--at",
        "2030-01-03T07:30:00Z",
        "--format",
        "json",
    ]);

    let full = get(&["show", &task, "--full", "--log", "--format", "json"]);
    assert_eq!(full.as_array().unwrap().len(), 1);
    let full = &full[0];
    assert_eq!(full["shown"], get(&["show", &task, "--format", "json"])[0]);
    let all = get(&[
        "list",
        "--all",
        "--no-scope",
        "--search",
        &task,
        "--format",
        "json",
    ]);
    assert_eq!(full["row"], by_id(&all, &task));
    assert_eq!(full["row"]["title"], "Rinne");

    // Below: the open ones at every depth, not the closed, not a stranger.
    let open = get(&["list", "--no-scope", "--format", "json"]);
    let below = full["below"].as_array().unwrap();
    let mut ids: Vec<&str> = below.iter().map(|r| r["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let mut expected = [child.as_str(), grandchild.as_str(), habit.as_str()];
    expected.sort_unstable();
    assert_eq!(ids, expected);
    for row in below {
        assert_eq!(*row, by_id(&open, row["id"].as_str().unwrap()));
    }
    let habits = get(&["habit", "list", "--no-scope", "--format", "json"]);
    assert_eq!(full["habits"], serde_json::json!([by_id(&habits, &habit)]));
    assert!(full["habit"].is_null(), "the task itself is no habit");

    // Comments carry what they read as; the rest is `samu comments`.
    let mut comments = full["comments"].clone();
    let formats: Vec<String> = comments
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|c| {
            let format = c.as_object_mut().unwrap().remove("format").unwrap();
            format.as_str().unwrap().to_string()
        })
        .collect();
    assert_eq!(comments, get(&["comments", &task, "--format", "json"]));
    assert_eq!(comments.as_array().unwrap().len(), 2);
    let read_as = |text: &str| {
        stdout(&server.samu(&["render"], Some(text)))
            .trim()
            .to_string()
    };
    assert_eq!(
        formats,
        [read_as("Erster *Stand*"), read_as("* Zweiter\n** mit Org")]
    );
    assert_eq!(formats, ["markdown", "org"]);
    assert_eq!(full["note_format"], read_as("* Stand\nnoch offen"));

    let attachments = get(&["attachments", &task, "--format", "json"]);
    assert_eq!(attachments.as_array().unwrap().len(), 2);
    assert_eq!(full["attachments"], attachments);
    let reminders = get(&["reminders", &task, "--format", "json"]);
    assert_eq!(reminders.as_array().unwrap().len(), 1, "not the child's");
    assert_eq!(full["reminders"], reminders);
    let props = get(&["prop", &task, "--format", "json"]);
    assert_eq!(props.as_array().unwrap().len(), 2, "{props:#}");
    assert_eq!(full["props"], props);
    assert!(
        props
            .to_string()
            .contains("https://jira.example.org/HAUS-12"),
        "{props:#}"
    );
    assert_eq!(full["log"], get(&["log", &task, "--format", "json"]));
    // The logbook of a closed task, which has a row all the same.
    let of_closed = get(&["show", &closed, "--full", "--log", "--format", "json"]);
    let log = get(&["log", &closed, "--format", "json"]);
    assert!(log.to_string().contains("kam per Post"), "{log:#}");
    assert_eq!(of_closed[0]["log"], log);
    assert_eq!(of_closed[0]["row"]["id"], closed.as_str());

    // Without --log no logbook; a habit shows as `samu habit show`.
    let of_habit = get(&["show", &habit, "--full", "--format", "json"]);
    assert!(of_habit[0]["log"].is_null());
    assert!(of_habit[0]["note_format"].is_null(), "no note, no format");
    assert_eq!(
        of_habit[0]["habit"],
        get(&["habit", "show", &habit, "--days", "1", "--format", "json"])[0]
    );
    assert_eq!(of_habit[0]["below"], serde_json::json!([]));

    // A project: no row, its open tasks below, its own properties.
    let of_project = get(&["show", &project, "--full", "--format", "json"]);
    let of_project = &of_project[0];
    assert_eq!(of_project["shown"]["kind"], "project");
    assert!(of_project["row"].is_null());
    let mut ids: Vec<&str> = of_project["below"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    let mut expected = [
        task.as_str(),
        child.as_str(),
        grandchild.as_str(),
        habit.as_str(),
    ];
    expected.sort_unstable();
    assert_eq!(ids, expected);
    assert_eq!(
        of_project["props"],
        get(&["prop", &project, "--format", "json"])
    );

    // Plain is readable JSON of the same record.
    let plain: serde_json::Value =
        serde_json::from_str(&stdout(&server.samu(&["show", &task, "--full"], None))).unwrap();
    assert_eq!(plain["shown"]["id"], task.as_str());

    let unknown = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b00";
    assert_eq!(code(&server.samu(&["show", unknown, "--full"], None)), 3);
    assert_eq!(
        code(&server.samu(&["show", &first, "--full"], None)),
        1,
        "a comment has no such view"
    );
    assert_eq!(code(&server.samu(&["show", &task, "--log"], None)), 2);
}

#[test]
fn a_wrong_password_is_exit_6() {
    let server = Server::start(true);
    let out = server.samu(&["login", "--password-stdin"], Some("wrong wrong"));
    assert_eq!(code(&out), 6);
    assert!(String::from_utf8_lossy(&out.stderr).contains("wrong account or password"));
}

#[test]
fn a_session_the_server_forgot_is_exit_6() {
    let server = Server::start(true);
    assert_eq!(
        code(&server.samu(&["login", "--password-stdin"], Some(PASSWORD))),
        0
    );
    std::fs::write(server.dir.join("state/privat.token"), "0000").unwrap();
    assert_eq!(code(&server.samu(&["session"], None)), 6);
}

#[test]
fn no_server_is_exit_4() {
    let dir = std::env::temp_dir().join(format!("samu-cli-none-{}", std::process::id()));
    // Port 9 (discard) on loopback: nothing listens there.
    let out = run_samu("http://127.0.0.1:9", &dir, &["health"], None);
    assert_eq!(code(&out), 4, "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_wrong_invocation_is_exit_2() {
    let dir = std::env::temp_dir();
    assert_eq!(
        code(&run_samu(
            "http://127.0.0.1:9",
            &dir,
            &["no-such-command"],
            None
        )),
        2
    );
}

fn signed_in_server() -> Server {
    let server = Server::start(true);
    let login = server.samu(&["login", "--password-stdin"], Some(PASSWORD));
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    server
}

fn json_out(output: &Output) -> serde_json::Value {
    assert_eq!(
        code(output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(output)).unwrap()
}

/// ADR 0033: `done` on a repetition names the next task on stderr, and
/// the server holds it.
#[test]
fn done_on_a_repetition_names_the_next_task() {
    let server = signed_in_server();
    let added = json_out(&server.samu(
        &[
            "add",
            "Müll raus due:2026-11-10 every:1w",
            "--format",
            "json",
        ],
        None,
    ));
    let id = added[0]["id"].as_str().unwrap().to_string();
    // Before: the list says when the next one would come.
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    let row = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id.as_str())
        .unwrap();
    assert_eq!(row["next_repeat"], "2026-11-17", "{row}");
    let done = server.samu(&["done", &id], None);
    assert_eq!(code(&done), 0);
    let said = String::from_utf8_lossy(&done.stderr).to_string();
    assert!(said.contains("next: "), "{said}");
    assert!(said.contains("Müll raus due 2026-11-17"), "{said}");

    let shown = json_out(&server.samu(&["changes", "--format", "json"], None));
    let next: Vec<&serde_json::Value> = shown
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["object"]["repeat_of"] == id.as_str())
        .collect();
    assert_eq!(next.len(), 1, "{shown}");
    assert_eq!(next[0]["object"]["due"]["date"], "2026-11-17");

    // A task that does not repeat says nothing of a next one.
    let plain = json_out(&server.samu(&["add", "Brot", "--format", "json"], None));
    let done = server.samu(&["done", plain[0]["id"].as_str().unwrap()], None);
    assert_eq!(code(&done), 0);
    assert!(!String::from_utf8_lossy(&done.stderr).contains("next:"));
}

/// ADR 0129: `add --lines` makes a task per line, from the arguments or
/// stdin; an indented line goes under its line; `--dry-run` writes nothing.
#[test]
fn add_lines_makes_a_task_per_line() {
    let server = signed_in_server();
    let tasks = |server: &Server| {
        json_out(&server.samu(&["list", "--all", "--format", "json"], None))
            .as_array()
            .unwrap()
            .len()
    };
    let before = tasks(&server);
    let text = "Einkauf\n  - Milch\n  - Brot\n\nAnrufen !A\n";
    let seen = json_out(&server.samu(
        &["add", "--lines", "--dry-run", "-", "--format", "json"],
        Some(text),
    ));
    assert_eq!(seen.as_array().unwrap().len(), 4, "{seen}");
    assert_eq!(tasks(&server), before, "a dry run writes nothing");

    let made = json_out(&server.samu(&["add", "--lines", "-", "--format", "json"], Some(text)));
    let made = made.as_array().unwrap();
    assert_eq!(made.len(), 4);
    let einkauf = made[0]["id"].as_str().unwrap();
    // Asked of the server, not of the answer.
    let milch = json_out(&server.samu(
        &["show", made[1]["id"].as_str().unwrap(), "--format", "json"],
        None,
    ));
    assert_eq!(milch[0]["object"]["parent"], einkauf);
    assert_eq!(milch[0]["title"], "Milch");
    assert_eq!(tasks(&server), before + 4);

    // From the arguments, the words joined; one line is one task.
    let one = json_out(&server.samu(&["add", "--lines", "Nur", "eine", "--format", "json"], None));
    assert_eq!(one.as_array().unwrap().len(), 1);
    assert_eq!(one[0]["title"], "Nur eine");
    // Nothing to capture is refused, and nothing is written.
    assert_ne!(
        code(&server.samu(&["add", "--lines", "-"], Some("\n  \n"))),
        0
    );
    assert_eq!(tasks(&server), before + 5);
}

#[test]
fn add_show_set_done_delete() {
    let server = signed_in_server();
    let added = json_out(&server.samu(&["add", "Milch", "kaufen", "--format", "json"], None));
    let id = added[0]["id"].as_str().unwrap().to_string();
    let short = added[0]["short"].as_str().unwrap().to_string();

    // By the end of the id, like git.
    let shown = json_out(&server.samu(&["show", &short, "--format", "json"], None));
    assert_eq!(shown[0]["title"], "Milch kaufen");
    assert_eq!(shown[0]["id"], id.as_str());

    assert_eq!(
        code(&server.samu(&["set", &short, "flagged", "true"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["set", &short, "note", "zwei Liter"], None)),
        0
    );
    assert_eq!(code(&server.samu(&["done", &id], None)), 0);
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["flagged"], true);
    assert_eq!(shown[0]["object"]["note"], "zwei Liter");
    assert!(shown[0]["object"]["completed_at"].is_string());

    // A wrong type is the server's refusal, exit 1.
    assert_eq!(
        code(&server.samu(&["set", &id, "flagged", "\"ja\""], None)),
        1
    );

    assert_eq!(code(&server.samu(&["delete", &id], None)), 0);
    assert_eq!(
        code(&server.samu(&["show", &id], None)),
        3,
        "deleted is not found"
    );
    let changes = server.samu(&["changes", "--format", "tsv"], None);
    assert!(
        stdout(&changes).contains(&format!("gone\t{short}")),
        "{}",
        stdout(&changes)
    );
}

/// ADR 0023: a property is set and removed key by key.
#[test]
fn set_and_unset_a_property() {
    let server = signed_in_server();
    let added = json_out(&server.samu(&["add", "Rauchmelder", "--format", "json"], None));
    let id = added[0]["id"].as_str().unwrap().to_string();
    for (key, value) in [("org_id", "3f0c2a1e"), ("source", "org-import")] {
        let field = format!("properties.{key}");
        assert_eq!(code(&server.samu(&["set", &id, &field, value], None)), 0);
    }
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    assert_eq!(
        shown[0]["object"]["properties"],
        serde_json::json!({"org_id": "3f0c2a1e", "source": "org-import"})
    );

    assert_eq!(
        code(&server.samu(&["unset", &id, "properties.org_id"], None)),
        0
    );
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    assert_eq!(
        shown[0]["object"]["properties"],
        serde_json::json!({"source": "org-import"})
    );

    // Not a key: the server refuses, exit 1.
    assert_eq!(
        code(&server.samu(&["set", &id, "properties.Org ID", "x"], None)),
        1
    );
}

/// ADR 0054: a task inherits from its project, `samu prop` shows both,
/// a template makes a value a link, and `samu open` runs this device's
/// command or `xdg-open`; the handler for `samu-open:` finds the value
/// itself.
#[test]
fn properties_inherit_lead_somewhere_and_open() {
    let server = signed_in_server();
    let project = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b78";
    let create = format!(
        r#"{{"op":"create","object":"{project}","kind":"project","value":{{"id":"{project}","created":"2026-11-09T08:00:00Z","modified":"2026-11-09T08:00:00Z","title":"Haus","kind":"parallel","status":"active","properties":{{"jira":"HAUS-12","team":"rot"}},"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);
    let added = json_out(&server.samu(
        &["add", "Rinne", "--project", project, "--format", "json"],
        None,
    ));
    let id = added[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        code(&server.samu(&["set", &id, "properties.team", "blau"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(
            &[
                "settings",
                "link",
                "jira",
                "https://jira.example.org/browse/{value}"
            ],
            None
        )),
        0
    );
    // A template without {value} is refused.
    assert_eq!(
        code(&server.samu(&["settings", "link", "team", "https://x.example/"], None)),
        1
    );
    let links = json_out(&server.samu(&["settings", "link", "--format", "json"], None));
    assert_eq!(links.as_array().unwrap().len(), 1, "{links:#}");

    let props = json_out(&server.samu(&["prop", &id, "--format", "json"], None));
    let by_key = |key: &str| {
        props
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["key"] == key)
            .cloned()
            .unwrap_or_else(|| panic!("no {key} in {props:#}"))
    };
    assert_eq!(by_key("team")["value"], "blau");
    assert!(by_key("team")["from"].is_null(), "its own");
    assert_eq!(by_key("jira")["value"], "HAUS-12");
    assert_eq!(by_key("jira")["from"], &project[project.len() - 8..]);
    assert_eq!(
        by_key("jira")["link"],
        "https://jira.example.org/browse/HAUS-12"
    );
    assert!(by_key("team")["link"].is_null(), "no template, no URI");

    // Without a command: xdg-open on the template.
    let print = json_out(&server.samu(&["open", &id, "jira", "--print", "--format", "json"], None));
    assert_eq!(
        print[0]["command"],
        serde_json::json!(["xdg-open", "https://jira.example.org/browse/HAUS-12"])
    );
    // No template, no command: leads nowhere, exit 3; a missing key too.
    assert_eq!(
        code(&server.samu(&["open", &id, "team", "--print"], None)),
        3
    );
    assert_eq!(
        code(&server.samu(&["open", &id, "nichts", "--print"], None)),
        3
    );

    // This device's command wins, runs as argv, and gets the value.
    let out = server.dir.join("opened.txt");
    std::fs::write(
        server.dir.join("no-config.toml"),
        format!(
            "[open]\nteam = [\"sh\", \"-c\", \"printf %s \\\"$0\\\" > {}\", \"{{value}}\"]\n",
            out.display()
        ),
    )
    .unwrap();
    let uri = format!("samu-open:{id}/team");
    let ran = server.samu(&["open-uri", &uri], None);
    assert_eq!(code(&ran), 0, "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "blau");
    assert_eq!(
        code(&server.samu(&["open-uri", "samu-open:nope/team"], None)),
        1
    );
}

#[test]
fn not_found_is_exit_3() {
    let server = signed_in_server();
    assert_eq!(code(&server.samu(&["show", "deadbeef"], None)), 3);
    let missing = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c99";
    assert_eq!(code(&server.samu(&["show", missing], None)), 3);
}

#[test]
fn apply_sends_raw_changes_with_their_own_stamps() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c42";
    let task = serde_json::json!({
        "id": id, "created": "2026-11-07T08:00:00Z", "modified": "2026-11-07T08:00:00Z",
        "title": "aus dem Ausgang", "flagged": false, "sequential": false,
        "complete_with_last_child": false, "position": 0
    });
    let lines = format!(
        "{}\n{}\n{}\n",
        serde_json::json!({"op": "create", "object": id, "kind": "task", "value": task,
                           "hlc": {"wall": 1000, "counter": 0, "device": "pixel"}}),
        serde_json::json!({"op": "set", "object": id, "field": "title", "value": "neu",
                           "hlc": {"wall": 3000, "counter": 0, "device": "pixel"}}),
        serde_json::json!({"op": "set", "object": id, "field": "title", "value": "alt",
                           "hlc": {"wall": 2000, "counter": 0, "device": "pixel"}}),
    );
    let out = server.samu(&["apply", "-", "--format", "tsv"], Some(&lines));
    assert_eq!(code(&out), 1, "one change was superseded");
    let text = stdout(&out);
    let rows: Vec<&str> = text.lines().collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[2].starts_with("superseded"), "{rows:?}");
    let shown = json_out(&server.samu(&["show", id, "--format", "json"], None));
    assert_eq!(shown[0]["title"], "neu");
}

#[test]
fn list_shows_availability_and_reasons() {
    let server = signed_in_server();
    let free = json_out(&server.samu(&["add", "frei", "--format", "json"], None));
    let later = json_out(&server.samu(&["add", "später", "--format", "json"], None));
    let later_id = later[0]["id"].as_str().unwrap();
    assert_eq!(
        code(&server.samu(
            &["set", later_id, "defer", r#"{"date":"2099-01-01"}"#],
            None
        )),
        0
    );

    let all = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(all.as_array().unwrap().len(), 2);
    let deferred = all
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == later_id)
        .unwrap();
    assert_eq!(deferred["available"], false);
    assert_eq!(deferred["reasons"], "deferred");

    let available = json_out(&server.samu(&["list", "--available", "--format", "json"], None));
    assert_eq!(available.as_array().unwrap().len(), 1);
    assert_eq!(available[0]["id"], free[0]["id"]);

    let plain = server.samu(&["list"], None);
    assert!(stdout(&plain).contains("später"), "{}", stdout(&plain));

    // ADR 0065: the same tasks, the id and what was computed, no task.
    let bare = json_out(&server.samu(&["list", "--bare", "--format", "json"], None));
    assert_eq!(bare.as_array().unwrap().len(), 2);
    let deferred = bare
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == later_id)
        .unwrap();
    assert_eq!(deferred["available"], false);
    assert_eq!(deferred["reasons"][0]["reason"], "deferred");
    assert!(deferred.get("task").is_none() && deferred.get("title").is_none());
}

/// `add` goes through quick capture (ADR 0027): `--dry-run` writes nothing,
/// a capture sets project, tag and date, `--literal` keeps the text as it
/// is, and a warning goes to stderr with exit 0.
#[test]
fn add_parses_quick_capture() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b78";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"Neues Bad","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);
    let text = "Fliesen kaufen #neu @baumarkt d:2026-11-20";

    let preview = server.samu(&["add", text, "--dry-run", "--format", "json"], None);
    assert_eq!(code(&preview), 0);
    let preview = json_out(&preview);
    assert_eq!(preview[0]["created"], false);
    assert_eq!(preview[0]["title"], "Fliesen kaufen");
    assert_eq!(preview[0]["new_tags"], serde_json::json!(["baumarkt"]));
    // Asked of the server: nothing was made.
    let listed = json_out(&server.samu(&["list", "--all", "--format", "json"], None));
    assert!(listed.as_array().unwrap().is_empty(), "{listed:#}");

    let made = json_out(&server.samu(&["add", text, "--flag", "--format", "json"], None));
    assert_eq!(made[0]["created"], true);
    let task_id = made[0]["id"].as_str().unwrap();
    let shown = json_out(&server.samu(&["show", task_id, "--format", "json"], None));
    let task = &shown[0]["object"];
    assert_eq!(task["title"], "Fliesen kaufen");
    assert_eq!(task["project"], id);
    assert_eq!(task["due"], serde_json::json!({"date": "2026-11-20"}));
    assert_eq!(task["flagged"], true);
    assert_eq!(task["tags"].as_array().unwrap().len(), 1);
    let tags = stdout(&server.samu(&["tag", "list", "--format", "tsv"], None));
    assert!(tags.contains("baumarkt"), "{tags}");

    let literal = json_out(&server.samu(
        &["add", "#neu bleibt", "--literal", "--format", "json"],
        None,
    ));
    let shown = json_out(&server.samu(
        &[
            "show",
            literal[0]["id"].as_str().unwrap(),
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(shown[0]["object"]["title"], "#neu bleibt");

    let warned = server.samu(&["add", "Anruf #gibtsnicht"], None);
    assert_eq!(code(&warned), 0);
    let stderr = String::from_utf8_lossy(&warned.stderr);
    assert!(stderr.contains("#gibtsnicht"), "{stderr}");
}

/// `edit` applies a line of marks to a task (ADR 0078 §4): `--preview`
/// writes nothing, an edit adds the tag and sets the priority, free text
/// fails with exit 1 and writes nothing.
#[test]
fn edit_applies_a_line_to_a_task() {
    let server = signed_in_server();
    let made = json_out(&server.samu(&["add", "Fliesen", "--format", "json"], None));
    let id = made[0]["id"].as_str().unwrap().to_string();
    let short = &id[id.len() - 8..];

    let preview = server.samu(
        &[
            "edit",
            short,
            "@baumarkt",
            "!A",
            "--preview",
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(code(&preview), 0);
    let preview = json_out(&preview);
    assert_eq!(preview[0]["created"], false);
    assert_eq!(preview[0]["task"]["priority"], "A");
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    assert!(shown[0]["object"].get("priority").is_none(), "{shown:#}");

    let edited = server.samu(&["edit", short, "@baumarkt !A // mehr"], None);
    assert_eq!(code(&edited), 0);
    let stderr = String::from_utf8_lossy(&edited.stderr);
    assert!(stderr.contains("made the tag baumarkt"), "{stderr}");
    // Asked of the server, not of the answer.
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    let task = &shown[0]["object"];
    assert_eq!(task["title"], "Fliesen");
    assert_eq!(task["priority"], "A");
    assert_eq!(task["note"], "mehr");
    assert_eq!(task["tags"].as_array().unwrap().len(), 1);

    let refused = server.samu(&["edit", short, "morgen", "!B"], None);
    assert_eq!(code(&refused), 1);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("no mark"), "{stderr}");
    let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["priority"], "A");
}

/// `add --parent` puts the new task under another, in its project (ADR 0062
/// §3); a parent that is closed fails with exit 1.
#[test]
fn add_under_a_task() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b7a";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"Bad","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);
    let group = json_out(&server.samu(&["add", "Fliesen #bad", "--format", "json"], None));
    let group = group[0]["id"].as_str().unwrap().to_string();
    let short = &group[group.len() - 8..];

    let made = json_out(&server.samu(
        &["add", "bestellen", "--parent", short, "--format", "json"],
        None,
    ));
    // Asked of the server, not of the answer.
    let shown = json_out(&server.samu(
        &["show", made[0]["id"].as_str().unwrap(), "--format", "json"],
        None,
    ));
    assert_eq!(shown[0]["object"]["parent"], group.as_str());
    assert_eq!(shown[0]["object"]["project"], id);

    assert_eq!(
        code(&server.samu(&["done", &group, "--children", "close"], None)),
        0
    );
    let refused = server.samu(&["add", "noch eins", "--parent", &group], None);
    assert_eq!(code(&refused), 1);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("closed"), "{stderr}");
}

/// `list` shows state key, flag, due, project title, tags and the first
/// reason in words, and filters by tag (and below), flag and search; a
/// project may be named by title.
#[test]
fn list_search_refuses_a_chip() {
    let server = signed_in_server();
    assert_eq!(
        code(&server.samu(&["project", "add", "Neues Bad"], None)),
        0
    );
    assert_eq!(code(&server.samu(&["tag", "add", "ort"], None)), 0);
    assert_eq!(
        code(&server.samu(&["add", "Fliesen aussuchen #neues @ort !"], None)),
        0
    );
    let titles = |args: &[&str]| -> Vec<String> {
        json_out(&server.samu(&[args, &["--format", "json"]].concat(), None))
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_string())
            .collect()
    };
    // The probe that must find something: words do.
    assert_eq!(
        titles(&["list", "--search", "fliesen"]),
        ["Fliesen aussuchen"]
    );
    // A chip is no word: refused, where it used to find nothing in silence.
    for chip in [
        "#neues",
        "is:flagged",
        "@ort",
        "#nirgends",
        "fliesen ist:markiert",
    ] {
        let refused = server.samu(&["list", "--search", chip], None);
        assert_eq!(code(&refused), 2, "{chip}");
        assert!(stdout(&refused).is_empty(), "{chip}");
        let said = String::from_utf8_lossy(&refused.stderr).to_string();
        assert!(said.contains("--search takes words only"), "{chip}: {said}");
    }
    // In quotes it is text again, and finds what has it.
    assert!(titles(&["list", "--search", "\"#neues\""]).is_empty());
    assert_eq!(
        code(&server.samu(&["add", "--literal", "Antwort auf #neues schreiben"], None)),
        0
    );
    assert_eq!(
        titles(&["list", "--search", "\"#neues\""]),
        ["Antwort auf #neues schreiben"]
    );
}

#[test]
fn list_query_takes_the_whole_search_language() {
    let server = signed_in_server();
    let id_of = |args: &[&str]| {
        let made = json_out(&server.samu(&[args, &["--format", "json"]].concat(), None));
        made[0]["id"].as_str().unwrap().to_string()
    };
    id_of(&["project", "add", "Garten"]);
    id_of(&["project", "add", "Keller"]);
    let rosen = id_of(&["add", "Rosen schneiden #garten"]);
    id_of(&["add", "Hecke schneiden #garten"]);
    let regal = id_of(&["add", "Regal schneiden #keller"]);
    let laub = id_of(&["add", "Laub rechen #garten"]);
    for id in [&rosen, &regal] {
        assert_eq!(code(&server.samu(&["set", id, "flagged", "true"], None)), 0);
    }
    assert_eq!(code(&server.samu(&["done", &laub], None)), 0);
    let titles = |query: &str| -> Vec<String> {
        let out = server.samu(&["list", "--query", query, "--format", "json"], None);
        assert_eq!(
            code(&out),
            0,
            "{query}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut titles: Vec<String> = json_out(&out)
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_string())
            .collect();
        titles.sort();
        titles
    };
    // Chips and words together, each must hold.
    assert_eq!(titles("#garten is:flagged schneiden"), ["Rosen schneiden"]);
    assert_eq!(
        titles("ist:markiert"),
        ["Regal schneiden", "Rosen schneiden"]
    );
    // A chip with a minus leaves out what it names.
    assert_eq!(titles("schneiden -#garten"), ["Regal schneiden"]);
    // `oder` between two groups.
    assert_eq!(
        titles("#keller oder ist:markiert"),
        ["Regal schneiden", "Rosen schneiden"]
    );
    // A chip that asks for closed tasks brings them, without --all.
    assert_eq!(titles("#garten ist:erledigt"), ["Laub rechen"]);
    // The end of an id is a word that finds its task.
    assert_eq!(titles(&rosen[rosen.len() - 8..]), ["Rosen schneiden"]);
    // With the switches too, and in the text forms.
    let md = server.samu(
        &[
            "list",
            "--query",
            "ist:markiert",
            "--project",
            "Keller",
            "--format",
            "md",
        ],
        None,
    );
    assert_eq!(stdout(&md), "- [ ] Regal schneiden\n");

    // A name nothing has is not found, rather than finding nothing.
    let unknown = server.samu(&["list", "--query", "#nirgends"], None);
    assert_eq!(code(&unknown), 3);
    assert!(stdout(&unknown).is_empty());
    // --query holds the words already: not with --search or --bare.
    for args in [
        &["list", "--query", "#garten", "--search", "rosen"][..],
        &["list", "--query", "#garten", "--bare"][..],
    ] {
        assert_eq!(code(&server.samu(args, None)), 2, "{args:?}");
    }
}

#[test]
fn list_writes_markdown_and_org_and_nothing_else_does() {
    let server = signed_in_server();
    assert_eq!(code(&server.samu(&["project", "add", "Reise"], None)), 0);
    let made = json_out(&server.samu(&["add", "Zug buchen #reise !A", "--format", "json"], None));
    let id = made[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        code(&server.samu(&["add", "Koffer packen", "--parent", &id], None)),
        0
    );
    let md = server.samu(&["list", "--project", "Reise", "--format", "md"], None);
    assert_eq!(code(&md), 0);
    assert_eq!(stdout(&md), "- [ ] Zug buchen\n  - [ ] Koffer packen\n");
    let org = server.samu(&["list", "--project", "Reise", "--format", "org"], None);
    assert_eq!(code(&org), 0);
    let org = stdout(&org);
    assert!(org.starts_with("* TODO [#A] Zug buchen\n"), "{org}");
    assert!(org.contains(&format!(":ID: {id}\n")), "{org}");
    assert!(org.contains("\n** TODO Koffer packen\n"), "{org}");
    // Elsewhere refused, with nothing on stdout.
    for args in [
        &["tag", "list", "--format", "org"][..],
        &["projects", "--format", "md"][..],
        &["list", "--bare", "--format", "md"][..],
    ] {
        let refused = server.samu(args, None);
        assert_eq!(code(&refused), 2, "{args:?}");
        assert!(stdout(&refused).is_empty(), "{args:?}");
        let said = String::from_utf8_lossy(&refused.stderr).to_string();
        assert!(
            said.contains("for `samu list` and `samu show` only"),
            "{args:?}: {said}"
        );
    }
}

#[test]
fn show_writes_a_task_with_note_comments_and_subtasks() {
    let server = signed_in_server();
    let id_of = |args: &[&str]| {
        let made = json_out(&server.samu(&[args, &["--format", "json"]].concat(), None));
        made[0]["id"].as_str().unwrap().to_string()
    };
    let umzug = id_of(&["project", "add", "Umzug"]);
    let task = id_of(&["add", "Kisten holen #umzug", "--note", "vom Baumarkt"]);
    let open = id_of(&["add", "Klebeband", "--parent", &task]);
    let closed = id_of(&["add", "Auto leihen", "--parent", &task]);
    assert_eq!(code(&server.samu(&["done", &closed], None)), 0);
    assert_eq!(
        code(&server.samu(&["comment", &task, "zwanzig Stück"], None)),
        0
    );

    let md = server.samu(&["show", &task, "--format", "md"], None);
    assert_eq!(code(&md), 0);
    let md = stdout(&md);
    assert!(
        md.starts_with("- [ ] Kisten holen\n\n  vom Baumarkt\n\n  > **"),
        "{md}"
    );
    assert!(md.contains("):** zwanzig Stück\n"), "{md}");
    assert!(md.contains("\n  - [ ] Klebeband\n"), "{md}");
    // Open ones only, unless --all.
    assert!(!md.contains("Auto leihen"), "{md}");
    let all = stdout(&server.samu(&["show", &task, "--format", "md", "--all"], None));
    assert!(all.contains("\n  - [x] Auto leihen\n"), "{all}");

    let org = stdout(&server.samu(&["show", &task, "--format", "org", "--all"], None));
    assert!(org.starts_with("* TODO Kisten holen\n"), "{org}");
    assert!(org.contains(&format!(":ID: {open}\n")), "{org}");
    assert!(org.contains("\nvom Baumarkt\n- ["), "{org}");
    assert!(org.contains(": zwanzig Stück\n"), "{org}");
    assert!(org.contains("\n** DONE Auto leihen\n"), "{org}");

    // A project: its title as the heading, its tasks below.
    let project = stdout(&server.samu(&["show", &umzug, "--format", "md"], None));
    assert!(
        project.starts_with("# Umzug\n\n- [ ] Kisten holen\n"),
        "{project}"
    );
    let project = stdout(&server.samu(&["show", &umzug, "--format", "org"], None));
    assert!(project.starts_with("* Umzug :project:\n"), "{project}");
    assert!(project.contains("\n** TODO Kisten holen\n"), "{project}");
    assert!(project.contains("\n*** TODO Klebeband\n"), "{project}");

    // The list writes the same with --full, and only in a text form.
    let list = stdout(&server.samu(
        &["list", "--project", "Umzug", "--format", "md", "--full"],
        None,
    ));
    assert_eq!(list, md);
    for args in [
        &["list", "--full"][..],
        &["list", "--full", "--format", "json"][..],
        &["show", &task, "--all"][..],
        &["show", &task, "--full", "--log", "--format", "md"][..],
    ] {
        let refused = server.samu(args, None);
        assert_eq!(code(&refused), 2, "{args:?}");
        assert!(stdout(&refused).is_empty(), "{args:?}");
    }
}

#[test]
fn add_reads_the_note_from_stdin() {
    let server = signed_in_server();
    // `--note -` reads the note from stdin, as `samu comment <id> -` does.
    for (title, more) in [
        ("Notiz gelesen", &[][..]),
        ("Notiz wörtlich", &["--literal"][..]),
    ] {
        let args = [&["add", title, "--note", "-", "--format", "json"], more].concat();
        let made = json_out(&server.samu(&args, Some("aus der Pipe\nzweite Zeile\n")));
        let id = made[0]["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{made}"))
            .to_string();
        let shown = json_out(&server.samu(&["show", &id, "--format", "json"], None));
        assert_eq!(
            shown[0]["object"]["note"], "aus der Pipe\nzweite Zeile",
            "{title}"
        );
    }
}

#[test]
fn list_shows_more_and_filters() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b79";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"Neues Bad","kind":"sequential","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);
    for args in [
        &["tag", "add", "Status", "--exclusive", "--default-workflow"][..],
        &["tag", "add", "Wartet", "--parent", "Status", "--key", "w"][..],
        &["tag", "add", "ort"][..],
    ] {
        assert_eq!(code(&server.samu(args, None)), 0, "{args:?}");
    }
    let first = json_out(&server.samu(
        &[
            "add",
            "Fliesen aussuchen #neu @ort/baumarkt ! d:2099-11-20 // Muster ansehen",
            "--format",
            "json",
        ],
        None,
    ));
    let first_id = first[0]["id"].as_str().unwrap();
    assert_eq!(
        code(&server.samu(&["add", "Fliesenleger anrufen", "--project", "neues"], None)),
        0
    );
    assert_eq!(code(&server.samu(&["add", "Milch"], None)), 0);
    assert_eq!(code(&server.samu(&["state", first_id, "w"], None)), 0);

    let tsv = stdout(&server.samu(&["list", "--format", "tsv"], None));
    let row = tsv
        .lines()
        .find(|l| l.contains("Fliesen aussuchen"))
        .unwrap_or_else(|| panic!("{tsv}"));
    let cells: Vec<&str> = row.split('\t').collect();
    assert_eq!(
        cells[1..7],
        [
            "w",
            "!",
            "2099-11-20",
            "Neues Bad",
            "Fliesen aussuchen",
            "@ort/baumarkt"
        ]
    );
    let waiting = tsv.lines().find(|l| l.contains("Fliesenleger")).unwrap();
    assert!(
        waiting.ends_with("waits for: Fliesen aussuchen"),
        "{waiting}"
    );

    let titles = |args: &[&str]| -> Vec<String> {
        json_out(&server.samu(&[args, &["--format", "json"]].concat(), None))
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        titles(&["list", "--tag", "ort"]),
        ["Fliesen aussuchen"],
        "a tag finds its children"
    );
    assert_eq!(titles(&["list", "--flagged"]), ["Fliesen aussuchen"]);
    assert_eq!(titles(&["list", "--inbox"]), ["Milch"], "only the inbox");
    assert_eq!(
        code(&server.samu(&["list", "--inbox", "--project", "neues"], None)),
        2,
        "the inbox is no project"
    );
    assert_eq!(
        titles(&["list", "--search", "MUSTER"]),
        ["Fliesen aussuchen"],
        "the note counts"
    );
    let end = &first_id[first_id.len() - 8..];
    assert_eq!(
        titles(&["list", "--search", end]),
        ["Fliesen aussuchen"],
        "the end of the id counts"
    );
    let without = titles(&["list", "--search", "-muster"]);
    assert!(
        !without.is_empty() && !without.iter().any(|t| t == "Fliesen aussuchen"),
        "-word leaves out what has it: {without:?}"
    );
    assert_eq!(
        titles(&["list", "--search", "\"fliesen aussuchen\""]),
        ["Fliesen aussuchen"],
        "a phrase in quotes"
    );
    assert!(titles(&["list", "--search", "\"aussuchen fliesen\""]).is_empty());
    // ADR 0056: the priority is a field, set and cleared like any.
    assert_eq!(
        code(&server.samu(&["set", first_id, "priority", "A"], None)),
        0
    );
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    let priority = |listed: &serde_json::Value| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["title"] == "Fliesen aussuchen")
            .unwrap()["priority"]
            .clone()
    };
    assert_eq!(priority(&listed), "A");
    assert_ne!(
        code(&server.samu(&["set", first_id, "priority", "D"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["unset", first_id, "priority"], None)),
        0
    );
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(priority(&listed), serde_json::Value::Null);
    // ADR 0057: quick capture through the server takes `!C`.
    assert_eq!(code(&server.samu(&["add", "Prio-Probe", "!c"], None)), 0);
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    let probe = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "Prio-Probe")
        .unwrap();
    assert_eq!(probe["priority"], "C");
    assert_eq!(
        code(&server.samu(&["drop", probe["id"].as_str().unwrap()], None)),
        0
    );
    assert_eq!(titles(&["list", "--project", "Neues Bad"]).len(), 2);
    assert_eq!(titles(&["list"]).len(), 3);
    assert_eq!(
        code(&server.samu(&["list", "--tag", "gibtsnicht"], None)),
        3
    );
}

/// The finding of 08.11.2026: `samu tag add Ort/Büro` made one tag titled
/// „Ort/Büro“ at the top. A path puts the new tag under its parent (ADR
/// 0027 §3); the other tag commands take paths too.
#[test]
fn tag_add_takes_a_path() {
    let server = signed_in_server();
    for args in [
        &["tag", "add", "Ort"][..],
        &["tag", "add", "Ort/Büro"][..],
        &["tag", "add", "Firma"][..],
        &["tag", "add", "Büro", "--parent", "Firma"][..],
        &["tag", "add", "Raum 3", "--parent", "Ort/Büro"][..],
    ] {
        assert_eq!(code(&server.samu(args, None)), 0, "{args:?}");
    }
    let paths = || -> Vec<String> {
        json_out(&server.samu(&["tag", "list", "--format", "json"], None))
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["path"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        paths(),
        ["Ort", "Ort/Büro", "Ort/Büro/Raum 3", "Firma", "Firma/Büro"]
    );
    // Missing above: not found, nothing made; twice: refused.
    assert_eq!(code(&server.samu(&["tag", "add", "Zeit/Abends"], None)), 3);
    assert_eq!(code(&server.samu(&["tag", "add", "ort/büro"], None)), 1);
    assert_eq!(
        code(&server.samu(&["tag", "rename", "Firma/Büro", "a/b"], None)),
        1
    );
    assert_eq!(paths().len(), 5);
    // Rename and move find a tag by its path, where the title alone is two.
    assert_eq!(
        code(&server.samu(&["tag", "rename", "Firma/Büro", "Zentrale"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["tag", "move", "Ort/Büro/Raum 3", "--top"], None)),
        0
    );
    assert_eq!(
        paths(),
        ["Ort", "Ort/Büro", "Firma", "Firma/Zentrale", "Raum 3"]
    );
}

/// zsh completion the way the registered function asks (`COMPLETE=zsh`,
/// `_CLAP_COMPLETE_INDEX`): tags in the text of `add` come from the server,
/// task ids carry their title; without a server there are no candidates
/// and no error.
#[test]
fn tag_set_changes_a_workflow_afterwards() {
    let server = signed_in_server();
    for args in [
        &["tag", "add", "Status", "--exclusive", "--default-workflow"][..],
        &["tag", "add", "Wartet", "--parent", "Status"][..],
        &["tag", "add", "Entwicklung"][..],
        &["tag", "add", "Wunsch", "--parent", "Entwicklung"][..],
    ] {
        assert_eq!(code(&server.samu(args, None)), 0, "{args:?}");
    }
    let row = |path: &str| -> serde_json::Value {
        json_out(&server.samu(&["tag", "list", "--format", "json"], None))
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["path"] == path)
            .cloned()
            .unwrap()
    };
    // Made a workflow afterwards, and the default instead of Status.
    let out = server.samu(
        &[
            "tag",
            "set",
            "Entwicklung",
            "--exclusive",
            "true",
            "--default-workflow",
            "true",
        ],
        None,
    );
    assert_eq!(code(&out), 0);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("\"Status\" is no longer the default workflow"),
        "{said}"
    );
    assert_eq!(row("Entwicklung")["marks"], "workflow,default");
    assert_eq!(row("Status")["marks"], "workflow");
    // A state's key, note and status; the message names it a state.
    let out = server.samu(
        &[
            "tag",
            "set",
            "Entwicklung/Wunsch",
            "--key",
            "w",
            "--ask-note",
            "true",
            "--status",
            "on-hold",
        ],
        None,
    );
    assert_eq!(code(&out), 0);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("a state of \"Entwicklung\""), "{said}");
    let wunsch = row("Entwicklung/Wunsch");
    assert_eq!(wunsch["key"], "w");
    assert_eq!(wunsch["status"], "on_hold");
    assert_eq!(wunsch["marks"], "note");
    assert_eq!(
        code(&server.samu(&["tag", "set", "Entwicklung/Wunsch", "--key", "none"], None)),
        0
    );
    assert_eq!(row("Entwicklung/Wunsch")["key"], serde_json::Value::Null);
    // Refused, nothing written: a key on a group, nothing to set.
    assert_eq!(
        code(&server.samu(&["tag", "set", "Status", "--key", "s"], None)),
        1
    );
    assert_eq!(code(&server.samu(&["tag", "set", "Status"], None)), 1);
    assert_eq!(row("Status")["key"], serde_json::Value::Null);
}

#[test]
fn zsh_completion_offers_tags_and_tasks() {
    let server = signed_in_server();
    assert_eq!(code(&server.samu(&["tag", "add", "telefon"], None)), 0);
    assert_eq!(code(&server.samu(&["tag", "add", "termin"], None)), 0);
    let made = json_out(&server.samu(&["add", "Milch kaufen", "--format", "json"], None));
    let short = made[0]["short"].as_str().unwrap().to_string();

    let complete = |url: &str, index: &str, words: &[&str]| -> (String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_samu"))
            .arg("--")
            .args(words)
            .env("COMPLETE", "zsh")
            .env("_CLAP_COMPLETE_INDEX", index)
            .env("SAMU_SERVER", url)
            .env("SAMU_ACCOUNT", "privat")
            .env("SAMU_STATE", server.dir.join("state"))
            .env("SAMU_CONFIG", server.dir.join("no-config.toml"))
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let (tags, _) = complete(&server.url, "2", &["samu", "add", "Anruf @te"]);
    assert_eq!(
        tags.lines().collect::<Vec<_>>(),
        ["Anruf @telefon", "Anruf @termin"]
    );
    let (ids, _) = complete(&server.url, "2", &["samu", "done", ""]);
    assert!(ids.contains(&format!("{short}:Milch kaufen")), "{ids}");
    let (commands, _) = complete(&server.url, "1", &["samu", "pro"]);
    assert!(
        commands.lines().any(|line| line.starts_with("projects:")),
        "{commands}"
    );

    let (none, errors) = complete("http://127.0.0.1:9", "2", &["samu", "add", "@te"]);
    assert!(
        none.trim().is_empty() && errors.trim().is_empty(),
        "{none} {errors}"
    );
}

/// `projects --stuck` finds the project without a next action, and loses
/// it once it has one.
#[test]
fn projects_names_the_stuck_ones() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b77";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"Garten","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);

    let stuck = json_out(&server.samu(&["projects", "--stuck", "--format", "json"], None));
    assert_eq!(stuck.as_array().unwrap().len(), 1, "{stuck:#}");
    assert_eq!(stuck[0]["title"], "Garten");
    assert_eq!(stuck[0]["stuck"], "stuck");
    let plain = stdout(&server.samu(&["projects"], None));
    assert!(
        plain.contains("Garten") && plain.contains("stuck"),
        "{plain}"
    );

    assert_eq!(
        code(&server.samu(&["add", "Rasen mähen", "--project", id], None)),
        0
    );
    let stuck = json_out(&server.samu(&["projects", "--stuck", "--format", "json"], None));
    assert!(stuck.as_array().unwrap().is_empty(), "{stuck:#}");
    let all = json_out(&server.samu(&["projects", "--format", "json"], None));
    assert_eq!(all[0]["available"], true);
}

/// `projects --review` lists the project due for review (ADR 0088);
/// `samu review` marks it reviewed by title, and it leaves the list.
#[test]
fn review_marks_a_due_project_reviewed() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b78";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2020-01-01T08:00:00Z","modified":"2020-01-01T08:00:00Z","title":"Keller","kind":"parallel","status":"active","review_interval":"P1W","next_review":"2020-03-01","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);

    let due = json_out(&server.samu(&["projects", "--review", "--format", "json"], None));
    assert_eq!(due.as_array().unwrap().len(), 1, "{due:#}");
    assert_eq!(due[0]["review"], "2020-03-01");
    assert_eq!(due[0]["review_due"], "due");
    let plain = stdout(&server.samu(&["projects"], None));
    assert!(plain.contains("2020-03-01"), "{plain}");

    assert_eq!(code(&server.samu(&["review", "Keller"], None)), 0);
    let due = json_out(&server.samu(&["projects", "--review", "--format", "json"], None));
    assert!(due.as_array().unwrap().is_empty(), "{due:#}");
    let shown = json_out(&server.samu(&["show", id, "--format", "json"], None));
    assert!(shown[0]["object"]["last_reviewed"].is_string(), "{shown:#}");
    assert!(shown[0]["object"].get("next_review").is_none(), "{shown:#}");

    assert_ne!(code(&server.samu(&["review"], None)), 0);
}

/// `samu reviews` lists due folders, tags and projects by date (ADR 0156
/// §4, §7): a folder's interval comes with the folder, a tag's through
/// `samu set`; `samu review` takes a folder by title and a tag by id, and
/// both leave the list, while the project stays.
#[test]
fn reviews_lists_folders_tags_and_projects_by_date() {
    let server = signed_in_server();
    let folder = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6a78";
    let tag = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6d78";
    let project = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b77";
    let stamp = r#""created":"2020-01-01T08:00:00Z","modified":"2020-01-01T08:00:00Z""#;
    let creates = [
        format!(
            r#"{{"op":"create","object":"{folder}","kind":"folder","value":{{"id":"{folder}",{stamp},"title":"Gesundheit","status":"active","review_interval":"P1M","next_review":"2020-02-01","position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
        ),
        format!(
            r#"{{"op":"create","object":"{tag}","kind":"tag","value":{{"id":"{tag}",{stamp},"title":"Warten","status":"active","exclusive":false,"position":0}},"hlc":{{"wall":2,"counter":0,"device":"test"}}}}"#
        ),
        format!(
            r#"{{"op":"create","object":"{project}","kind":"project","value":{{"id":"{project}",{stamp},"title":"Keller","kind":"parallel","status":"active","review_interval":"P1W","next_review":"2020-03-01","flagged":false,"position":0}},"hlc":{{"wall":3,"counter":0,"device":"test"}}}}"#
        ),
    ];
    for create in &creates {
        assert_eq!(code(&server.samu(&["apply", "-"], Some(create))), 0);
    }
    let none = json_out(&server.samu(&["reviews", "--format", "json"], None));
    assert_eq!(
        none.as_array().unwrap().len(),
        2,
        "no interval, no review: {none:#}"
    );
    for (field, value) in [("review_interval", "P1W"), ("next_review", "2020-01-15")] {
        assert_eq!(code(&server.samu(&["set", tag, field, value], None)), 0);
    }

    let due = json_out(&server.samu(&["reviews", "--format", "json"], None));
    let kinds: Vec<(&str, &str, &str)> = due
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["kind"].as_str().unwrap(),
                r["review"].as_str().unwrap(),
                r["title"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("tag", "2020-01-15", "Warten"),
            ("folder", "2020-02-01", "Gesundheit"),
            ("project", "2020-03-01", "Keller"),
        ]
    );
    let tsv = stdout(&server.samu(&["reviews", "--format", "tsv"], None));
    assert!(tsv.contains("folder\t2020-02-01\tGesundheit"), "{tsv}");

    assert_eq!(code(&server.samu(&["review", "gesundheit", tag], None)), 0);
    let due = json_out(&server.samu(&["reviews", "--format", "json"], None));
    assert_eq!(due.as_array().unwrap().len(), 1, "{due:#}");
    assert_eq!(due[0]["kind"], "project");
    let shown = json_out(&server.samu(&["show", folder, "--format", "json"], None));
    assert!(shown[0]["object"]["last_reviewed"].is_string(), "{shown:#}");
    assert!(shown[0]["object"].get("next_review").is_none(), "{shown:#}");
}

/// `samu set` and `samu unset` take a project by title, like `samu review`;
/// a reference that is neither an id nor a title is still not found.
#[test]
fn set_takes_a_project_by_title() {
    let server = signed_in_server();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b79";
    let create = format!(
        r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2020-01-01T08:00:00Z","modified":"2020-01-01T08:00:00Z","title":"Keller","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
    );
    assert_eq!(code(&server.samu(&["apply", "-"], Some(&create))), 0);

    assert_eq!(
        code(&server.samu(&["set", "Keller", "review_interval", "P2W"], None)),
        0
    );
    let shown = json_out(&server.samu(&["show", id, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["review_interval"], "P2W", "{shown:#}");

    assert_eq!(
        code(&server.samu(&["unset", "kel", "review_interval"], None)),
        0
    );
    let shown = json_out(&server.samu(&["show", id, "--format", "json"], None));
    assert!(
        shown[0]["object"].get("review_interval").is_none(),
        "{shown:#}"
    );

    let missing = server.samu(&["set", "Dachboden", "flagged", "true"], None);
    assert_eq!(
        code(&missing),
        3,
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );
}

#[test]
fn events_follow_a_change() {
    let server = signed_in_server();
    let mut child = Command::new(env!("CARGO_BIN_EXE_samu"))
        .args(["events", "--count", "1", "--format", "jsonl"])
        .env("SAMU_SERVER", &server.url)
        .env("SAMU_ACCOUNT", "privat")
        .env("SAMU_STATE", server.dir.join("state"))
        .env("SAMU_CONFIG", server.dir.join("no-config.toml"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let added = json_out(&server.samu(&["add", "Milch", "--format", "json"], None));

    let pid = child.id();
    let stdout_pipe = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout_pipe).read_line(&mut line);
        let _ = tx.send(line);
    });
    let line = rx.recv_timeout(std::time::Duration::from_secs(10));
    if line.is_err() {
        // By its PID, never by name.
        let _ = Command::new("kill").arg(pid.to_string()).status();
    }
    let status = child.wait().unwrap();
    let line = line.expect("no event within ten seconds");
    let event: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(event["event"], "changed");
    assert_eq!(event["data"]["added"][0], added[0]["id"]);
    assert!(status.success(), "--count 1 ends after one event");
}

/// ADR 0010, 0022: a hook made from the command line takes what
/// `samu hook send` signs, once per delivery id, into the inbox; a wrong
/// secret makes nothing and is exit 6.
#[test]
fn a_hook_takes_a_delivery_into_the_inbox_once() {
    let server = signed_in_server();
    let added = json_out(&server.samu(&["hook", "add", "ring", "--format", "json"], None));
    assert_eq!(added[0]["name"], "ring");
    let secret = added[0]["secret"].as_str().unwrap().to_string();
    assert_eq!(secret.len(), 64);

    let listed = json_out(&server.samu(&["hook", "list", "--format", "json"], None));
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(listed[0].get("secret").is_none());

    let wrong = server.samu(
        &[
            "hook", "send", "ring", "--secret", "wrong", "--text", "Milch",
        ],
        None,
    );
    assert_eq!(
        code(&wrong),
        6,
        "{}",
        String::from_utf8_lossy(&wrong.stderr)
    );
    let tasks = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(tasks.as_array().unwrap().len(), 0);

    let send = |delivery: &str| {
        server.samu(
            &[
                "hook",
                "send",
                "ring",
                "--secret",
                &secret,
                "--text",
                "Milch kaufen\nund Brot",
                "--delivery",
                delivery,
                "--at",
                "2026-11-07T08:30:00Z",
                "--format",
                "json",
            ],
            None,
        )
    };
    let first = json_out(&send("rec-1"));
    assert_eq!(first[0]["created"], true);
    let again = json_out(&send("rec-1"));
    assert_eq!(again[0]["created"], false);
    assert_eq!(again[0]["task"], first[0]["task"]);

    let tasks = json_out(&server.samu(&["list", "--format", "json"], None));
    let tasks = tasks.as_array().unwrap();
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    let shown = json_out(&server.samu(
        &[
            "show",
            first[0]["task"].as_str().unwrap(),
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(shown[0]["object"]["title"], "Milch kaufen");
    assert_eq!(shown[0]["object"]["note"], "Milch kaufen\nund Brot");
    assert_eq!(shown[0]["object"]["created"], "2026-11-07T08:30:00Z");
    assert!(shown[0]["object"].get("project").is_none(), "inbox");

    let test = json_out(&server.samu(
        &[
            "hook", "send", "ring", "--secret", &secret, "--test", "--format", "json",
        ],
        None,
    ));
    assert_eq!(test[0]["test"], true);

    assert_eq!(code(&server.samu(&["hook", "remove", "ring"], None)), 0);
    assert_eq!(code(&server.samu(&["hook", "remove", "ring"], None)), 3);
}

/// ADR 0002 §4, ADR 0051: the open tasks of an Org directory. A second
/// run over it makes nothing; another directory, with an inbox.org of its
/// own and a new heading in a file of the same name, comes in beside it.
/// Synthetic files in `testdata/org`.
#[test]
fn org_directories_are_imported_without_doubles() {
    let server = signed_in_server();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/org");
    let dir = dir.to_str().unwrap();

    let dry = server.samu(
        &["import", "org", dir, "--dry-run", "--zone", "Europe/Berlin"],
        None,
    );
    assert_eq!(code(&dry), 0, "{}", String::from_utf8_lossy(&dry.stderr));
    let lines: Vec<serde_json::Value> = stdout(&dry)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let count = |kind: &str| lines.iter().filter(|c| c["kind"] == kind).count();
    // inbox 2, haus 5 (+1 project heading), sub/eigen 1.
    assert_eq!((count("task"), count("project"), count("tag")), (8, 3, 4));
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(
        listed.as_array().unwrap().len(),
        0,
        "a dry run sends nothing"
    );

    let real = json_out(&server.samu(
        &[
            "import",
            "org",
            dir,
            "--zone",
            "Europe/Berlin",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(real[0]["tasks"], 8);
    assert_eq!(real[0]["with_org_id"], 2);
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(listed.as_array().unwrap().len(), 8, "{listed:#}");

    let again = json_out(&server.samu(&["import", "org", dir, "--format", "json"], None));
    assert_eq!(again[0]["tasks"], 0, "{again:#}");
    assert_eq!(again[0]["projects"], 0);
    // 8 tasks and the :prj: heading.
    assert_eq!(again[0]["known"], 9);
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(listed.as_array().unwrap().len(), 8, "nothing twice");

    // Another directory: its inbox.org is not the first one's.
    let other = server.dir.join("org-agenda-work");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(
        other.join("inbox.org"),
        "* TODO Zahnarzt anrufen\n* TODO Bericht lesen\n",
    )
    .unwrap();
    std::fs::write(other.join("haus.org"), "* TODO Dienstreise buchen\n").unwrap();
    let second = json_out(&server.samu(
        &["import", "org", other.to_str().unwrap(), "--format", "json"],
        None,
    ));
    assert_eq!(second[0]["tasks"], 3, "{second:#}");
    assert_eq!(second[0]["projects"], 1, "its own haus");
    assert_eq!(second[0]["known"], 0);
    let listed = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(listed.as_array().unwrap().len(), 11, "{listed:#}");
    let again = json_out(&server.samu(
        &["import", "org", other.to_str().unwrap(), "--format", "json"],
        None,
    ));
    assert_eq!(
        (again[0]["tasks"].clone(), again[0]["known"].clone()),
        (0.into(), 3.into())
    );
}

/// ADR 0024: a workflow made with `samu tag add`, a task cycled through it
/// round to no state; the on-hold state keeps it out of the available
/// list; the logbook holds every switch with its note.
#[test]
fn a_task_runs_through_a_workflow() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(
        &["tag", "add", "Status", "--exclusive", "--default-workflow"],
        None,
    ));
    ok(server.samu(
        &[
            "tag",
            "add",
            "In Arbeit",
            "--parent",
            "Status",
            "--key",
            "a",
        ],
        None,
    ));
    ok(server.samu(
        &[
            "tag",
            "add",
            "Wartet",
            "--parent",
            "Status",
            "--on-hold",
            "--key",
            "w",
            "--ask-note",
        ],
        None,
    ));
    let listed = stdout(&ok(server.samu(&["tag", "list", "--format", "tsv"], None)));
    assert!(
        listed.contains("Status\tactive\t\tworkflow,default"),
        "{listed}"
    );
    assert!(
        listed.contains("Status/Wartet\ton_hold\tw\tnote"),
        "{listed}"
    );

    let added = json_out(&server.samu(&["add", "Dach", "--format", "json"], None));
    let id = added[0]["id"].as_str().unwrap().to_string();
    let state = |args: &[&str]| {
        let mut all = vec!["state", id.as_str()];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--format", "json"]);
        json_out(&server.samu(&all, None))[0]["state"].clone()
    };
    assert_eq!(state(&["--next"]), "In Arbeit");
    assert_eq!(state(&["w", "--note", "Angebot angefragt"]), "Wartet");
    let all = json_out(&server.samu(&["list", "--format", "json"], None));
    assert_eq!(all[0]["state"], "Wartet", "{all:#}");

    let available = json_out(&server.samu(&["list", "--available", "--format", "json"], None));
    assert!(
        available.as_array().unwrap().is_empty(),
        "waiting is on hold: {available:#}"
    );

    assert_eq!(state(&["--next"]), "", "after the last state comes none");
    let available = json_out(&server.samu(&["list", "--available", "--format", "json"], None));
    assert_eq!(available.as_array().unwrap().len(), 1);

    let unknown = server.samu(&["state", &id, "Fertig"], None);
    assert_eq!(code(&unknown), 1);
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("In Arbeit, Wartet"));

    assert_eq!(
        code(&server.samu(&["done", &id, "--note", "dicht"], None)),
        0
    );
    let log = json_out(&server.samu(&["log", &id, "--format", "json"], None));
    let kinds: Vec<&str> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["state", "state", "state", "completed"]);
    assert_eq!(log[1]["note"], "Angebot angefragt");
    assert_eq!(log[3]["note"], "dicht");
    assert_eq!(log[3]["device"], "test");
}

/// `samu tag rename|move|delete`: a tag moves under another but never under
/// its own child; a tag with children stays; a deleted tag comes off the
/// task that carried it.
#[test]
fn tags_are_renamed_moved_and_deleted() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let list = || stdout(&ok(server.samu(&["tag", "list", "--format", "tsv"], None)));
    ok(server.samu(&["tag", "add", "Orte"], None));
    ok(server.samu(&["tag", "add", "Telefon"], None));
    ok(server.samu(&["tag", "move", "Telefon", "--parent", "Orte"], None));
    assert!(list().contains("\tOrte/Telefon\t"), "{}", list());
    let cycle = server.samu(&["tag", "move", "Orte", "--parent", "Telefon"], None);
    assert_eq!(code(&cycle), 1);
    ok(server.samu(&["tag", "rename", "Telefon", "Anrufen"], None));
    assert!(list().contains("\tOrte/Anrufen\t"), "{}", list());
    assert_eq!(code(&server.samu(&["tag", "delete", "Orte"], None)), 1);
    ok(server.samu(&["tag", "move", "Anrufen", "--top"], None));
    assert!(list().contains("\tAnrufen\t"), "{}", list());

    ok(server.samu(
        &["tag", "add", "Status", "--exclusive", "--default-workflow"],
        None,
    ));
    ok(server.samu(&["tag", "add", "Wartet", "--parent", "Status"], None));
    let added = json_out(&server.samu(&["add", "Dach", "--format", "json"], None));
    let id = added[0]["id"].as_str().unwrap().to_string();
    ok(server.samu(&["state", &id, "Wartet"], None));
    let tags = || {
        let task = json_out(&server.samu(&["show", &id, "--format", "json"], None));
        task[0]["object"]["tags"].as_array().map_or(0, Vec::len)
    };
    assert_eq!(tags(), 1, "the probe must find the tag first");
    ok(server.samu(&["tag", "delete", "Wartet"], None));
    assert!(!list().contains("Wartet"), "{}", list());
    assert_eq!(tags(), 0);
}

/// ADR 0030: reminders are set on a task, listed, and deleted like any
/// object; a reminder on a tag is the server's refusal.
#[test]
fn reminders_are_set_listed_and_deleted() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Steuer", "--format", "json"], None));
    let task_id = task[0]["id"].as_str().unwrap().to_string();
    let other = json_out(&server.samu(&["add", "Anderes", "--format", "json"], None));
    let other_id = other[0]["id"].as_str().unwrap().to_string();

    let before = json_out(&server.samu(
        &["remind", &task_id, "--before", "2h", "--format", "json"],
        None,
    ));
    let before_id = before[0]["id"].as_str().unwrap().to_string();
    let at = json_out(&server.samu(
        &[
            "remind",
            &task_id,
            "--at",
            "2026-11-20T07:30:00Z",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(at[0]["anchor"], "at");
    json_out(&server.samu(
        &["remind", &other_id, "--of", "planned", "--format", "json"],
        None,
    ));

    // Asked of the server, not of what `remind` printed.
    let shown = json_out(&server.samu(&["show", &before_id, "--format", "json"], None));
    assert_eq!(shown[0]["kind"], "reminder");
    assert_eq!(shown[0]["object"]["owner"], task_id.as_str());
    assert_eq!(shown[0]["object"]["before"], "PT2H");

    let all = json_out(&server.samu(&["reminders", "--format", "json"], None));
    assert_eq!(all.as_array().unwrap().len(), 3);
    let mine = json_out(&server.samu(&["reminders", &task_id, "--format", "json"], None));
    let whens: Vec<&str> = mine
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["when"].as_str().unwrap())
        .collect();
    assert_eq!(whens, ["PT2H before due", "2026-11-20T07:30:00Z"]);
    assert!(
        mine.as_array()
            .unwrap()
            .iter()
            .all(|r| r["title"] == "Steuer")
    );

    let plain = stdout(&server.samu(&["reminders", &task_id], None));
    assert!(
        plain
            .lines()
            .any(|l| l.contains("PT2H before due") && l.ends_with("Steuer")),
        "{plain}"
    );

    // Not a length of time: the command line's own error, nothing sent.
    assert_eq!(
        code(&server.samu(&["remind", &task_id, "--before", "bald"], None)),
        1
    );

    assert_eq!(code(&server.samu(&["delete", &before_id], None)), 0);
    let mine = json_out(&server.samu(&["reminders", &task_id, "--format", "json"], None));
    assert_eq!(mine.as_array().unwrap().len(), 1);

    let session = json_out(&server.samu(&["session", "--format", "json"], None));
    assert_eq!(session[0]["remind_time"], "09:00:00");
}

/// ADR 0031: `samu pair` makes a code after the password once more,
/// `samu login --code` on another device trades it once.
#[test]
fn a_pairing_code_signs_in_another_device_once() {
    let server = signed_in_server();
    assert_eq!(
        code(&server.samu(
            &["pair", "pixel", "--password-stdin"],
            Some("wrong password")
        )),
        6,
        "the session alone is not enough"
    );
    let made = json_out(&server.samu(
        &["pair", "pixel", "--password-stdin", "--format", "json"],
        Some(PASSWORD),
    ));
    let pairing = made[0]["code"].as_str().unwrap().to_string();
    assert!(
        made[0]["uri"]
            .as_str()
            .unwrap()
            .starts_with("samu-pair:?server=http")
    );
    assert_eq!(made[0]["device"], "pixel");

    // Another device: a state directory of its own, no session yet.
    let phone = server.dir.join("phone");
    let other = |args: &[&str]| run_samu(&server.url, &phone, args, None);
    assert_eq!(code(&other(&["session"])), 6, "not signed in yet");
    let paired = json_out(&other(&["login", "--code", &pairing, "--format", "json"]));
    assert_eq!(paired[0]["device"], "pixel");
    let session = json_out(&other(&["session", "--format", "json"]));
    assert_eq!(session[0]["device"], "pixel");
    assert_eq!(code(&other(&["login", "--code", &pairing])), 6, "once");
}

/// ADR 0155: `samu focus` narrows `list` and `projects` here, inside the
/// scope; `--focus` and `--no-focus` go around the chosen one; `--widen`
/// clears it; an unknown name is exit 3.
#[test]
fn a_focus_narrows_list_and_projects_and_widens() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let project = |id: &str, title: &str| {
        format!(
            r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"{title}","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
        )
    };
    let haus = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c81";
    let garten = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c82";
    ok(server.samu(&["apply", "-"], Some(&project(haus, "Haus"))));
    ok(server.samu(&["apply", "-"], Some(&project(garten, "Garten"))));
    ok(server.samu(&["tag", "add", "IT"], None));
    ok(server.samu(&["add", "Kabel ziehen @IT", "--project", haus], None));
    ok(server.samu(&["add", "Dach decken", "--project", haus], None));
    ok(server.samu(&["add", "Rasen mähen", "--project", garten], None));
    ok(server.samu(&["add", "Milch"], None));
    let titles = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--format", "json"];
        all.extend_from_slice(args);
        let rows = json_out(&ok(server.samu(&all, None)));
        let mut titles: Vec<String> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    // The probe that must find something: everything before a focus.
    assert_eq!(titles(&[]).len(), 4, "{:?}", titles(&[]));
    assert!(stdout(&ok(server.samu(&["focus"], None))).is_empty());

    let set = json_out(&ok(
        server.samu(&["focus", "Haus", "--format", "json"], None)
    ));
    assert_eq!(set[0]["kind"], "project");
    assert_eq!(set[0]["title"], "Haus");
    assert_eq!(titles(&[]), vec!["Dach decken", "Kabel ziehen"]);
    let shown = json_out(&ok(server.samu(&["focus", "--format", "json"], None)));
    assert_eq!(shown[0]["id"], haus);
    assert_eq!(titles(&["--focus", "tag:IT"]), vec!["Kabel ziehen"]);
    assert_eq!(titles(&["--no-focus"]).len(), 4);
    let projects = json_out(&ok(server.samu(&["projects", "--format", "json"], None)));
    let names: Vec<&str> = projects
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["title"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Haus"]);

    ok(server.samu(&["focus", "--widen"], None));
    assert_eq!(titles(&[]).len(), 4);
    assert_eq!(code(&server.samu(&["focus", "Nirgends"], None)), 3);
    assert_eq!(
        code(&server.samu(&["list", "--focus", "Nirgends"], None)),
        3
    );
}

/// ADR 0035: `samu scope` makes, changes, chooses and deletes a scope;
/// `list` and `projects` go through the chosen one, `--no-scope` around it,
/// and what is due outside comes as a hint on stderr. An unknown scope is
/// exit 3.
#[test]
fn a_scope_is_made_chosen_and_narrows_list_and_projects() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let project = |id: &str, title: &str| {
        format!(
            r#"{{"op":"create","object":"{id}","kind":"project","value":{{"id":"{id}","created":"2026-11-07T08:00:00Z","modified":"2026-11-07T08:00:00Z","title":"{title}","kind":"parallel","status":"active","flagged":false,"position":0}},"hlc":{{"wall":1,"counter":0,"device":"test"}}}}"#
        )
    };
    let haus = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b81";
    let garten = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6b82";
    ok(server.samu(&["apply", "-"], Some(&project(haus, "Haus"))));
    ok(server.samu(&["apply", "-"], Some(&project(garten, "Garten"))));
    ok(server.samu(&["tag", "add", "IT"], None));
    ok(server.samu(&["add", "Kabel ziehen @IT", "--project", haus], None));
    ok(server.samu(
        &["add", "Server patchen @IT d:2000-01-01", "--project", haus],
        None,
    ));
    ok(server.samu(&["add", "Rasen mähen", "--project", garten], None));
    ok(server.samu(&["add", "Milch"], None));
    let titles = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--format", "json"];
        all.extend_from_slice(args);
        let rows = json_out(&server.samu(&all, None));
        let mut titles: Vec<String> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    // The probe that must find something: every task before a scope.
    assert_eq!(titles(&[]).len(), 4, "{:?}", titles(&[]));

    let made = json_out(&server.samu(
        &[
            "scope", "add", "Ohne IT", "--except", "tag:IT", "--format", "json",
        ],
        None,
    ));
    assert!(made[0]["id"].is_string());
    ok(server.samu(&["scope", "use", "ohne it"], None));
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);
    let out = ok(server.samu(&["list"], None));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("1 due outside the scope"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(titles(&["--no-scope"]).len(), 4);

    ok(server.samu(&["scope", "mode", "Ohne IT", "only"], None));
    ok(server.samu(&["scope", "rename", "Ohne IT", "Nur IT"], None));
    // ADR 0043 §1: with `only`, the inbox only when ticked.
    assert_eq!(titles(&[]), vec!["Kabel ziehen", "Server patchen"]);
    ok(server.samu(&["scope", "inbox", "Nur IT", "on"], None));
    assert_eq!(titles(&[]), vec!["Kabel ziehen", "Milch", "Server patchen"]);
    ok(server.samu(&["scope", "member", "remove", "Nur IT", "IT"], None));
    ok(server.samu(&["scope", "member", "add", "Nur IT", "Garten"], None));
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);
    let projects = json_out(&server.samu(&["projects", "--format", "json"], None));
    let names: Vec<&str> = projects
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["title"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Garten"]);

    // ADR 0043 §2/§3: a filter in the search language, AND the members.
    ok(server.samu(&["scope", "filter", "Nur IT", "#inbox ~ohne"], None));
    assert_eq!(titles(&[]), vec!["Milch"]);
    let filter = json_out(&server.samu(&["scope", "filter", "Nur IT", "--format", "json"], None));
    assert_eq!(filter[0]["filter"], "#Inbox ~ohne");
    assert_eq!(filter[0]["chips"][0]["value"], "inbox");
    // ADR 0056 §4: `prio:-` is `prio:ohne`; nobody here has one.
    ok(server.samu(&["scope", "filter", "Nur IT", "#inbox prio:-"], None));
    assert_eq!(titles(&[]), vec!["Milch"]);
    ok(server.samu(&["scope", "filter", "Nur IT", "#inbox prio:a"], None));
    assert!(titles(&[]).is_empty());
    // ADR 0054 §8: the property chip, read by samu-core as the web reads
    // it; nobody here has a `jira`, so it hides both and its negation none.
    ok(server.samu(&["scope", "filter", "Nur IT", "prop:Jira"], None));
    assert!(titles(&[]).is_empty());
    let filter = json_out(&server.samu(&["scope", "filter", "Nur IT", "--format", "json"], None));
    assert_eq!(filter[0]["filter"], "prop:jira");
    ok(server.samu(&["scope", "filter", "Nur IT", "-prop:jira=HAUS-1"], None));
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);
    // ADR 0105 §3: English keys and values, kept in German.
    ok(server.samu(&["scope", "filter", "Nur IT", "is:open prio:none"], None));
    let filter = json_out(&server.samu(&["scope", "filter", "Nur IT", "--format", "json"], None));
    assert_eq!(filter[0]["filter"], "ist:offen prio:ohne");
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);
    ok(server.samu(&["scope", "filter", "Nur IT", "-#Inbox"], None));
    assert_eq!(titles(&[]), vec!["Rasen mähen"]);
    // ADR 0121: `oder` starts a group; a task meets one group.
    ok(server.samu(
        &["scope", "filter", "Nur IT", "#inbox prio:a oder -#Inbox"],
        None,
    ));
    assert_eq!(titles(&[]), vec!["Rasen mähen"]);
    ok(server.samu(&["scope", "filter", "Nur IT", "#inbox oder -#Inbox"], None));
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);
    ok(server.samu(
        &[
            "scope",
            "filter",
            "Nur IT",
            "oder #inbox prio:a or -#Inbox oder",
        ],
        None,
    ));
    let filter = json_out(&server.samu(&["scope", "filter", "Nur IT", "--format", "json"], None));
    assert_eq!(filter[0]["filter"], "#Inbox prio:a oder -#Inbox");
    assert!(filter[0]["chips"][1].get("group").is_none());
    assert_eq!(filter[0]["chips"][2]["group"], 1);
    assert_ne!(
        code(&server.samu(&["scope", "filter", "Nur IT", "fällig:bald"], None)),
        0
    );
    assert_ne!(
        code(&server.samu(&["scope", "filter", "Nur IT", "Milch"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["scope", "filter", "Nur IT", "@Nichts"], None)),
        3
    );
    assert_eq!(
        titles(&[]),
        vec!["Rasen mähen"],
        "a refused filter changes nothing"
    );
    ok(server.samu(&["scope", "filter", "Nur IT", "--clear"], None));
    assert_eq!(titles(&[]), vec!["Milch", "Rasen mähen"]);

    // ADR 0043 §6: a capture while the scope is chosen gets its project and
    // tags, unless the line names its own or --no-scope says so.
    ok(server.samu(
        &[
            "scope",
            "capture",
            "Nur IT",
            "--project",
            "Garten",
            "--tag",
            "IT",
        ],
        None,
    ));
    let capture = json_out(&server.samu(&["scope", "capture", "Nur IT", "--format", "json"], None));
    assert_eq!(
        (capture[0]["project"].as_str(), capture[0]["tags"].as_str()),
        (Some("Garten"), Some("IT"))
    );
    let made = json_out(&server.samu(
        &["add", "Zaun streichen", "--dry-run", "--format", "json"],
        None,
    ));
    assert_eq!(made[0]["task"]["project"], garten, "{made}");
    assert_eq!(
        made[0]["task"]["tags"].as_array().map(Vec::len),
        Some(1),
        "{made}"
    );
    let made = json_out(&server.samu(
        &[
            "add",
            "Zaun streichen",
            "--dry-run",
            "--no-scope",
            "--format",
            "json",
        ],
        None,
    ));
    assert!(made[0]["task"]["project"].is_null(), "{made}");
    ok(server.samu(&["scope", "capture", "Nur IT", "--clear"], None));
    let made = json_out(&server.samu(
        &["add", "Zaun streichen", "--dry-run", "--format", "json"],
        None,
    ));
    assert!(made[0]["task"]["project"].is_null(), "{made}");

    let list = stdout(&ok(server.samu(&["scope", "list", "--format", "tsv"], None)));
    assert!(
        list.contains("*\t") && list.contains("Nur IT\tonly\tinbox\tGarten"),
        "{list}"
    );
    let shown = json_out(&server.samu(&["scope", "show", "Nur IT", "--format", "json"], None));
    assert_eq!(shown[0]["kind"], "project");

    assert_eq!(code(&server.samu(&["list", "--scope", "Keiner"], None)), 3);
    assert_eq!(
        code(&server.samu(&["scope", "add", "x", "--only", "Nichts"], None)),
        3
    );
    assert_eq!(code(&server.samu(&["scope", "add", "x"], None)), 2);

    // ADR 0043 §7: a schedule, and a device that follows it.
    ok(server.samu(&["scope", "schedule", "Nur IT", "mo-so 00:00-00:00"], None));
    let windows =
        json_out(&server.samu(&["scope", "schedule", "Nur IT", "--format", "json"], None));
    assert_eq!(windows[0]["window"], "mo,di,mi,do,fr,sa,so 00:00-00:00");
    let now = json_out(&server.samu(&["scope", "now", "--format", "json"], None));
    assert_eq!(now[0]["title"], "Nur IT", "{now}");
    ok(server.samu(&["scope", "use", "--none"], None));
    assert_eq!(titles(&[]).len(), 4, "the probe: nothing chosen");
    ok(server.samu(&["scope", "use", "auto"], None));
    assert_eq!(
        titles(&[]),
        vec!["Milch", "Rasen mähen"],
        "the schedule chose Nur IT"
    );
    assert_ne!(
        code(&server.samu(&["scope", "schedule", "Nur IT", "xx 08:00-09:00"], None)),
        0
    );
    ok(server.samu(&["scope", "schedule", "Nur IT", "--clear"], None));
    assert_eq!(titles(&[]).len(), 4, "no window holds now");

    ok(server.samu(&["scope", "delete", "Nur IT"], None));
    assert_eq!(titles(&[]).len(), 4, "the deleted scope no longer narrows");
    assert!(
        stdout(&ok(server.samu(&["scope", "list"], None)))
            .trim()
            .is_empty()
    );
}

/// ADR 0036: projects and folders are made and renamed here; deleting a
/// project sends its tasks to the inbox or into another project, a dry run
/// writes nothing, a folder hands its projects up, and a choice for the
/// tasks of something that is no project is exit 1.
#[test]
fn projects_and_folders_are_made_renamed_and_deleted() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let made = |args: &[&str]| {
        let out = json_out(&ok(server.samu(args, None)));
        out[0]["id"].as_str().unwrap().to_string()
    };
    let home = made(&["folder", "add", "Haus", "--format", "json"]);
    let garden = made(&[
        "folder", "add", "Garten", "--parent", "Haus", "--format", "json",
    ]);
    let folders = stdout(&ok(
        server.samu(&["folder", "list", "--format", "tsv"], None)
    ));
    assert!(folders.contains("\tHaus/Garten\t"), "{folders}");
    ok(server.samu(&["folder", "rename", "Garten", "Beete"], None));

    let old = made(&[
        "project", "add", "Rasen", "--folder", "Beete", "--format", "json",
    ]);
    let new = made(&["project", "add", "Hecke", "--format", "json"]);
    ok(server.samu(&["project", "rename", &old, "Wiese"], None));
    ok(server.samu(&["add", "Mähen", "--project", &old], None));
    ok(server.samu(&["add", "Vertikutieren", "--project", &old], None));

    let in_project = |id: &str| {
        let list = json_out(&ok(
            server.samu(&["list", "--project", id, "--format", "json"], None)
        ));
        list.as_array().unwrap().len()
    };
    assert_eq!(in_project(&old), 2, "the probe finds both");
    let dry = json_out(&ok(server.samu(
        &[
            "delete",
            &old,
            "--tasks",
            "Hecke",
            "--dry-run",
            "--format",
            "json",
        ],
        None,
    )));
    assert_eq!(dry[0]["moved"], 2, "{dry:#}");
    assert_eq!(in_project(&old), 2, "a dry run writes nothing");
    ok(server.samu(&["delete", &old, "--tasks", "Hecke"], None));
    assert_eq!(in_project(&new), 2);

    let wrong = server.samu(&["delete", &home, "--tasks", "inbox"], None);
    assert_eq!(
        code(&wrong),
        1,
        "{}",
        String::from_utf8_lossy(&wrong.stderr)
    );

    let third = made(&[
        "project", "add", "Teich", "--folder", "Beete", "--format", "json",
    ]);
    ok(server.samu(&["delete", &garden], None));
    let shown = json_out(&ok(server.samu(&["show", &third, "--format", "json"], None)));
    assert_eq!(shown[0]["object"]["folder"], home.as_str(), "{shown:#}");

    ok(server.samu(&["delete", &new], None));
    let inbox = json_out(&ok(server.samu(&["list", "--format", "json"], None)));
    assert_eq!(inbox.as_array().unwrap().len(), 2, "{inbox:#}");
}

/// ADR 0126: `samu project from-task` makes a project of a task with its
/// children, into a chosen folder; the task stays with the prefix, or its
/// title with `--keep-title`; a dry run writes nothing; a task with a
/// repetition is exit 1.
#[test]
fn a_task_becomes_a_project() {
    let server = signed_in_server();
    let made = |args: &[&str]| {
        let out = json_out(&server.samu(args, None));
        out[0]["id"].as_str().unwrap().to_string()
    };
    made(&["folder", "add", "Haus", "--format", "json"]);
    let group = made(&["add", "Umzug", "--format", "json"]);
    made(&["add", "Kartons", "--parent", &group, "--format", "json"]);
    made(&["add", "Möbelwagen", "--parent", &group, "--format", "json"]);

    let dry = json_out(&server.samu(
        &[
            "project",
            "from-task",
            &group,
            "--dry-run",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(dry[0]["moved"], 3, "{dry:#}");
    assert!(dry[0]["seq"].is_null(), "{dry:#}");
    let projects = |title: &str| {
        let list = json_out(&server.samu(&["projects", "--format", "json"], None));
        list.as_array()
            .unwrap()
            .iter()
            .filter(|p| p.to_string().contains(title))
            .count()
    };
    assert_eq!(projects("Umzug"), 0, "a dry run writes nothing");

    let made_project = json_out(&server.samu(
        &[
            "project",
            "from-task",
            &group,
            "--folder",
            "Haus",
            "--format",
            "json",
        ],
        None,
    ));
    let project = made_project[0]["id"].as_str().unwrap().to_string();
    assert_eq!(projects("Umzug"), 1, "the probe finds it");
    let inside = json_out(&server.samu(&["list", "--project", &project, "--format", "json"], None));
    let titles: Vec<String> = inside
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(titles.contains(&"Notizen: Umzug".to_string()), "{titles:?}");
    assert!(titles.contains(&"Kartons".to_string()), "{titles:?}");
    let shown = json_out(&server.samu(&["show", &project, "--format", "json"], None));
    assert!(shown[0]["object"]["folder"].is_string(), "{shown:#}");

    let plain = made(&["add", "Keller", "--format", "json"]);
    json_out(&server.samu(
        &[
            "project",
            "from-task",
            &plain,
            "--keep-title",
            "--format",
            "json",
        ],
        None,
    ));
    let shown = json_out(&server.samu(&["show", &plain, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["title"], "Keller", "{shown:#}");

    let repeating = made(&["add", "Gießen", "--format", "json"]);
    assert_eq!(
        code(&server.samu(
            &[
                "set",
                &repeating,
                "repeat",
                r#"{"rule":"FREQ=DAILY","mode":"fixed"}"#
            ],
            None
        )),
        0
    );
    let refused = server.samu(&["project", "from-task", &repeating], None);
    assert_eq!(
        code(&refused),
        1,
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
}

/// ADR 0059, 0060: icons on projects and folders, a colour on a scope; set,
/// printed back, cleared; a wrong colour is a usage error.
#[test]
fn icons_and_a_scope_colour_are_set_and_cleared() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let made = |args: &[&str]| {
        let out = json_out(&ok(server.samu(args, None)));
        out[0]["id"].as_str().unwrap().to_string()
    };
    let folder = made(&["folder", "add", "Haus", "--format", "json"]);
    let project = made(&["project", "add", "Garten", "--format", "json"]);
    ok(server.samu(&["folder", "icon", "Haus", "🏠"], None));
    ok(server.samu(&["project", "icon", &project, "🌻"], None));
    let shown = |id: &str| {
        json_out(&ok(server.samu(&["show", id, "--format", "json"], None)))[0]["object"].clone()
    };
    assert_eq!(shown(&folder)["icon"], "🏠");
    assert_eq!(shown(&project)["icon"], "🌻");
    let printed = stdout(&ok(
        server.samu(&["project", "icon", &project, "--format", "tsv"], None)
    ));
    assert_eq!(printed.trim(), "🌻");
    ok(server.samu(&["project", "icon", &project, "--clear"], None));
    assert!(shown(&project).get("icon").is_none());

    ok(server.samu(&["scope", "add", "wrk", "--only", "Haus"], None));
    ok(server.samu(&["scope", "color", "wrk", "blue"], None));
    let list = json_out(&ok(
        server.samu(&["scope", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["color"], "blue", "{list:#}");
    let wrong = server.samu(&["scope", "color", "wrk", "black"], None);
    assert_eq!(
        code(&wrong),
        2,
        "{}",
        String::from_utf8_lossy(&wrong.stderr)
    );
    ok(server.samu(&["scope", "color", "wrk", "--clear"], None));
    let printed = json_out(&ok(
        server.samu(&["scope", "color", "wrk", "--format", "json"], None)
    ));
    assert!(printed[0]["color"].is_null(), "{printed:#}");
}

/// ADR 0037: a project moves into a folder and becomes a single-action
/// list on hold; a folder never goes below itself (exit 1); an empty
/// folder is listed.
#[test]
fn projects_and_folders_move_and_projects_are_set() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let made = |args: &[&str]| {
        let out = json_out(&ok(server.samu(args, None)));
        out[0]["id"].as_str().unwrap().to_string()
    };
    made(&["folder", "add", "GTD", "--format", "json"]);
    made(&["folder", "add", "Haus", "--format", "json"]);
    made(&[
        "folder", "add", "Garten", "--parent", "Haus", "--format", "json",
    ]);
    let project = made(&["project", "add", "Sammelsurium", "--format", "json"]);
    let folders = stdout(&ok(
        server.samu(&["folder", "list", "--format", "tsv"], None)
    ));
    assert!(
        folders.contains("\tGTD\t"),
        "the empty folder is listed: {folders}"
    );

    ok(server.samu(&["project", "move", &project, "--folder", "GTD"], None));
    ok(server.samu(
        &[
            "project",
            "set",
            &project,
            "--kind",
            "single-actions",
            "--status",
            "on-hold",
            "--review",
            "2w",
        ],
        None,
    ));
    let shown = json_out(&ok(
        server.samu(&["show", &project, "--format", "json"], None)
    ));
    let object = &shown[0]["object"];
    let gtd = stdout(&ok(
        server.samu(&["folder", "list", "--format", "json"], None)
    ));
    let gtd: serde_json::Value = serde_json::from_str(&gtd).unwrap();
    let gtd_id = gtd
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "GTD")
        .unwrap()["id"]
        .clone();
    assert_eq!(object["folder"], gtd_id, "{object:#}");
    assert_eq!(object["kind"], "single_actions");
    assert_eq!(object["status"], "on_hold");
    assert_eq!(object["review_interval"], "P2W");

    ok(server.samu(&["project", "set", &project, "--status", "completed"], None));
    let shown = json_out(&ok(
        server.samu(&["show", &project, "--format", "json"], None)
    ));
    assert!(shown[0]["object"]["completed_at"].is_string(), "{shown:#}");
    ok(server.samu(&["project", "set", &project, "--status", "active"], None));
    let shown = json_out(&ok(
        server.samu(&["show", &project, "--format", "json"], None)
    ));
    assert!(
        shown[0]["object"].get("completed_at").is_none(),
        "{shown:#}"
    );

    let cycle = server.samu(&["folder", "move", "Haus", "--parent", "Garten"], None);
    assert_eq!(
        code(&cycle),
        1,
        "{}",
        String::from_utf8_lossy(&cycle.stderr)
    );
    ok(server.samu(&["folder", "move", "Garten", "--top"], None));
    ok(server.samu(&["folder", "move", "Haus", "--parent", "Garten"], None));
    let folders = stdout(&ok(
        server.samu(&["folder", "list", "--format", "tsv"], None)
    ));
    assert!(folders.contains("\tGarten/Haus\t"), "{folders}");
    let nothing = server.samu(&["project", "set", &project], None);
    assert_eq!(code(&nothing), 1);
}

/// ADR 0039: an agent signs in as one, comments and attaches; the server
/// records it as the author, and the file comes back as it went up.
#[test]
fn an_agent_comments_and_attaches_a_file() {
    let server = Server::start(true);
    let login = server.samu(&["login", "--agent", "--password-stdin"], Some(PASSWORD));
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    assert!(String::from_utf8_lossy(&login.stderr).contains("(agent)"));
    let session = json_out(&server.samu(&["session", "--format", "json"], None));
    assert_eq!(session[0]["kind"], "agent");

    let task = json_out(&server.samu(&["add", "Tafel", "--format", "json"], None));
    let task_id = task[0]["id"].as_str().unwrap().to_string();
    let first = json_out(&server.samu(
        &["comment", &task_id, "Erster Stand", "--format", "json"],
        None,
    ));
    let first_id = first[0]["id"].as_str().unwrap().to_string();
    json_out(&server.samu(
        &["comment", &task_id, "-", "--format", "json"],
        Some("Zweiter\nmit zwei Zeilen"),
    ));
    // Empty text is the command line's own error.
    assert_eq!(code(&server.samu(&["comment", &task_id, " "], None)), 1);

    // Asked of the server: the author is the session's.
    let shown = json_out(&server.samu(&["show", &first_id, "--format", "json"], None));
    assert_eq!(shown[0]["kind"], "comment");
    assert_eq!(
        shown[0]["object"]["created_by"],
        serde_json::json!({"device": "test", "kind": "agent"})
    );
    let listed = json_out(&server.samu(&["comments", &task_id, "--format", "json"], None));
    let bodies: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["body"].as_str().unwrap())
        .collect();
    assert_eq!(bodies, ["Erster Stand", "Zweiter\nmit zwei Zeilen"]);
    assert_eq!(listed[0]["author"], "test (agent)");

    // A file on the task and one on the first comment.
    let file = server.dir.join("tafel.png");
    let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
    std::fs::write(&file, &bytes).unwrap();
    let attached = json_out(&server.samu(
        &[
            "attach",
            &task_id,
            file.to_str().unwrap(),
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(attached[0]["media_type"], "image/png");
    assert_eq!(attached[0]["size"], 300_000);
    let hash = attached[0]["blob"].as_str().unwrap().to_string();
    let note = server.dir.join("memo.webm");
    std::fs::write(&note, b"not really sound").unwrap();
    json_out(&server.samu(
        &[
            "attach",
            &task_id,
            note.to_str().unwrap(),
            "--to-comment",
            &first_id,
            "--name",
            "Sprachnotiz",
            "--format",
            "json",
        ],
        None,
    ));
    // A comment of another task is refused.
    let other = json_out(&server.samu(&["add", "Anderes", "--format", "json"], None));
    let other_id = other[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        code(&server.samu(
            &[
                "attach",
                &other_id,
                note.to_str().unwrap(),
                "--to-comment",
                &first_id
            ],
            None
        )),
        1
    );

    let all = json_out(&server.samu(&["attachments", &task_id, "--format", "json"], None));
    let names: Vec<(&str, &str)> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["name"].as_str().unwrap(),
                a["media_type"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [("tafel.png", "image/png"), ("Sprachnotiz", "audio/webm")]
    );
    let listed = json_out(&server.samu(&["comments", &task_id, "--format", "json"], None));
    assert_eq!(listed[0]["attachments"], 1);

    // The file comes back unchanged, to stdout and to a file.
    let fetched = server.samu(&["blob", "get", &hash], None);
    assert_eq!(code(&fetched), 0);
    assert!(fetched.stdout == bytes, "the file came back changed");
    let copy = server.dir.join("copy.png");
    assert_eq!(
        code(&server.samu(&["blob", "get", &hash, "-o", copy.to_str().unwrap()], None)),
        0
    );
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    let missing = "0".repeat(64);
    assert_eq!(code(&server.samu(&["blob", "get", &missing], None)), 3);
}

/// ADR 0045: `samu forecast` shows what the server computes, each row with
/// its reason; `samu settings` shows and sets the account's settings, and
/// Forecast follows them.
#[test]
fn forecast_follows_the_settings() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["add", "Steuer abschicken ! d:morgen"], None));
    ok(server.samu(&["add", "Milch"], None));
    let rows = |server: &Server| -> Vec<(String, String, String)> {
        let rows = json_out(&server.samu(&["forecast", "--format", "json"], None));
        rows.as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["section"].as_str().unwrap().to_owned(),
                    r["why"].as_str().unwrap().to_owned(),
                    r["title"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let got = rows(&server);
    // Flagged and due tomorrow: under Markiert and on its day.
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].0, "markiert");
    assert_eq!(
        (got[1].1.as_str(), got[1].2.as_str()),
        ("fällig", "Steuer abschicken")
    );

    let shown = json_out(&server.samu(&["settings", "--format", "json"], None));
    let value = |key: &str| {
        shown
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .map(|r| r["value"].as_str().unwrap().to_owned())
    };
    assert_eq!(value("forecast-days").as_deref(), Some("7"));
    assert_eq!(value("forecast-flagged").as_deref(), Some("on"));
    ok(server.samu(&["settings", "set", "forecast-flagged", "off"], None));
    let got = rows(&server);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].1, "fällig");
    assert_ne!(
        code(&server.samu(&["settings", "set", "forecast-days", "0"], None)),
        0
    );
    assert_ne!(
        code(&server.samu(&["settings", "set", "farbe", "rot"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["settings", "set", "forecast-tag", "Nichts"], None)),
        3
    );

    // ADR 0021 §6: how a group that is a hit starts.
    assert_eq!(value("hit-children").as_deref(), Some("open"));
    ok(server.samu(&["settings", "set", "hit-children", "folded"], None));
    let again = json_out(&server.samu(&["settings", "--format", "json"], None));
    assert!(
        again
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == "hit-children" && r["value"] == "folded")
    );
    assert_eq!(
        code(&server.samu(&["settings", "set", "hit-children", "halb"], None)),
        1
    );

    // ADR 0079 §2: the key bindings as one JSON object.
    assert_eq!(value("keys").as_deref(), Some("{}"));
    ok(server.samu(
        &[
            "settings",
            "set",
            "keys",
            r#"{"complete":"y","delete":null}"#,
        ],
        None,
    ));
    let shown = json_out(&server.samu(&["settings", "--format", "json"], None));
    let keys = shown
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "keys")
        .map(|r| r["value"].as_str().unwrap().to_owned());
    assert_eq!(keys.as_deref(), Some(r#"{"complete":"y","delete":null}"#));
    assert_eq!(
        code(&server.samu(&["settings", "set", "keys", r#"{"complete":5}"#], None)),
        1
    );
    ok(server.samu(&["settings", "set", "keys", "{}"], None));
}

/// ADR 0083 §2: as JSON a Forecast row carries what `list` shows of the
/// task and says which section it stands in; plain stays as it was.
#[test]
fn forecast_json_carries_what_a_widget_draws() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["project", "add", "Garten"], None));
    ok(server.samu(&["add", "Rasen mähen #Garten !A d:morgen @draußen"], None));
    let rows = json_out(&server.samu(&["forecast", "--format", "json"], None));
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "Rasen mähen")
        .unwrap();
    assert_eq!(row["kind"], "task");
    assert_eq!(row["section_kind"], "day");
    assert_eq!(row["day"], row["section"]);
    assert_eq!(row["project"], "Garten");
    assert_eq!(row["priority"], "A");
    assert_eq!(row["tags"], "@draußen");
    assert_eq!(row["due"], "soon");
    assert!(
        row["due_text"]
            .as_str()
            .unwrap()
            .starts_with(row["day"].as_str().unwrap())
    );

    let plain = ok(server.samu(&["forecast"], None));
    let plain = String::from_utf8_lossy(&plain.stdout);
    assert!(plain.contains("Rasen mähen"), "{plain}");
    assert!(!plain.contains("Garten"), "{plain}");
}

/// ADR 0047 §10: a task with a time stands in its day by that time, before
/// the ones without, and says the time: `at` as JSON, after the date in the
/// columns.
#[test]
fn forecast_puts_a_task_with_a_time_in_its_place() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    // Added in the other order: the position would put them the other way.
    ok(server.samu(&["add", "Ohne Zeit p:morgen"], None));
    ok(server.samu(&["add", "Abends d:morgen 17:00"], None));
    ok(server.samu(&["add", "Morgens p:morgen 09:00"], None));
    let rows = json_out(&server.samu(&["forecast", "--format", "json"], None));
    let rows: Vec<&serde_json::Value> = rows
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["section_kind"] == "day")
        .collect();
    let titles: Vec<&str> = rows.iter().map(|r| r["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Morgens", "Abends", "Ohne Zeit"]);
    let at = |n: usize| rows[n]["at"].as_str().map(str::to_owned);
    assert!(
        at(0).is_some_and(|t| t.len() == 5 && t.contains(':')),
        "{rows:?}"
    );
    assert!(at(0) < at(1), "{rows:?}");
    assert!(rows[2]["at"].is_null(), "{rows:?}");
    // As JSON the date stays a date.
    assert_eq!(rows[0]["date"], rows[0]["day"]);

    let plain = ok(server.samu(&["forecast", "--format", "tsv"], None));
    let plain = String::from_utf8_lossy(&plain.stdout);
    let day = rows[0]["day"].as_str().unwrap();
    let line = plain.lines().find(|l| l.contains("Morgens")).unwrap();
    assert!(
        line.contains(&format!("{day} {}", at(0).unwrap())),
        "{plain}"
    );
    let line = plain.lines().find(|l| l.contains("Ohne Zeit")).unwrap();
    assert!(line.contains(&format!("{day}\t")), "{plain}");
}

/// ADR 0046: `samu clock` starts, stops, adds and reports; a second `in`
/// ends the first, `done` stops the clock on the task, `out` without a
/// running clock is exit 3.
#[test]
fn clocks_start_stop_and_report() {
    let server = signed_in_server();
    let steuer = json_out(&server.samu(&["add", "Steuer", "--format", "json"], None));
    let steuer = steuer[0]["id"].as_str().unwrap().to_string();
    let garten = json_out(&server.samu(&["add", "Garten", "--format", "json"], None));
    let garten = garten[0]["id"].as_str().unwrap().to_string();

    // Nothing runs: status prints nothing, out is exit 3.
    assert!(stdout(&server.samu(&["clock", "status"], None)).is_empty());
    assert_eq!(code(&server.samu(&["clock", "out"], None)), 3);

    let first = json_out(&server.samu(
        &[
            "clock",
            "in",
            &steuer,
            "--at",
            "2026-11-09T07:00:00Z",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(first[0]["running"], true);
    let first_id = first[0]["id"].as_str().unwrap().to_string();
    let second = server.samu(
        &["clock", "in", &garten, "--at", "2026-11-09T08:00:00Z"],
        None,
    );
    assert_eq!(code(&second), 0);
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("stopped: Steuer (1:00)"),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    // Asked of the server: the first ended where the second began.
    let shown = json_out(&server.samu(&["show", &first_id, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["end"], "2026-11-09T08:00:00Z");
    let status = json_out(&server.samu(&["clock", "status", "--format", "json"], None));
    assert_eq!(status[0]["title"], "Garten");

    let out = json_out(&server.samu(
        &[
            "clock",
            "out",
            "--at",
            "2026-11-09T08:30:00Z",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(out[0]["length"], "0:30");
    assert!(stdout(&server.samu(&["clock", "status"], None)).is_empty());

    json_out(&server.samu(
        &[
            "clock",
            "add",
            &steuer,
            "--start",
            "2026-11-09T09:00:00Z",
            "--end",
            "2026-11-09T09:45:00Z",
            "--format",
            "json",
        ],
        None,
    ));
    // The end before the start: refused before anything is sent.
    assert_eq!(
        code(&server.samu(
            &[
                "clock",
                "add",
                &steuer,
                "--start",
                "2026-11-09T10:00:00Z",
                "--end",
                "2026-11-09T09:00:00Z",
            ],
            None,
        )),
        1
    );
    let mine = json_out(&server.samu(&["clock", "list", &steuer, "--format", "json"], None));
    assert_eq!(mine.as_array().unwrap().len(), 2);

    // Edited: both ends moved past the old end, and a note; asked of the
    // server, not of the output.
    let booked = mine[1]["id"].as_str().unwrap().to_owned();
    json_out(&server.samu(
        &[
            "clock",
            "set",
            &booked,
            "--start",
            "2026-11-09T10:00:00Z",
            "--end",
            "2026-11-09T10:20:00Z",
            "--note",
            "Belege",
            "--format",
            "json",
        ],
        None,
    ));
    let shown = json_out(&server.samu(&["show", &booked, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["start"], "2026-11-09T10:00:00Z");
    assert_eq!(shown[0]["object"]["end"], "2026-11-09T10:20:00Z");
    assert_eq!(shown[0]["object"]["note"], "Belege");
    // The end before the start: refused, and nothing changed.
    assert_eq!(
        code(&server.samu(
            &["clock", "set", &booked, "--end", "2026-11-09T09:00:00Z"],
            None,
        )),
        1
    );
    let shown = json_out(&server.samu(&["show", &booked, "--format", "json"], None));
    assert_eq!(shown[0]["object"]["end"], "2026-11-09T10:20:00Z");

    // Done stops the clock on it.
    json_out(&server.samu(
        &[
            "clock",
            "in",
            &steuer,
            "--at",
            "2026-11-09T11:00:00Z",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(code(&server.samu(&["done", &steuer], None)), 0);
    assert!(stdout(&server.samu(&["clock", "status"], None)).is_empty());

    let report = json_out(&server.samu(
        &[
            "clock",
            "report",
            "--from",
            "2026-11-09",
            "--to",
            "2026-11-09",
            "--format",
            "json",
        ],
        None,
    ));
    let rows = report.as_array().unwrap();
    assert_eq!(rows[0]["what"], "Steuer");
    assert_eq!(rows[1]["what"], "Garten");
    assert_eq!(rows[1]["length"], "0:30");
    assert_eq!(rows.last().unwrap()["total"], true);
    let by_day = stdout(&server.samu(
        &[
            "clock",
            "report",
            "--by",
            "day",
            "--from",
            "2026-11-09",
            "--format",
            "tsv",
        ],
        None,
    ));
    assert!(by_day.contains("2026-11-09"), "{by_day}");
}

/// A calendar file served over plain HTTP from a thread, counted from
/// today so the server's window holds it: tomorrow at nine, and a trip over
/// today and the next two days. Any other path is a 404.
fn ics_server() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let zone = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let today = jiff::Timestamp::now().to_zoned(zone).date();
    let day = |d: jiff::civil::Date| d.strftime("%Y%m%d").to_string();
    let tomorrow = day(today.tomorrow().unwrap());
    let ics = [
        "BEGIN:VCALENDAR".to_string(),
        "BEGIN:VEVENT".into(),
        "UID:dentist@example.org".into(),
        "SUMMARY:Zahnarzt".into(),
        "LOCATION:Hauptstraße 1".into(),
        format!("DTSTART;TZID=Europe/Berlin:{tomorrow}T090000"),
        format!("DTEND;TZID=Europe/Berlin:{tomorrow}T094500"),
        "BEGIN:VALARM".into(),
        "ACTION:DISPLAY".into(),
        "TRIGGER:-PT15M".into(),
        "END:VALARM".into(),
        "END:VEVENT".into(),
        "BEGIN:VEVENT".into(),
        "UID:trip@example.org".into(),
        "SUMMARY:Reise".into(),
        format!("DTSTART;VALUE=DATE:{}", day(today)),
        format!(
            "DTEND;VALUE=DATE:{}",
            day(today.checked_add(jiff::ToSpan::days(3)).unwrap())
        ),
        "END:VEVENT".into(),
        "END:VCALENDAR".into(),
        String::new(),
    ]
    .join("\r\n");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap_or_default();
            // The rest of the head.
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                line.clear();
            }
            let answer = if first.starts_with("GET /cal.ics ") {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/calendar\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ics}",
                    ics.len()
                )
            } else {
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
            };
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    format!("http://{address}")
}

/// ADR 0047, 0048: a calendar is added with its source, fetched, listed,
/// changed and deleted; its appointments come unfolded; an error after a
/// refresh is exit 1, a calendar that is not there exit 3.
#[test]
fn calendars_are_added_fetched_listed_and_deleted() {
    let server = signed_in_server();
    let ics = ics_server();
    let added = json_out(&server.samu(
        &[
            "calendar",
            "add",
            "Familie",
            "--url",
            &format!("{ics}/cal.ics"),
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(added[0]["host"], "127.0.0.1", "{added}");
    assert!(added[0]["error"].is_null(), "{added}");
    // The address stays on the server.
    let listed = server.samu(&["calendar", "list", "--format", "json"], None);
    assert!(!stdout(&listed).contains("cal.ics"), "{}", stdout(&listed));
    assert_eq!(json_out(&listed)[0]["title"], "Familie");

    let zone = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let today = jiff::Timestamp::now().to_zoned(zone).date();
    let to = today
        .checked_add(jiff::ToSpan::days(6))
        .unwrap()
        .to_string();
    let from = today.to_string();
    let week = json_out(&server.samu(
        &[
            "appointments",
            "--from",
            &from,
            "--to",
            &to,
            "--format",
            "json",
        ],
        None,
    ));
    let titles: Vec<&str> = week
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Reise", "Zahnarzt"], "{week}");
    assert_eq!(week[0]["all_day"], true);
    assert_eq!(week[0]["calendar"], "Familie");
    assert_eq!(week[1]["location"], "Hauptstraße 1");

    // ADR 0101 §5: its VALARM goes off 15 minutes before; a window over
    // seven days is a usage error of the server (exit 1).
    let two_days = today
        .checked_add(jiff::ToSpan::days(2))
        .unwrap()
        .to_string();
    let alarms = json_out(&server.samu(
        &[
            "alarms", "--from", &from, "--to", &two_days, "--format", "json",
        ],
        None,
    ));
    assert_eq!(alarms.as_array().unwrap().len(), 1, "{alarms}");
    assert_eq!(alarms[0]["kind"], "appointment");
    assert_eq!(alarms[0]["title"], "Zahnarzt");
    assert_eq!(alarms[0]["calendar"], "Familie");
    assert!(
        alarms[0]["at"].as_str().unwrap().ends_with(":45"),
        "{alarms}"
    );
    let quiet = json_out(&server.samu(
        &[
            "alarms",
            "--from",
            &from,
            "--to",
            &two_days,
            "--no-appointments",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(quiet, serde_json::json!([]));
    let long = today
        .checked_add(jiff::ToSpan::days(9))
        .unwrap()
        .to_string();
    assert_eq!(
        code(&server.samu(&["alarms", "--from", &from, "--to", &long], None)),
        1
    );

    let set = json_out(&server.samu(
        &[
            "calendar", "set", "familie", "color", "#ff0000", "--format", "json",
        ],
        None,
    ));
    assert_eq!(set[0]["color"], "#ff0000");
    assert_eq!(
        code(&server.samu(&["calendar", "set", "Familie", "host", "x"], None)),
        1,
        "the host is the server's"
    );
    assert_eq!(
        code(&server.samu(&["calendar", "refresh", "Familie"], None)),
        0
    );

    // A source that answers 404: said on refresh, exit 1.
    let moved = server.samu(
        &["calendar", "source", "Familie", &format!("{ics}/gone.ics")],
        None,
    );
    assert_eq!(
        code(&moved),
        0,
        "{}",
        String::from_utf8_lossy(&moved.stderr)
    );
    let refresh = server.samu(&["calendar", "refresh", "Familie"], None);
    assert_eq!(code(&refresh), 1);
    assert!(
        String::from_utf8_lossy(&refresh.stderr).contains("404"),
        "{}",
        String::from_utf8_lossy(&refresh.stderr)
    );
    // Its appointments stay meanwhile.
    let still = json_out(&server.samu(
        &[
            "appointments",
            "--from",
            &from,
            "--to",
            &to,
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(still.as_array().unwrap().len(), 2);

    assert_eq!(
        code(&server.samu(&["calendar", "refresh", "Kein"], None)),
        3
    );
    // Two of one name: the error names them by id, and the id finds one.
    let twin = json_out(&server.samu(&["calendar", "add", "Familie", "--format", "json"], None));
    let twin = twin[0]["short"].as_str().unwrap().to_string();
    let both = server.samu(&["calendar", "set", "Familie", "color", "#000000"], None);
    assert_eq!(code(&both), 1);
    let said = String::from_utf8_lossy(&both.stderr).to_string();
    assert!(said.contains(&twin), "{said}");
    assert_eq!(code(&server.samu(&["calendar", "delete", &twin], None)), 0);
    // Forecast shows them before the tasks, unless switched off.
    let forecast = json_out(&server.samu(&["forecast", "--format", "json"], None));
    let mine: Vec<&str> = forecast
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["why"] == "termin")
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        mine,
        vec!["Reise", "Reise", "Zahnarzt", "Reise"],
        "{forecast}"
    );
    assert_eq!(
        code(&server.samu(&["settings", "set", "forecast-events", "off"], None)),
        0
    );
    let quiet = json_out(&server.samu(&["forecast", "--format", "json"], None));
    assert!(
        quiet
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["why"] != "termin"),
        "{quiet}"
    );
    assert_eq!(
        code(&server.samu(&["calendar", "delete", "Familie"], None)),
        0
    );
    let none = json_out(&server.samu(
        &[
            "appointments",
            "--from",
            &from,
            "--to",
            &to,
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(none, serde_json::json!([]));
}

/// ADR 0052 §7: `samu bulk` does one action on many tasks in one write;
/// `-` reads the ids from stdin, a picked child goes along with its parent.
#[test]
fn bulk_acts_on_many_tasks() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let add = |title: &str| {
        json_out(&server.samu(&["add", title, "--format", "json"], None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let show = |id: &str| {
        json_out(&server.samu(&["show", id, "--format", "json"], None))[0]["object"].clone()
    };
    ok(server.samu(
        &["tag", "add", "Status", "--exclusive", "--default-workflow"],
        None,
    ));
    ok(server.samu(
        &["tag", "add", "Läuft", "--parent", "Status", "--key", "l"],
        None,
    ));
    ok(server.samu(
        &["tag", "add", "Wartet", "--parent", "Status", "--ask-note"],
        None,
    ));
    ok(server.samu(&["tag", "add", "Telefon"], None));
    let project = json_out(&ok(
        server.samu(&["project", "add", "Haus", "--format", "json"], None)
    ))[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let a = add("Dach");
    let b = add("Ziegel");
    let c = add("Rinne");
    ok(server.samu(&["set", &b, "parent", &a], None));

    // b is below a: it goes along and keeps its parent.
    let moved = ok(server.samu(&["bulk", "move", "--to", "Haus", &b, &a, &c], None));
    assert!(String::from_utf8_lossy(&moved.stderr).contains("2 of 2 tasks moved"));
    assert_eq!(show(&a)["project"], project.as_str());
    assert_eq!(show(&b)["project"], project.as_str());
    assert_eq!(show(&b)["parent"], a.as_str());
    assert_eq!(show(&c)["project"], project.as_str());
    assert!(show(&c)["position"].as_i64().unwrap() > show(&a)["position"].as_i64().unwrap());

    ok(server.samu(&["bulk", "flag", &a, &c], None));
    ok(server.samu(&["bulk", "tag", "--add", "Telefon", &a, &b], None));
    assert_eq!(show(&a)["flagged"], true);
    assert_eq!(show(&b)["tags"].as_array().unwrap().len(), 1);
    let refused = server.samu(&["bulk", "tag", "--add", "Läuft", &a], None);
    assert_eq!(code(&refused), 1, "a state goes through bulk state");

    ok(server.samu(&["bulk", "state", "--to", "l", &a, &c], None));
    let all = json_out(&server.samu(&["list", "--format", "json"], None));
    let states: Vec<&str> = all
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["state"] == "Läuft")
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(states.len(), 2, "{all:#}");
    assert_eq!(
        code(&server.samu(&["bulk", "state", "--to", "Wartet", &a], None)),
        1
    );

    ok(server.samu(&["bulk", "date", "due", "2026-12-01", &a, &b, &c], None));
    assert_eq!(show(&c)["due"]["date"], "2026-12-01");
    ok(server.samu(&["bulk", "date", "due", "none", &c], None));
    assert!(show(&c).get("due").is_none());
    // Today is the account's, whatever this computer's zone: these two
    // are on different dates at any instant, so before the fix they
    // differed.
    let mut dues = Vec::new();
    for tz in ["Etc/GMT+12", "Pacific/Kiritimati"] {
        ok(server.samu_in_zone(tz, &["bulk", "date", "due", "today", &c]));
        dues.push(show(&c)["due"]["date"].clone());
    }
    assert_eq!(dues[0], dues[1], "{dues:?}");
    ok(server.samu(&["bulk", "date", "due", "none", &c], None));

    // From stdin, as `samu list --format tsv` prints it.
    let listed = stdout(&ok(server.samu(&["list", "--format", "tsv"], None)));
    let done = ok(server.samu(
        &["bulk", "done", "-", "--format", "json"],
        Some(listed.trim_end()),
    ));
    assert_eq!(json_out(&done).as_array().unwrap().len(), 3);
    assert!(show(&c)["completed_at"].is_string());
    ok(server.samu(&["bulk", "reopen", &c], None));
    assert!(show(&c).get("completed_at").is_none());

    let dry = json_out(&ok(server.samu(
        &["bulk", "delete", "--dry-run", &a, &b, "--format", "json"],
        None,
    )));
    assert_eq!(dry.as_array().unwrap().len(), 1, "b goes with a");
    assert_eq!(dry[0]["deleted"], 2);
    assert_eq!(show(&b)["title"], "Ziegel", "a dry run writes nothing");
    ok(server.samu(&["bulk", "delete", &a, &c], None));
    assert_eq!(code(&server.samu(&["show", &b], None)), 3);
    assert_eq!(code(&server.samu(&["bulk", "flag", "zzzzzzzz"], None)), 3);
}

/// `samu render` (ADR 0058 §4): the format read off the text or asked for,
/// the tree with `--format json`, from stdin or a file.
#[test]
fn render_reads_org_and_markdown() {
    let server = signed_in_server();
    let org = server.samu(&["render"], Some("#+title: x\n- [ ] [[https://x.org][a]]"));
    assert_eq!(code(&org), 0);
    assert_eq!(stdout(&org).trim(), "org");

    let markdown = json_out(&server.samu(
        &["render", "--format", "json"],
        Some("# Plan\n- [x] **fertig**"),
    ));
    assert_eq!(markdown[0]["format"], "markdown");
    let blocks = &markdown[0]["document"]["blocks"];
    assert_eq!(blocks[0]["type"], "heading");
    assert_eq!(blocks[1]["items"][0]["checked"], true);

    let forced = server.samu(&["render", "--as", "markdown"], Some("#+title: x"));
    assert_eq!(stdout(&forced).trim(), "markdown");

    let file = server.dir.join("note.org");
    std::fs::write(&file, ":PROPERTIES:\n:ID: a\n:END:\n").unwrap();
    let from_file = server.samu(&["render", file.to_str().unwrap()], None);
    assert_eq!(stdout(&from_file).trim(), "org");

    let missing = server.samu(&["render", "/nonexistent/samu-note.md"], None);
    assert_ne!(code(&missing), 0);
}

/// ADR 0150 §9: an image or a bare link to an attachment of the account
/// comes back with the attachment as its object, and a note with nothing
/// but such an image is looked up at all.
#[test]
fn render_names_the_attachment_behind_an_image() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Garten", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let file = server.dir.join("plan.excalidraw.svg");
    std::fs::write(&file, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    let attached = json_out(&server.samu(
        &["attach", &task, file.to_str().unwrap(), "--format", "json"],
        None,
    ));
    let id = attached[0]["id"].as_str().unwrap().to_string();

    let markdown = json_out(&server.samu(
        &["render", "--format", "json"],
        Some(&format!(
            "![Plan](samu:{id}) ![](samu:01936f5e-8a00-7c3e-9b1a-3f2d4c5b6fff)"
        )),
    ));
    let content = &markdown[0]["document"]["blocks"][0]["content"];
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["object"]["id"], id.as_str());
    assert_eq!(content[0]["object"]["kind"], "attachment");
    // One that is not there stays a plain image, shown as a link.
    assert_eq!(content[2]["type"], "image");
    assert!(content[2].get("object").is_none(), "{content}");

    let org = json_out(&server.samu(
        &["render", "--format", "json", "--as", "org"],
        Some(&format!("[[samu:{id}]]")),
    ));
    let link = &org[0]["document"]["blocks"][0]["content"][0];
    assert_eq!(link["type"], "link");
    assert_eq!(link["object"]["kind"], "attachment");
    assert!(link.get("task").is_none(), "{link}");
}

/// ADR 0068: `samu appointment` reaches its routes and says no with the
/// right exit codes where samu may not write: an ICS calendar is read-only
/// (exit 1), an appointment that is not there is exit 3, an edit without a
/// field and an add without a calendar are exit 1. Writing itself is
/// tested against a CalDAV server in samu-server.
#[test]
fn appointments_of_a_read_only_calendar_are_refused() {
    let server = signed_in_server();
    let ics = ics_server();
    let added = server.samu(
        &[
            "calendar",
            "add",
            "Familie",
            "--url",
            &format!("{ics}/cal.ics"),
        ],
        None,
    );
    assert_eq!(
        code(&added),
        0,
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let listed = json_out(&server.samu(&["calendar", "list", "--format", "json"], None));
    assert_eq!(listed[0]["writable"], false, "ICS is never writable");

    let zone = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let today = jiff::Timestamp::now().to_zoned(zone).date();
    let to = today
        .checked_add(jiff::ToSpan::days(6))
        .unwrap()
        .to_string();
    let week = json_out(&server.samu(
        &[
            "appointments",
            "--from",
            &today.to_string(),
            "--to",
            &to,
            "--format",
            "json",
        ],
        None,
    ));
    let one = week[0]["appointment"].as_str().unwrap().to_string();
    assert!(
        !one.is_empty(),
        "the probe must find an appointment: {week}"
    );

    let edit = server.samu(&["appointment", "edit", &one, "--title", "anders"], None);
    assert_eq!(code(&edit), 1, "{}", String::from_utf8_lossy(&edit.stderr));
    assert!(
        String::from_utf8_lossy(&edit.stderr).contains("not writable"),
        "{}",
        String::from_utf8_lossy(&edit.stderr)
    );
    let delete = server.samu(&["appointment", "delete", &one], None);
    assert_eq!(code(&delete), 1);
    let add = server.samu(
        &[
            "appointment",
            "add",
            "Neu",
            "--start",
            &today.to_string(),
            "--calendar",
            "Familie",
        ],
        None,
    );
    assert_eq!(code(&add), 1, "{}", String::from_utf8_lossy(&add.stderr));
    let no_calendar = server.samu(
        &["appointment", "add", "Neu", "--start", &today.to_string()],
        None,
    );
    assert_eq!(code(&no_calendar), 1);
    assert_eq!(
        code(&server.samu(&["appointment", "edit", &one], None)),
        1,
        "no field"
    );
    assert_eq!(
        code(&server.samu(&["appointment", "edit", "ffffffff", "--title", "x"], None)),
        3
    );
    // Nothing changed.
    let again = json_out(&server.samu(
        &[
            "appointments",
            "--from",
            &today.to_string(),
            "--to",
            &to,
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(again, week);
}

/// ADR 0094: what has an own scope is hidden without a scope and in every
/// other one, shown in its own scope also with „alles außer“, and counts
/// for the hint when due; `samu set … own_scope <scope>` names the scope by
/// title, `samu unset` takes it away; `scope_only` is no longer set.
#[test]
fn an_own_scope_hides_a_folder_and_a_tag_outside_it() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let made = |args: &[&str]| {
        let out = json_out(&ok(server.samu(args, None)));
        out[0]["id"].as_str().unwrap().to_string()
    };
    let titles = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--format", "json"];
        all.extend_from_slice(args);
        let rows = json_out(&ok(server.samu(&all, None)));
        let mut titles: Vec<String> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    let habits = made(&["folder", "add", "Habits", "--format", "json"]);
    made(&[
        "project",
        "add",
        "Gewohnheiten",
        "--folder",
        "Habits",
        "--format",
        "json",
    ]);
    ok(server.samu(&["tag", "add", "habit"], None));
    ok(server.samu(
        &["add", "Rauchfrei d:2000-01-01", "--project", "Gewohnheiten"],
        None,
    ));
    ok(server.samu(&["add", "Dehnen @habit"], None));
    ok(server.samu(&["add", "Milch"], None));
    // The probe that must find something: all three before the mark.
    assert_eq!(titles(&[]), vec!["Dehnen", "Milch", "Rauchfrei"]);

    ok(server.samu(&["scope", "add", "Eingang", "--only", "--inbox"], None));
    // The case of 13.11.2026: everything but the inbox.
    ok(server.samu(&["scope", "add", "Gewohnt", "--except", "--inbox"], None));
    let refused = server.samu(&["set", &habits, "scope_only", "true"], None);
    assert_ne!(code(&refused), 0, "scope_only is derived");
    let missing = server.samu(&["set", &habits, "own_scope", "Nirgends"], None);
    assert_ne!(code(&missing), 0, "no such scope");
    ok(server.samu(&["set", &habits, "own_scope", "gewohnt"], None));
    let tags = json_out(&ok(server.samu(&["tag", "list", "--format", "json"], None)));
    let habit = tags.as_array().unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    ok(server.samu(&["set", &habit, "own_scope", "Gewohnt"], None));
    let marks = stdout(&ok(server.samu(&["tag", "list", "--format", "tsv"], None)));
    assert!(marks.contains("only:Gewohnt"), "{marks}");
    let folders = stdout(&ok(
        server.samu(&["folder", "list", "--format", "tsv"], None)
    ));
    assert!(
        !folders.contains("Habits"),
        "hidden without a scope: {folders}"
    );
    let folders = stdout(&ok(server.samu(
        &["folder", "list", "--scope", "Gewohnt", "--format", "tsv"],
        None,
    )));
    assert!(folders.contains("only:Gewohnt"), "{folders}");

    // Without a scope: the inbox task with the tag is gone too (ADR 0069
    // §5), and the overdue one counts for the hint (§7).
    assert_eq!(titles(&[]), vec!["Milch"]);
    let out = ok(server.samu(&["list"], None));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("1 due, hidden"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Another scope does not show it; its own does, with except: what is
    // not ticked (Habits) is in, the ticked inbox is out, tag or not.
    assert_eq!(titles(&["--scope", "Eingang"]), vec!["Milch"]);
    assert_eq!(titles(&["--scope", "Gewohnt"]), vec!["Rauchfrei"]);
    ok(server.samu(&["scope", "inbox", "Gewohnt", "off"], None));
    assert_eq!(
        titles(&["--scope", "Gewohnt"]),
        vec!["Dehnen", "Milch", "Rauchfrei"]
    );

    // Off again: everything is back without a scope.
    ok(server.samu(&["unset", &habits, "own_scope"], None));
    ok(server.samu(&["unset", &habit, "own_scope"], None));
    assert_eq!(titles(&[]), vec!["Dehnen", "Milch", "Rauchfrei"]);
}

/// ADR 0072 §5: `samu scope layout` sets the inspector's parts and the
/// note, prints them, keeps one when the other changes, refuses an unknown
/// part and takes the layout off.
#[test]
fn a_scope_layout_is_set_printed_and_cleared() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["scope", "add", "Gewohnt", "--only", "--inbox"], None));
    let printed = |server: &Server| {
        json_out(&ok(
            server.samu(&["scope", "layout", "Gewohnt", "--format", "json"], None)
        ))
    };
    // The probe: nothing yet.
    assert_eq!(printed(&server)[0]["inspector"], "");

    ok(server.samu(
        &[
            "scope",
            "layout",
            "Gewohnt",
            "--inspector",
            "note,repeat,planned,reminders",
            "--note",
            "rendered",
        ],
        None,
    ));
    let layout = printed(&server);
    assert_eq!(layout[0]["inspector"], "note,repeat,planned,reminders");
    assert_eq!(layout[0]["note"], "rendered");

    // Only the note: the parts stay.
    ok(server.samu(&["scope", "layout", "Gewohnt", "--note", "default"], None));
    let layout = printed(&server);
    assert_eq!(layout[0]["inspector"], "note,repeat,planned,reminders");
    assert_eq!(layout[0]["note"], "default");

    let bad = server.samu(
        &["scope", "layout", "Gewohnt", "--inspector", "note,sidebar"],
        None,
    );
    assert_ne!(code(&bad), 0);
    assert!(String::from_utf8_lossy(&bad.stderr).contains("no part of the inspector"));

    ok(server.samu(&["scope", "layout", "Gewohnt", "--clear"], None));
    let scopes = json_out(&ok(
        server.samu(&["scope", "list", "--format", "json"], None)
    ));
    assert!(
        scopes[0].get("layout").is_none_or(|l| l.is_null()),
        "{scopes}"
    );
    assert_eq!(printed(&server)[0]["inspector"], "");
}

/// ADR 0073: `samu template` makes and changes a template; `samu add` calls
/// it as `/name` or with `--template`, and the task gets its marks and
/// reminders; a `/name` that is no template stays in the title.
#[test]
fn a_template_fills_in_a_capture_and_gives_its_reminders() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(
        &["project", "add", "Gewohnheiten", "--format", "json"],
        None,
    ));
    ok(server.samu(
        &[
            "template",
            "add",
            "habit",
            "#Gewohnheiten",
            "@habit",
            "p:heute",
            "21:00",
            "every+:1d",
            "--remind",
            "planned",
        ],
        None,
    ));
    let list = json_out(&ok(
        server.samu(&["template", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["call"], "/habit");
    assert_eq!(list[0]["reminders"], "planned");
    // A template calling another is refused by the server.
    assert_ne!(
        code(&server.samu(&["template", "text", "habit", "#x", "/habit"], None)),
        0
    );

    let made = json_out(&ok(
        server.samu(&["add", "Rauchfrei /habit", "--format", "json"], None)
    ));
    let task = &made[0]["task"];
    assert_eq!(task["title"], "Rauchfrei");
    assert!(task["project"].is_string(), "{task}");
    assert!(
        task["planned"]["at"]
            .as_str()
            .unwrap()
            .contains("T21:00:00"),
        "{task}"
    );
    assert_eq!(task["repeat"]["catch_up"], true);
    let id = made[0]["id"].as_str().unwrap().to_owned();
    // The server holds the reminder, not only the answer.
    let reminders = json_out(&ok(
        server.samu(&["reminders", &id, "--format", "json"], None)
    ));
    assert_eq!(reminders.as_array().unwrap().len(), 1, "{reminders}");
    assert_eq!(reminders[0]["anchor"], "planned");

    // The same with --template, and the line's project wins.
    ok(server.samu(&["project", "add", "Anderes", "--format", "json"], None));
    let other = json_out(&ok(server.samu(
        &[
            "add",
            "Dehnen #Anderes",
            "--template",
            "habit",
            "--format",
            "json",
        ],
        None,
    )));
    assert_eq!(other[0]["task"]["title"], "Dehnen");
    assert_ne!(other[0]["task"]["project"], task["project"]);

    // An unknown one stays text, with a warning.
    let out = ok(server.samu(&["add", "Pfad /gibtsnicht", "--format", "json"], None));
    assert_eq!(json_out(&out)[0]["task"]["title"], "Pfad /gibtsnicht");
    assert!(String::from_utf8_lossy(&out.stderr).contains("/gibtsnicht: no template"));

    // ADR 0120: a template's free text goes before the title.
    ok(server.samu(&["template", "add", "epic", "[EPIC]", "@epic"], None));
    let epic = json_out(&ok(
        server.samu(&["add", "Doku /epic", "--format", "json"], None)
    ));
    assert_eq!(epic[0]["task"]["title"], "[EPIC] Doku");
    ok(server.samu(&["template", "delete", "epic"], None));

    ok(server.samu(&["template", "rename", "habit", "gewohnheit"], None));
    ok(server.samu(&["template", "remind", "gewohnheit", "--clear"], None));
    let list = json_out(&ok(
        server.samu(&["template", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["call"], "/gewohnheit");
    assert_eq!(list[0]["reminders"], "");
    ok(server.samu(&["template", "delete", "gewohnheit"], None));
    let list = json_out(&ok(
        server.samu(&["template", "list", "--format", "json"], None)
    ));
    assert!(list.as_array().unwrap().is_empty());
}

/// ADR 0084 §4: `samu template key` gives a template the key that calls it
/// after the capture prefix; a taken or malformed key is refused, `h` and
/// `H` are two, and `--none` takes it off.
#[test]
fn a_template_gets_a_key() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["template", "add", "habit", "@habit", "--key", "h"], None));
    ok(server.samu(&["template", "add", "inbox", "@inbox"], None));
    let list = json_out(&ok(
        server.samu(&["template", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["key"], "h");
    assert!(list[1]["key"].is_null());

    let taken = server.samu(&["template", "key", "inbox", "h"], None);
    assert_ne!(code(&taken), 0);
    assert!(String::from_utf8_lossy(&taken.stderr).contains("\"habit\""));
    assert_ne!(
        code(&server.samu(&["template", "key", "inbox", "ib"], None)),
        0
    );
    ok(server.samu(&["template", "key", "inbox", "H"], None));
    // Its own key again is fine.
    ok(server.samu(&["template", "key", "habit", "h"], None));
    let tsv = ok(server.samu(&["template", "list", "--format", "tsv"], None));
    let tsv = String::from_utf8_lossy(&tsv.stdout);
    assert!(tsv.lines().any(|l| l.contains("\tH\t/inbox")), "{tsv}");

    ok(server.samu(&["template", "key", "habit", "--none"], None));
    let list = json_out(&ok(
        server.samu(&["template", "list", "--format", "json"], None)
    ));
    assert!(list[0]["key"].is_null());
    assert_eq!(list[1]["key"], "H");
}

/// ADR 0074: `samu export` writes the directory with the files of
/// attachments and `samu.org`; `samu export-org` reads it without a
/// server; `samu-server export` beside the running server gives the same
/// files, and `samu-server restore` makes the account again elsewhere.
#[test]
fn an_account_is_exported_read_without_samu_and_restored() {
    let server = signed_in_server();
    let added = json_out(&server.samu(&["add", "Milch", "kaufen", "!A", "--format", "json"], None));
    let id = added[0]["id"].as_str().unwrap().to_string();
    let file = server.dir.join("tafel.png");
    let bytes: Vec<u8> = (0..3_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&file, &bytes).unwrap();
    let attached = json_out(&server.samu(
        &["attach", &id, file.to_str().unwrap(), "--format", "json"],
        None,
    ));
    let hash = attached[0]["blob"].as_str().unwrap().to_string();

    let out = server.dir.join("export");
    let export = server.samu(&["export", out.to_str().unwrap(), "--org"], None);
    assert_eq!(
        code(&export),
        0,
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    assert!(stdout(&export).is_empty(), "messages go to stderr");
    let tasks = std::fs::read_to_string(out.join("tasks.json")).unwrap();
    assert!(tasks.contains("\"title\": \"Milch kaufen\""), "{tasks}");
    assert_eq!(std::fs::read(out.join("files").join(&hash)).unwrap(), bytes);
    let org = std::fs::read_to_string(out.join("samu.org")).unwrap();
    assert!(org.contains("** TODO [#A] Milch kaufen\n"), "{org}");
    assert!(
        org.contains(&format!("[[file:files/{hash}][tafel.png]]")),
        "{org}"
    );

    // Without a server: from the directory alone.
    let printed = run_samu(
        "http://127.0.0.1:9",
        &server.dir,
        &["export-org", out.to_str().unwrap(), "-o", "-"],
        None,
    );
    assert_eq!(
        code(&printed),
        0,
        "{}",
        String::from_utf8_lossy(&printed.stderr)
    );
    assert_eq!(stdout(&printed), org);
    let empty = server.dir.join("leer");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        code(&server.samu(&["export-org", empty.to_str().unwrap()], None)),
        1
    );

    // The server's own export, beside the running server.
    let data = server.dir.join("data");
    let beside = server.dir.join("beside");
    let run = |args: &[&str]| {
        Command::new(server_binary())
            .arg("--data")
            .arg(args[0])
            .args(&args[1..])
            .output()
            .unwrap()
    };
    let done = run(&[
        data.to_str().unwrap(),
        "export",
        "--account",
        "privat",
        beside.to_str().unwrap(),
    ]);
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(beside.join("tasks.json")).unwrap(),
        tasks
    );

    // Restored into a fresh data directory, exported again: the same.
    let fresh = server.dir.join("fresh");
    let mut add = Command::new(server_binary())
        .arg("--data")
        .arg(&fresh)
        .args(["account", "add", "privat", "--password-stdin"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(add.stdin.take().unwrap(), "{PASSWORD}").unwrap();
    assert!(add.wait_with_output().unwrap().status.success());
    let done = run(&[
        fresh.to_str().unwrap(),
        "restore",
        "--account",
        "privat",
        beside.to_str().unwrap(),
    ]);
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let again = server.dir.join("again");
    let done = run(&[
        fresh.to_str().unwrap(),
        "export",
        "--account",
        "privat",
        again.to_str().unwrap(),
    ]);
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    for name in [
        "tasks.json",
        "attachments.json",
        "logbook.json",
        "files.json",
    ] {
        assert_eq!(
            std::fs::read_to_string(beside.join(name)).unwrap(),
            std::fs::read_to_string(again.join(name)).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        std::fs::read(again.join("files").join(&hash)).unwrap(),
        bytes
    );
    // A second restore is refused.
    let refused = run(&[
        fresh.to_str().unwrap(),
        "restore",
        "--account",
        "privat",
        beside.to_str().unwrap(),
    ]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("not empty"));
}

/// ADR 0075 §2: `samu:<uuid>` opens `<web>/o/<uuid>`, `web` from the config
/// file, else the server; no session needed. A broken address is exit 1.
#[test]
fn a_samu_address_opens_the_object_in_the_web_ui() {
    let dir = std::env::temp_dir().join(format!("samu-cli-uri-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c01";
    let command = |out: &Output| -> Vec<String> {
        assert_eq!(code(out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        let rows: serde_json::Value = serde_json::from_str(&stdout(out)).unwrap();
        serde_json::from_value(rows[0]["command"].clone()).unwrap()
    };
    let uri = format!("samu:{id}");
    let args = ["open-uri", uri.as_str(), "--print", "--format", "json"];
    let out = run_samu("https://samu.example.org/", &dir, &args, None);
    assert_eq!(
        command(&out),
        ["xdg-open", &format!("https://samu.example.org/o/{id}")]
    );
    std::fs::write(
        dir.join("no-config.toml"),
        "web = \"http://127.0.0.1:8490\"\n",
    )
    .unwrap();
    let out = run_samu("https://samu.example.org", &dir, &args, None);
    assert_eq!(
        command(&out),
        ["xdg-open", &format!("http://127.0.0.1:8490/o/{id}")]
    );
    // samu:// as some programs write it, and any case of the scheme.
    let out = run_samu(
        "https://samu.example.org",
        &dir,
        &[
            "open-uri",
            &format!("SAMU://{id}/"),
            "--print",
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(command(&out)[1], format!("http://127.0.0.1:8490/o/{id}"));
    for broken in ["samu:nope", "samu:"] {
        assert_eq!(
            code(&run_samu(
                "https://samu.example.org",
                &dir,
                &["open-uri", broken],
                None
            )),
            1,
            "{broken}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR 0080 §6, ADR 0081 §5: `samu add` with `z:` and `x:`, `samu clock
/// add` with the time as after `z:`, and `samu report` over the last days,
/// asked of the server's clocks.
#[test]
fn report_shows_done_worked_and_booked_time() {
    let server = signed_in_server();
    let made = json_out(&server.samu(&["add", "Review Angebot z:1h x:", "--format", "json"], None));
    let review = made[0]["id"].as_str().unwrap().to_string();
    let steuer = json_out(&server.samu(&["add", "Steuer", "--format", "json"], None));
    let steuer = steuer[0]["id"].as_str().unwrap().to_string();
    let booked =
        json_out(&server.samu(&["clock", "add", &steuer, "30m", "--format", "json"], None));
    assert_eq!(booked[0]["seconds"], 1800);
    assert_eq!(booked[0]["owner"], steuer.as_str());
    // Neither a time nor --start/--end; and a time that is none.
    assert_ne!(code(&server.samu(&["clock", "add", &steuer], None)), 0);
    assert_ne!(
        code(&server.samu(&["clock", "add", &steuer, "bald"], None)),
        0
    );
    // Asked of the server: two clocks, an hour and half an hour.
    let clocks = json_out(&server.samu(&["clock", "list", "--format", "json"], None));
    let mut seconds: Vec<i64> = clocks
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["seconds"].as_i64().unwrap())
        .collect();
    seconds.sort_unstable();
    assert_eq!(seconds, [1800, 3600]);

    let report = json_out(&server.samu(&["report", "--days", "2", "--format", "json"], None));
    let rows = report.as_array().unwrap();
    let of = |part: &str| -> Vec<&serde_json::Value> {
        rows.iter().filter(|r| r["part"] == part).collect()
    };
    assert_eq!(of("done").len(), 1);
    assert_eq!(of("done")[0]["id"], review.as_str());
    let worked = of("worked");
    assert_eq!(worked.len(), 2);
    let review_row = worked.iter().find(|r| r["id"] == review.as_str()).unwrap();
    assert_eq!(review_row["reasons"], "clocked 1, completed 1");
    let total = of("time").into_iter().find(|r| r["total"] == true).unwrap();
    assert_eq!(total["seconds"], 5400);

    let only = json_out(&server.samu(
        &[
            "report",
            "--part",
            "done",
            "--q",
            "autor:agent",
            "--format",
            "json",
        ],
        None,
    ));
    assert!(only.as_array().unwrap().is_empty());
    // Today is the account's (Europe/Berlin), whatever this computer's
    // zone: at any instant one of these two is on another date than
    // Berlin, so before the fix one of them missed the completion.
    for tz in ["Etc/GMT+12", "Pacific/Kiritimati"] {
        let done = json_out(&server.samu_in_zone(
            tz,
            &[
                "report", "--days", "1", "--part", "done", "--format", "json",
            ],
        ));
        assert_eq!(done.as_array().unwrap().len(), 1, "TZ={tz}: {done}");
    }
    let tsv = stdout(&server.samu(&["report", "--part", "done", "--format", "tsv"], None));
    assert!(tsv.contains("Review Angebot"), "{tsv}");
    // A person's work is named by the account: the same as without a chip.
    let mine = json_out(&server.samu(
        &[
            "report",
            "--days",
            "2",
            "--q",
            "autor:privat",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(mine, report);
    assert_ne!(
        code(&server.samu(&["report", "--q", "autor:jemand"], None)),
        0
    );

    assert_eq!(
        code(&server.samu(&["settings", "set", "report-worked", "fields"], None)),
        0
    );
    let shown = json_out(&server.samu(&["settings", "--format", "json"], None));
    assert!(
        shown
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == "report-worked" && r["value"] == "fields")
    );
    assert_eq!(
        code(&server.samu(&["settings", "set", "report-worked", "alles"], None)),
        1
    );
}

/// The command line with a configuration file and only the environment
/// given, not the test server's `SAMU_SERVER` and `SAMU_ACCOUNT`.
fn run_with_config(
    dir: &Path,
    config: &str,
    env: &[(&str, &str)],
    args: &[&str],
    stdin: Option<&str>,
) -> Output {
    let path = dir.join("config.toml");
    std::fs::write(&path, config).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_samu"));
    command
        .args(args)
        .env_remove("SAMU_SERVER")
        .env_remove("SAMU_ACCOUNT")
        .env_remove("SAMU_PROFILE")
        .env_remove("SAMU_WEB")
        .env("SAMU_DEVICE", "test")
        .env("SAMU_STATE", dir.join("state"))
        .env("SAMU_CONFIG", &path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command.spawn().unwrap();
    if let Some(text) = stdin {
        writeln!(child.stdin.take().unwrap(), "{text}").unwrap();
    } else {
        drop(child.stdin.take());
    }
    child.wait_with_output().unwrap()
}

impl Server {
    fn port(&self) -> u16 {
        self.url.rsplit(':').next().unwrap().parse().unwrap()
    }
}

/// A port nothing listens on: bound once, then let go.
fn dead_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn a_profile_gives_server_and_account_and_names_the_token() {
    let server = Server::start(true);
    let config = format!(
        "[profile.lokal]\naccount = \"privat\"\nport = {}\n",
        server.port()
    );
    let run = |args: &[&str], stdin| run_with_config(&server.dir, &config, &[], args, stdin);

    let login = run(
        &["--profile", "lokal", "login", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    assert!(server.dir.join("state/lokal.token").exists());
    assert!(
        !server.dir.join("state/privat.token").exists(),
        "the profile names the file, not the account (ADR 0086 §5)"
    );

    let session = run(&["--profile", "lokal", "session", "--format", "tsv"], None);
    assert_eq!(
        code(&session),
        0,
        "{}",
        String::from_utf8_lossy(&session.stderr)
    );
    assert!(
        stdout(&session).starts_with("privat\ttest\t"),
        "{}",
        stdout(&session)
    );

    // The same through the environment.
    let session = run_with_config(
        &server.dir,
        &config,
        &[("SAMU_PROFILE", "lokal")],
        &["session"],
        None,
    );
    assert_eq!(
        code(&session),
        0,
        "{}",
        String::from_utf8_lossy(&session.stderr)
    );
}

#[test]
fn the_default_profile_applies_only_when_no_server_is_named() {
    let server = Server::start(true);
    // The default points where nothing listens; naming the server, as an
    // agent does, must go around it (ADR 0067 §5).
    let config = format!(
        "default = \"weg\"\n[profile.weg]\naccount = \"privat\"\nport = {}\n",
        dead_port()
    );
    let named = [
        ("SAMU_SERVER", server.url.as_str()),
        ("SAMU_ACCOUNT", "privat"),
    ];
    let login = run_with_config(
        &server.dir,
        &config,
        &named,
        &["login", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );
    assert!(server.dir.join("state/privat.token").exists());

    let away = run_with_config(&server.dir, &config, &[], &["health"], None);
    assert_eq!(code(&away), 4, "the default profile's service is not there");
}

/// `--account` under a profile that has another account was ignored but
/// for the name: the answer came from the profile's account, so a wrong
/// name looked like foreign or deleted data. It is refused now, and a
/// profile's name in its place is pointed at `--profile`.
#[test]
fn an_account_that_is_not_the_profiles_is_refused() {
    let dir = std::env::temp_dir().join(format!("samu-cli-mismatch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Nothing listens: a refusal must come before any request.
    let config = format!(
        "default = \"wrk\"\n\
         [profile.wrk]\naccount = \"work\"\nport = {port}\n\
         [profile.prv]\naccount = \"privat\"\nport = {other}\n",
        port = dead_port(),
        other = dead_port()
    );
    let run = |env: &[(&str, &str)], args: &[&str]| run_with_config(&dir, &config, env, args, None);

    let unknown = run(&[], &["--account", "foo", "list"]);
    assert_eq!(
        code(&unknown),
        2,
        "{}",
        String::from_utf8_lossy(&unknown.stderr)
    );
    let said = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        said.contains("\"foo\"") && said.contains("\"wrk\"") && said.contains("\"work\""),
        "{said}"
    );
    assert!(stdout(&unknown).is_empty());

    let profile = run(&[], &["--account", "prv", "list"]);
    assert_eq!(code(&profile), 2);
    assert!(
        String::from_utf8_lossy(&profile.stderr).contains("did you mean --profile prv"),
        "{}",
        String::from_utf8_lossy(&profile.stderr)
    );

    // The same from the environment, and under a profile named outright.
    assert_eq!(code(&run(&[("SAMU_ACCOUNT", "foo")], &["list"])), 2);
    assert_eq!(
        code(&run(
            &[],
            &["--profile", "prv", "--account", "work", "list"]
        )),
        2
    );

    // The profile's own account passes and goes on to the (absent) service.
    assert_eq!(code(&run(&[], &["--account", "work", "health"])), 4);
    assert_eq!(
        code(&run(
            &[],
            &["--profile", "prv", "--account", "privat", "health"]
        )),
        4
    );

    // Naming the server leaves the profiles aside, any account goes (ADR 0067 §5).
    let named = run(
        &[("SAMU_SERVER", "http://127.0.0.1:1")],
        &["--account", "foo", "health"],
    );
    assert_eq!(
        code(&named),
        4,
        "{}",
        String::from_utf8_lossy(&named.stderr)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_profile_takes_over_the_token_of_the_same_server_and_account() {
    let server = Server::start(true);
    let plain = format!("server = \"{}\"\naccount = \"privat\"\n", server.url);
    let login = run_with_config(
        &server.dir,
        &plain,
        &[],
        &["login", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );

    let with_profile = format!(
        "{plain}default = \"p\"\n[profile.p]\naccount = \"privat\"\nport = {}\n",
        server.port()
    );
    let session = run_with_config(&server.dir, &with_profile, &[], &["session"], None);
    assert_eq!(
        code(&session),
        0,
        "{}",
        String::from_utf8_lossy(&session.stderr)
    );
    assert!(server.dir.join("state/p.token").exists());

    // Another server's token is not taken over.
    let other = format!(
        "{plain}[profile.q]\naccount = \"privat\"\nport = {}\n",
        dead_port()
    );
    let _ = run_with_config(
        &server.dir,
        &other,
        &[],
        &["--profile", "q", "session"],
        None,
    );
    assert!(!server.dir.join("state/q.token").exists());
}

#[test]
fn profile_list_says_what_runs_and_where_it_is_signed_in() {
    let server = Server::start(true);
    let config = format!(
        "default = \"lokal\"\n\
         [profile.lokal]\naccount = \"privat\"\nport = {}\n\
         [profile.home]\naccount = \"privat\"\nupstream = \"https://samu.example\"\nport = {}\n",
        server.port(),
        dead_port()
    );
    let login = run_with_config(
        &server.dir,
        &config,
        &[],
        &["login", "--password-stdin"],
        Some(PASSWORD),
    );
    assert_eq!(
        code(&login),
        0,
        "{}",
        String::from_utf8_lossy(&login.stderr)
    );

    let out = run_with_config(
        &server.dir,
        &config,
        &[],
        &["profile", "list", "--format", "json"],
        None,
    );
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    let list: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let lokal = list.iter().find(|p| p["name"] == "lokal").unwrap();
    assert_eq!(lokal["kind"], "local");
    assert_eq!(lokal["running"], true);
    assert_eq!(lokal["signed_in"], true);
    assert_eq!(lokal["default"], true);
    assert_eq!(
        lokal["web"],
        format!("http://lokal.samu.localhost:{}", server.port()),
        "its own name in the browser, without a front with the port (ADR 0087 §5)"
    );
    let home = list.iter().find(|p| p["name"] == "home").unwrap();
    assert_eq!(home["kind"], "online");
    assert_eq!(home["upstream"], "https://samu.example");
    assert_eq!(home["running"], false);
    assert_eq!(home["signed_in"], false);
}

/// ADR 0087 §5: a profile's `samu:` address goes through the front while
/// it answers, else straight to the profile's port; `SAMU_WEB` wins.
#[test]
fn a_profile_opens_through_the_front_while_it_answers() {
    let dir = std::env::temp_dir().join(format!("samu-cli-front-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let id = "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6c01";
    let uri = format!("samu:{id}");
    let args = [
        "--profile",
        "dienst",
        "open-uri",
        uri.as_str(),
        "--print",
        "--format",
        "json",
    ];
    let target = |config: &str, env: &[(&str, &str)]| -> String {
        let out = run_with_config(&dir, config, env, &args, None);
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        let rows: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
        rows[0]["command"][1].as_str().unwrap().to_string()
    };
    let profile = "[profile.dienst]\naccount = \"work\"\nport = 8491\n";
    // A front that answers: the address has its port, here not 80.
    let front = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = front.local_addr().unwrap().port();
    assert_eq!(
        target(&format!("{profile}[front]\nport = {port}\n"), &[]),
        format!("http://dienst.samu.localhost:{port}/o/{id}")
    );
    // One that does not: straight to the profile.
    assert_eq!(
        target(&format!("{profile}[front]\nport = {}\n", dead_port()), &[]),
        format!("http://dienst.samu.localhost:8491/o/{id}")
    );
    assert_eq!(
        target(profile, &[("SAMU_WEB", "http://elsewhere.example")]),
        format!("http://elsewhere.example/o/{id}")
    );
    drop(front);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unknown_profile_is_a_usage_error() {
    let server = Server::start(false);
    let out = run_with_config(&server.dir, "", &[], &["--profile", "nix", "health"], None);
    assert_eq!(code(&out), 2);
    assert!(String::from_utf8_lossy(&out.stderr).contains("nix"));
}

/// ADR 0090: a perspective is made, changed and shown through the CLI; the
/// server computes what it holds, inside the scope.
#[test]
fn a_perspective_shows_what_its_search_meets() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["tag", "add", "Büro"], None));
    ok(server.samu(&["add", "Angebot schreiben @Büro"], None));
    ok(server.samu(&["add", "Angebot lesen"], None));
    ok(server.samu(&["add", "Steuer @Büro"], None));
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Im Büro",
            "@Büro",
            "angebot",
            "--icon",
            "🏢",
            "--group",
            "none",
            "--sort",
            "title",
        ],
        None,
    ));
    let titles = |name: &str| -> Vec<String> {
        let shown = json_out(&ok(
            server.samu(&["list", "--perspective", name, "--format", "json"], None)
        ));
        let mut titles: Vec<String> = shown
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    // A probe that must find something: both tasks with the tag.
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["title"], "Im Büro");
    assert_eq!(list[0]["search"], "@Büro angebot");
    assert_eq!(list[0]["arrange"], "none · title ↑");
    assert_eq!(list[0]["perspective"]["icon"], "🏢");
    assert_eq!(titles("im büro"), ["Angebot schreiben"]);

    // Only the chips: both tasks of the office.
    ok(server.samu(&["perspective", "text", "Im Büro", "--clear"], None));
    assert_eq!(titles("Im Büro"), ["Angebot schreiben", "Steuer"]);
    // Only the free text: both offers.
    ok(server.samu(&["perspective", "search", "Im Büro", "angebot"], None));
    assert_eq!(titles("Im Büro"), ["Angebot lesen", "Angebot schreiben"]);
    // A chip after what is closed lifts the filter (ADR 0042 §4).
    ok(server.samu(&["perspective", "chips", "Im Büro", "ist:erledigt"], None));
    assert!(titles("Im Büro").is_empty());

    // Free text where chips go, and words the server does not know, are
    // refused; a perspective that is not there is not found.
    assert_ne!(
        code(&server.samu(&["perspective", "chips", "Im Büro", "angebot"], None)),
        0
    );
    assert_ne!(
        code(&server.samu(&["perspective", "filter", "Im Büro", "irgendwas"], None)),
        0
    );
    // ADR 0054 §8: a property chip in the search, a wrong one refused.
    ok(server.samu(
        &["perspective", "search", "Im Büro", "prop:jira angebot"],
        None,
    ));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["search"], "prop:jira angebot");
    assert!(titles("Im Büro").is_empty());
    assert_ne!(
        code(&server.samu(&["perspective", "search", "Im Büro", "prop:1jira"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["list", "--perspective", "Nirgends"], None)),
        3
    );
    ok(server.samu(&["perspective", "add", "Zweite"], None));
    ok(server.samu(&["perspective", "move", "Zweite", "1"], None));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["title"], "Zweite");
    ok(server.samu(&["perspective", "delete", "Zweite"], None));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list.as_array().unwrap().len(), 1);
}

/// ADR 0116 §7: a block perspective is made of other perspectives and
/// fixed views, `samu list --perspective` shows it block by block from
/// `/blocks`, a task once unless `dedupe` is off.
#[test]
fn a_block_perspective_lists_block_by_block() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["tag", "add", "Büro"], None));
    ok(server.samu(&["add", "Angebot schreiben @Büro"], None));
    ok(server.samu(&["add", "Steuer @Büro"], None));
    ok(server.samu(&["add", "Milch"], None));
    ok(server.samu(&["perspective", "add", "Büro", "@Büro"], None));
    // ADR 0121: groups in a perspective's search, the text for all of them.
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Gruppen",
            "--",
            "-@Büro",
            "oder",
            "@Büro",
            "prio:a",
        ],
        None,
    ));
    let search = json_out(&ok(server.samu(
        &["perspective", "search", "Gruppen", "--format", "json"],
        None,
    )));
    assert_eq!(search[0]["search"], "-@Büro oder @Büro prio:a");
    assert_eq!(search[0]["chips"][1]["group"], 1);
    let titles = |name: &str| -> Vec<String> {
        let shown = json_out(&ok(
            server.samu(&["list", "--perspective", name, "--format", "json"], None)
        ));
        let mut titles: Vec<String> = shown
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    assert_eq!(titles("Gruppen"), ["Milch"]);
    ok(server.samu(
        &[
            "perspective",
            "search",
            "Gruppen",
            "--",
            "-@Büro",
            "oder",
            "@Büro",
            "\"oder\"",
        ],
        None,
    ));
    let search = json_out(&ok(server.samu(
        &["perspective", "search", "Gruppen", "--format", "json"],
        None,
    )));
    assert_eq!(search[0]["text"], "\"oder\"");
    assert!(
        titles("Gruppen").is_empty(),
        "\"oder\" is a word to search for"
    );
    ok(server.samu(
        &[
            "perspective",
            "search",
            "Gruppen",
            "--",
            "-@Büro",
            "or",
            "@Büro",
        ],
        None,
    ));
    assert_eq!(titles("Gruppen"), ["Angebot schreiben", "Milch", "Steuer"]);
    ok(server.samu(&["perspective", "delete", "Gruppen"], None));
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Morgen",
            "--icon",
            "🌅",
            "--blocks",
            "Büro=Kurz im Büro",
            ":inbox",
        ],
        None,
    ));
    let sections = |name: &str| -> Vec<(String, Vec<String>)> {
        let shown = json_out(&ok(
            server.samu(&["list", "--perspective", name, "--format", "json"], None)
        ));
        shown
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let mut titles: Vec<String> = s["tasks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t["title"].as_str().unwrap().to_owned())
                    .collect();
                titles.sort();
                (s["title"].as_str().unwrap().to_owned(), titles)
            })
            .collect()
    };
    let office = vec!["Angebot schreiben".to_owned(), "Steuer".to_owned()];
    assert_eq!(
        sections("Morgen"),
        [
            ("Kurz im Büro".to_owned(), office.clone()),
            ("inbox".to_owned(), vec!["Milch".to_owned()]),
        ]
    );
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[1]["blocks"], "Büro | Kurz im Büro, :inbox");

    // Without dedupe the inbox shows the office's tasks again, as in org.
    ok(server.samu(&["perspective", "dedupe", "Morgen", "off"], None));
    assert_eq!(sections("Morgen")[1].1.len(), 3);

    // One filter for every block, for the call (ADR 0116 §9): a completed
    // office task only with --all, in the office and, dedupe being off,
    // in the inbox as well.
    let added = json_out(&ok(
        server.samu(&["add", "Altlast @Büro", "--format", "json"], None)
    ));
    let old = added[0]["id"].as_str().unwrap().to_owned();
    ok(server.samu(&["done", &old], None));
    let with = |flag: &str| -> Vec<usize> {
        let shown = json_out(&ok(server.samu(
            &["list", "--perspective", "Morgen", flag, "--format", "json"],
            None,
        )));
        shown
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["tasks"].as_array().unwrap().len())
            .collect()
    };
    assert_eq!(with("--available"), [2, 3]);
    assert_eq!(with("--remaining"), [2, 3]);
    assert_eq!(with("--all"), [3, 4], "the completed one in both");
    assert_eq!(
        code(&server.samu(&["list", "--perspective", "Büro", "--remaining"], None)),
        1,
        "only for a block perspective"
    );

    // Plain: a heading before each block; tsv: the block first.
    let plain = ok(server.samu(&["list", "--perspective", "Morgen"], None));
    let plain = String::from_utf8_lossy(&plain.stdout);
    assert!(plain.contains("▸ Kurz im Büro (2)"), "{plain}");
    assert!(plain.contains("▸ inbox (3)"), "{plain}");
    let tsv = ok(server.samu(
        &["list", "--perspective", "Morgen", "--format", "tsv"],
        None,
    ));
    let tsv = String::from_utf8_lossy(&tsv.stdout);
    assert_eq!(tsv.lines().count(), 5);
    assert!(
        tsv.lines()
            .all(|l| l.starts_with("Kurz im Büro\t") || l.starts_with("inbox\t"))
    );

    // A plain perspective lists as before, without sections.
    let plain = json_out(&ok(
        server.samu(&["list", "--perspective", "Büro", "--format", "json"], None)
    ));
    assert_eq!(plain.as_array().unwrap().len(), office.len());
    assert!(plain[0]["tasks"].is_null());

    // What only a plain perspective has is refused on a block one; a block
    // of itself, of a block perspective, an unknown view, and blocks on a
    // perspective that is a block are refused.
    for refused in [
        vec!["perspective", "text", "Morgen", "angebot"],
        vec!["perspective", "filter", "Morgen", "all"],
        vec!["perspective", "blocks", "Morgen", "Morgen"],
        vec!["perspective", "blocks", "Morgen", ":forecast"],
        vec!["perspective", "blocks", "Morgen", "Büro="],
        vec!["perspective", "blocks", "Büro", ":today"],
        vec!["perspective", "dedupe", "Morgen", "vielleicht"],
        vec!["list", "--perspective", "Morgen", "--today"],
    ] {
        assert_eq!(code(&server.samu(&refused, None)), 1, "{refused:?}");
    }
    // Its blocks printed, then cleared: a plain perspective again.
    let blocks = json_out(&ok(server.samu(
        &["perspective", "blocks", "Morgen", "--format", "json"],
        None,
    )));
    assert_eq!(blocks[1]["block"], ":inbox");
    ok(server.samu(&["perspective", "blocks", "Morgen", "--clear"], None));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[1]["blocks"], "");
}

/// ADR 0143 §3, §4, §6: a block carries a search of its own, written as a
/// line; `detach` turns a reference into one, `extract` one into a new
/// perspective, each keeping the heading.
#[test]
fn a_block_carries_a_search_of_its_own() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["tag", "add", "Büro"], None));
    ok(server.samu(&["add", "Angebot schreiben @Büro"], None));
    ok(server.samu(&["add", "Steuer @Büro"], None));
    ok(server.samu(&["add", "Milch kaufen"], None));
    ok(server.samu(&["perspective", "add", "Büro", "@Büro"], None));
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Morgen",
            "--blocks",
            ":inbox=Eingang",
            "büro",
            "milch | Einkauf",
            "angebot",
        ],
        None,
    ));
    let lines = |name: &str| -> Vec<String> {
        let blocks = json_out(&ok(
            server.samu(&["perspective", "blocks", name, "--format", "json"], None)
        ));
        blocks
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["block"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        lines("Morgen"),
        [":inbox | Eingang", "Büro", "milch | Einkauf", "angebot"]
    );
    let sections = || -> Vec<(String, usize)> {
        let shown = json_out(&ok(server.samu(
            &["list", "--perspective", "Morgen", "--format", "json"],
            None,
        )));
        shown
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s["title"].as_str().unwrap().to_owned(),
                    s["tasks"].as_array().unwrap().len(),
                )
            })
            .collect()
    };
    // The inbox takes all three; with dedupe off each block shows its own.
    ok(server.samu(&["perspective", "dedupe", "Morgen", "off"], None));
    assert_eq!(
        sections(),
        [
            ("Eingang".to_owned(), 3),
            ("Büro".to_owned(), 2),
            ("Einkauf".to_owned(), 1),
            ("angebot".to_owned(), 1),
        ]
    );

    // A chip in a search line that names no tag is not found; a blank
    // heading, a block that is none, and a block of the wrong form are
    // refused; nothing changed.
    assert_eq!(
        code(&server.samu(&["perspective", "blocks", "Morgen", "@Nirgends"], None)),
        3
    );
    for refused in [
        vec!["perspective", "blocks", "Morgen", "milch | "],
        vec!["perspective", "detach", "Morgen", "1"],
        vec!["perspective", "detach", "Morgen", "9"],
        vec!["perspective", "extract", "Morgen", "2", "Neu"],
        vec!["perspective", "extract", "Morgen", "3", "büro"],
    ] {
        assert_eq!(code(&server.samu(&refused, None)), 1, "{refused:?}");
    }
    assert_eq!(lines("Morgen").len(), 4);

    // Detach: Büro becomes a copy of its search under the same heading.
    ok(server.samu(&["perspective", "detach", "Morgen", "2"], None));
    assert_eq!(lines("Morgen")[1], "@Büro | Büro");
    assert_eq!(sections()[1], ("Büro".to_owned(), 2));
    // Extract: the search becomes a perspective, the block points at it.
    let made = json_out(&ok(server.samu(
        &[
            "perspective",
            "extract",
            "Morgen",
            "4",
            "Angebote",
            "--format",
            "json",
        ],
        None,
    )));
    assert_eq!(made[0]["title"], "Angebote");
    assert_eq!(lines("Morgen")[3], "Angebote | angebot");
    assert_eq!(sections()[3], ("angebot".to_owned(), 1));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    let angebote = list
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["title"] == "Angebote")
        .expect("the new perspective is listed");
    assert_eq!(angebote["search"], "angebot");
}

/// ADR 0146 §4, §6: a block shows the note of a project or task, written
/// `:note #Project` or `:note <id>`; plain prints the note under its
/// heading, json carries it, and a line that names nothing is refused.
#[test]
fn a_block_shows_a_note() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let project = json_out(&ok(server.samu(
        &["project", "add", "Wochen Rückblick", "--format", "json"],
        None,
    )))[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(server.samu(
        &[
            "set",
            &project,
            "note",
            "--",
            "- [ ] Eingang leeren\n\nDann Projekte",
        ],
        None,
    ));
    let task = json_out(&ok(
        server.samu(&["add", "Tagesfokus", "--format", "json"], None)
    ))[0]["short"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Rückblick",
            "--blocks",
            ":note #\"Wochen Rückblick\" | Checkliste",
            &format!(":note {task}"),
            ":inbox",
        ],
        None,
    ));
    let blocks = json_out(&ok(server.samu(
        &["perspective", "blocks", "Rückblick", "--format", "json"],
        None,
    )));
    let lines: Vec<&str> = blocks
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["block"].as_str().unwrap())
        .collect();
    assert_eq!(
        lines,
        [
            ":note #\"Wochen Rückblick\" | Checkliste",
            &format!(":note {task}"),
            ":inbox"
        ]
    );

    let shown = json_out(&ok(server.samu(
        &["list", "--perspective", "Rückblick", "--format", "json"],
        None,
    )));
    assert_eq!(shown[0]["title"], "Checkliste");
    assert_eq!(shown[0]["note"], "- [ ] Eingang leeren\n\nDann Projekte");
    assert_eq!(shown[0]["tasks"].as_array().unwrap().len(), 0);
    assert_eq!(shown[1]["title"], "Tagesfokus");
    assert_eq!(shown[1]["note"], "");
    assert_eq!(shown[2]["tasks"].as_array().unwrap().len(), 1, "the inbox");
    let plain = stdout(&ok(
        server.samu(&["list", "--perspective", "Rückblick"], None)
    ));
    assert!(
        plain.starts_with(
            "▸ Checkliste\n  - [ ] Eingang leeren\n\n  Dann Projekte\n\n▸ Tagesfokus\n"
        ),
        "{plain}"
    );

    for refused in [
        ":note",
        ":note #Nirgends",
        ":note @Rückblick",
        ":notes",
        ":note 0000",
    ] {
        let out = server.samu(&["perspective", "blocks", "Rückblick", refused], None);
        assert_ne!(code(&out), 0, "{refused}");
    }
    assert_eq!(
        code(&server.samu(&["perspective", "blocks", "Rückblick", ":note 0000"], None)),
        3,
        "nothing found"
    );
    assert_eq!(
        code(&server.samu(&["perspective", "detach", "Rückblick", "1"], None)),
        1
    );
}

/// ae5a3206: `samu block` lets a task wait for another, the server's
/// availability says so, and `samu unblock` takes it back. Itself, twice
/// and a circle are refused.
#[test]
fn block_and_unblock() {
    let server = signed_in_server();
    let id = |title: &str| {
        let out = json_out(&server.samu(&["add", title, "--format", "json"], None));
        out[0]["id"].as_str().unwrap().to_string()
    };
    let (dach, gerüst) = (id("Dach decken"), id("Gerüst stellen"));
    json_out(&server.samu(&["block", &dach, &gerüst, "--format", "json"], None));

    let listed = json_out(&server.samu(&["blockers", &dach, "--format", "json"], None));
    assert_eq!(listed[0]["id"], gerüst.as_str());
    assert_eq!(listed[0]["title"], "Gerüst stellen");
    assert_eq!(listed[0]["open"], true);
    let shown = json_out(&server.samu(&["list", "--all", "--format", "json"], None));
    let row = shown
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == dach.as_str())
        .expect("the task is listed");
    assert_eq!(row["available"], false, "{row}");

    assert_eq!(code(&server.samu(&["block", &dach, &gerüst], None)), 1);
    assert_eq!(code(&server.samu(&["block", &dach, &dach], None)), 1);
    assert_eq!(code(&server.samu(&["block", &gerüst, &dach], None)), 1);

    assert_eq!(code(&server.samu(&["unblock", &dach, &gerüst], None)), 0);
    let listed = json_out(&server.samu(&["blockers", &dach, "--format", "json"], None));
    assert_eq!(listed, serde_json::json!([]));
    assert_eq!(code(&server.samu(&["unblock", &dach, &gerüst], None)), 3);
}

/// ADR 0091: a habit is captured with `habit:`, entered as done, failed
/// and paused through the CLI; the server computes the streak.
#[test]
fn a_habit_is_entered_and_counted() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let made = json_out(&ok(
        server.samu(&["add", "Wasser habit:3/d:Glas", "--format", "json"], None)
    ));
    let id = made[0]["id"].as_str().unwrap().to_owned();
    ok(server.samu(&["add", "Kein Habit"], None));

    // A probe that must find something: the habit, and only it.
    let list = json_out(&ok(
        server.samu(&["habit", "list", "--format", "json"], None)
    ));
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["title"], "Wasser");
    assert_eq!(list[0]["progress"], "0/3 Glas today");

    // Two taps, then the third reaches the goal; yesterday entered after.
    ok(server.samu(&["habit", "done", &id, "--amount", "2"], None));
    let shown = json_out(&ok(
        server.samu(&["habit", "show", &id, "--format", "json"], None)
    ));
    assert_eq!(shown[0]["today"], "partial");
    ok(server.samu(&["habit", "done", &id], None));
    ok(server.samu(
        &["habit", "done", &id, "--day", "gestern", "--amount", "3"],
        None,
    ));
    let shown = json_out(&ok(
        server.samu(&["habit", "show", &id, "--format", "json"], None)
    ));
    assert_eq!(shown[0]["today"], "done");
    assert_eq!(shown[0]["streak"], 2);
    assert!(shown[0]["marks"].as_str().unwrap().ends_with("##"));

    // A day in the future is refused before anything is sent.
    assert_ne!(
        code(&server.samu(&["habit", "done", &id, "--day", "2999-01-01"], None)),
        0
    );

    // The entries, and one taken back: today is partial again.
    let entries = json_out(&ok(
        server.samu(&["habit", "entries", &id, "--format", "json"], None)
    ));
    assert_eq!(entries.as_array().unwrap().len(), 3);
    // One day is the account's today, whatever this computer's zone: one
    // of these two is on another date than Berlin at any instant, so
    // before the fix it got yesterday's entry too or none at all.
    for tz in ["Etc/GMT+12", "Pacific/Kiritimati"] {
        let today = json_out(&ok(server.samu_in_zone(
            tz,
            &["habit", "entries", &id, "--days", "1", "--format", "json"],
        )));
        assert_eq!(today.as_array().unwrap().len(), 2, "TZ={tz}: {today}");
    }
    let last_tap = entries
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["amount"].is_null())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(server.samu(&["habit", "undo", &last_tap], None));
    let shown = json_out(&ok(
        server.samu(&["habit", "show", &id, "--format", "json"], None)
    ));
    assert_eq!(shown[0]["today"], "partial");

    // To avoid: a relapse today ends the run.
    ok(server.samu(&["habit", "set", &id, "avoid"], None));
    ok(server.samu(&["habit", "fail", &id], None));
    let shown = json_out(&ok(
        server.samu(&["habit", "show", &id, "--format", "json"], None)
    ));
    assert_eq!(shown[0]["today"], "fail");
    assert_eq!(shown[0]["progress"], "free 0 d");

    // A task that is no habit is not found; `none` makes a habit a task.
    let plain = json_out(&ok(server.samu(&["list", "--format", "json"], None)));
    let plain = plain
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["title"] == "Kein Habit")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(code(&server.samu(&["habit", "show", &plain], None)), 3);
    assert_ne!(code(&server.samu(&["habit", "set", &id, "oft"], None)), 0);
    ok(server.samu(&["habit", "set", &id, "none"], None));
    assert_eq!(code(&server.samu(&["habit", "show", &id], None)), 3);
}

/// ADR 0099 §7: `samu demo` fills an empty account; once is enough, the
/// second time is exit 1. Checked in the account's folders, not only in
/// the counts.
#[test]
fn demo_data_into_the_account() {
    let server = signed_in_server();
    let out = json_out(&server.samu(&["demo", "en", "--format", "json"], None));
    let tasks = out
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "tasks")
        .unwrap();
    assert_eq!(tasks["count"], 81);
    let projects = json_out(&server.samu(&["list", "--all", "--format", "json"], None));
    assert!(projects.as_array().unwrap().len() >= 81);

    // Now with content: under Demo, then a conflict.
    let again = server.samu(&["demo", "de"], None);
    assert_eq!(
        code(&again),
        0,
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert!(String::from_utf8_lossy(&again.stderr).contains("under the folder"));
    let third = server.samu(&["demo", "de"], None);
    assert_eq!(
        code(&third),
        1,
        "{}",
        String::from_utf8_lossy(&third.stderr)
    );
    assert_eq!(
        code(&server.samu(&["demo", "fr"], None)),
        2,
        "clap refuses another language"
    );
}

/// ADR 0149 §11: the matrix on the command line. `samu list --quadrants`
/// names each task's quadrant by the account's settings, a perspective
/// that is a matrix or groups by quadrant by its own; the three settings
/// and a perspective's own are set and shown.
#[test]
fn list_names_the_quadrant_and_the_matrix_has_settings() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let id_of = |out: Output| json_out(&ok(out))[0]["id"].as_str().unwrap().to_string();
    ok(server.samu(&["tag", "add", "heute"], None));
    ok(server.samu(&["tag", "add", "früh", "--parent", "heute"], None));
    let add = |text: &str| id_of(server.samu(&["add", text, "--format", "json"], None));
    let offer = add("Angebot !A");
    let bill = add("Rechnung !B @heute");
    let water = add("Gießen !C @früh");
    let idea = add("Idee");
    let talk = add("Vortrag !B !");
    let quadrants = |args: &[&str]| {
        let rows = json_out(&ok(server.samu(args, None)));
        let rows = rows.as_array().unwrap().clone();
        assert_eq!(rows.len(), 5, "every task is in the list");
        move |id: &str| {
            rows.iter().find(|r| r["id"] == id).unwrap()["quadrant"]
                .as_str()
                .map(str::to_owned)
        }
    };
    let list = ["list", "--quadrants", "--format", "json"];

    // The defaults: important from B, no tag and no flag make urgent.
    let of = quadrants(&list);
    assert_eq!(of(&offer).as_deref(), Some("schedule"));
    assert_eq!(of(&bill).as_deref(), Some("schedule"));
    assert_eq!(of(&water).as_deref(), Some("drop"));
    assert_eq!(of(&idea).as_deref(), Some("unsorted"));
    assert_eq!(of(&talk).as_deref(), Some("schedule"));
    // Without the option a list says nothing about quadrants.
    let rows = json_out(&ok(server.samu(&["list", "--format", "json"], None)));
    assert!(rows[0].get("quadrant").is_none());

    // The settings of the account.
    let value = |key: &str| {
        let rows = json_out(&ok(server.samu(&["settings", "--format", "json"], None)));
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .and_then(|r| r["value"].as_str().map(str::to_owned))
    };
    assert_eq!(value("matrix-important").as_deref(), Some("B"));
    assert_eq!(value("matrix-urgent-tag").as_deref(), Some(""));
    assert_eq!(value("matrix-flag").as_deref(), Some("off"));
    ok(server.samu(&["settings", "set", "matrix-urgent-tag", "heute"], None));
    ok(server.samu(&["settings", "set", "matrix-important", "a"], None));
    assert_eq!(value("matrix-important").as_deref(), Some("A"));
    assert_eq!(value("matrix-urgent-tag").as_deref(), Some("heute"));
    assert_eq!(
        code(&server.samu(&["settings", "set", "matrix-important", "C"], None)),
        1
    );
    assert_eq!(
        code(&server.samu(&["settings", "set", "matrix-urgent-tag", "morgen"], None)),
        3
    );
    let of = quadrants(&list);
    assert_eq!(of(&offer).as_deref(), Some("schedule"));
    // B is not important any more; the tag and the tag below it are urgent.
    assert_eq!(of(&bill).as_deref(), Some("delegate"));
    assert_eq!(of(&water).as_deref(), Some("delegate"));
    assert_eq!(of(&talk).as_deref(), Some("drop"));
    assert_eq!(of(&idea).as_deref(), Some("unsorted"));
    // plain: a column of its own.
    let plain = stdout(&ok(server.samu(&["list", "--quadrants"], None)));
    assert!(
        plain
            .lines()
            .any(|l| l.contains("delegate") && l.contains("Rechnung")),
        "{plain}"
    );

    // A matrix perspective with settings of its own: B again, and the flag.
    ok(server.samu(
        &["perspective", "add", "Zählt", "--matrix", "--filter", "all"],
        None,
    ));
    let own = |args: &[&str]| {
        let mut full = vec!["perspective", "matrix", "Zählt"];
        full.extend_from_slice(args);
        server.samu(&full, None)
    };
    ok(own(&["--important", "B", "--flag", "on"]));
    assert_eq!(code(&own(&["--important", "C"])), 1);
    let shown = json_out(&ok(own(&["--format", "json"])));
    assert_eq!(shown[0]["important"], "B");
    assert_eq!(shown[0]["flag"], "on");
    assert_eq!(shown[0]["urgent_tag"], "");
    let listed = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(listed[0]["view"], "matrix");
    let through = ["list", "--perspective", "Zählt", "--format", "json"];
    let of = quadrants(&through);
    assert_eq!(of(&offer).as_deref(), Some("schedule"));
    assert_eq!(of(&bill).as_deref(), Some("do"));
    assert_eq!(of(&water).as_deref(), Some("delegate"));
    assert_eq!(of(&talk).as_deref(), Some("do"));
    assert_eq!(of(&idea).as_deref(), Some("unsorted"));
    // One of its own goes, the other stays; with none left the field goes.
    ok(own(&["--important", "account"]));
    let shown = json_out(&ok(own(&["--format", "json"])));
    assert_eq!(shown[0]["important"], "");
    assert_eq!(shown[0]["flag"], "on");
    ok(own(&["--clear"]));
    let shown = json_out(&ok(own(&["--format", "json"])));
    assert!(shown[0]["matrix"].is_null());

    // A list that groups by quadrant names it as well; a completed task
    // has none.
    ok(server.samu(&["perspective", "view", "Zählt", "list"], None));
    ok(server.samu(
        &["perspective", "arrange", "Zählt", "--group", "quadrant"],
        None,
    ));
    ok(server.samu(&["done", &offer], None));
    let of = quadrants(&through);
    assert_eq!(of(&offer), None);
    assert_eq!(of(&bill).as_deref(), Some("delegate"));
    ok(server.samu(&["perspective", "view", "Zählt", "matrix"], None));
}

/// ADR 0115 §8: `samu list --columns` shows the table's columns, an action
/// group's estimate and worked time count its subtree, and a table
/// perspective brings its own columns.
#[test]
fn list_shows_columns_and_a_table_perspective_its_own() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let id_of = |out: Output| json_out(&ok(out))[0]["id"].as_str().unwrap().to_string();
    let group = id_of(server.samu(&["add", "Steuer ~1h", "--format", "json"], None));
    let child = id_of(server.samu(
        &["add", "Belege ~30m", "--parent", &group, "--format", "json"],
        None,
    ));
    ok(server.samu(&["set", &child, "properties.jira", "ST-7"], None));
    ok(server.samu(&["clock", "add", &child, "1h"], None));
    let later = id_of(server.samu(&["add", "Abgabe", "--format", "json"], None));
    ok(server.samu(&["block", &later, &child], None));

    let rows = json_out(&ok(server.samu(
        &[
            "list",
            "--columns",
            "estimate,worked,remaining,prop:jira,blocked_by",
            "--format",
            "json",
        ],
        None,
    )));
    let row = |id: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()["columns"]
            .clone()
    };
    // The group counts its subtree: 1h + 30m estimated, 1h worked below.
    assert_eq!(row(&group)["estimate"], 5400);
    assert_eq!(row(&group)["worked"], 3600);
    assert_eq!(row(&group)["remaining"], 1800);
    assert_eq!(row(&group)["prop:jira"], serde_json::Value::Null);
    assert_eq!(row(&group)["blocked_by"], serde_json::Value::Null);
    assert_eq!(
        row(&later)["blocked_by"],
        serde_json::json!([format!("samu:{child}")])
    );
    // Beyond the estimate: the rest is negative.
    assert_eq!(row(&child)["remaining"], -1800);
    assert_eq!(row(&child)["prop:jira"], "ST-7");

    // plain: a head, then short, the columns and the title.
    let plain = stdout(&ok(
        server.samu(&["list", "--columns", "worked,prop:jira"], None)
    ));
    let lines: Vec<&str> = plain.lines().collect();
    assert!(lines[0].starts_with("id"), "{plain}");
    assert!(lines[0].ends_with("title"), "{plain}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("1:00") && l.contains("ST-7") && l.ends_with("Belege")),
        "{plain}"
    );
    // tsv: no head, every column in place, empty ones too.
    let tsv = stdout(&ok(server.samu(
        &["list", "--columns", "priority,worked", "--format", "tsv"],
        None,
    )));
    assert!(
        tsv.lines().any(|l| l.ends_with("\t\t1:00\tBelege")),
        "{tsv}"
    );
    // Without a value: the default columns.
    let rows = json_out(&ok(
        server.samu(&["list", "--columns", "--format", "json"], None)
    ));
    let keys: Vec<&String> = rows[0]["columns"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["due", "estimate", "priority", "state", "worked"]);
    // Unknown and doubled columns are refused.
    assert_eq!(code(&server.samu(&["list", "--columns", "ist"], None)), 1);
    assert_eq!(
        code(&server.samu(&["list", "--columns", "due,due"], None)),
        1
    );

    // A table perspective: its columns on the server, used by list.
    ok(server.samu(
        &[
            "perspective",
            "add",
            "Zeit",
            "Belege",
            "--table",
            "--columns",
            "worked",
        ],
        None,
    ));
    let rows = json_out(&ok(
        server.samu(&["list", "--perspective", "Zeit", "--format", "json"], None)
    ));
    let keys: Vec<&String> = rows[0]["columns"]
        .as_object()
        .unwrap_or_else(|| panic!("{rows}"))
        .keys()
        .collect();
    assert_eq!(keys, ["worked"]);
    ok(server.samu(
        &[
            "perspective",
            "view",
            "Zeit",
            "table",
            "--columns",
            "estimate,prop:jira",
        ],
        None,
    ));
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(list[0]["view"], "table");
    assert_eq!(list[0]["columns"], "estimate,prop:jira");
    assert_eq!(
        list[0]["perspective"]["table"]["columns"],
        serde_json::json!(["estimate", "prop:jira"])
    );
    // As a list it keeps its columns, and list shows no table.
    ok(server.samu(&["perspective", "view", "Zeit", "list"], None));
    let rows = json_out(&ok(
        server.samu(&["list", "--perspective", "Zeit", "--format", "json"], None)
    ));
    assert!(rows[0].get("columns").is_none());
    let list = json_out(&ok(
        server.samu(&["perspective", "list", "--format", "json"], None)
    ));
    assert_eq!(
        list[0]["perspective"]["table"]["columns"],
        serde_json::json!(["estimate", "prop:jira"])
    );
    assert_ne!(
        code(&server.samu(
            &["perspective", "view", "Zeit", "table", "--columns", "x"],
            None
        )),
        0
    );
}

/// ADR 0123: a move and a delete with what came with it, read back from
/// the account's logbook through the route.
#[test]
fn the_logbook_shows_deleted_and_moved_newest_first() {
    let server = signed_in_server();
    let made = |args: &[&str]| -> String {
        json_out(&server.samu(args, None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let steuer = made(&["project", "add", "Steuer", "--format", "json"]);
    let exit = made(&["project", "add", "Exit", "--format", "json"]);
    let belege = made(&["add", "Belege", "--project", &steuer, "--format", "json"]);
    made(&["add", "Anruf", "--project", &steuer, "--format", "json"]);

    assert_eq!(
        code(&server.samu(&["set", &belege, "project", &format!("\"{exit}\"")], None)),
        0
    );
    assert_eq!(code(&server.samu(&["delete", &steuer], None)), 0);

    let all = json_out(&server.samu(&["logbook", "--since", "1h", "--format", "json"], None));
    let seen: Vec<(&str, &str)> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["kind"].as_str().unwrap(), e["title"].as_str().unwrap()))
        .collect();
    // One entry for the project and the task it sent to the inbox.
    assert_eq!(seen, [("deleted", "Steuer"), ("moved", "Belege")]);
    assert_eq!(all[0]["new_value"]["moved"], 1);
    assert_eq!(all[0]["deleted"], true);
    assert_eq!(all[1]["new_value"], exit.as_str());

    let moved = json_out(&server.samu(&["logbook", "--kind", "moved", "--format", "json"], None));
    assert_eq!(moved.as_array().unwrap().len(), 1);
    assert_eq!(
        code(&server.samu(&["logbook", "--kind", "verschoben"], None)),
        1
    );
}

/// ADR 0124 §3: a search names the hits another own scope alone shows,
/// on stderr, and does not list them.
#[test]
fn a_search_names_hits_in_another_own_scope() {
    let server = signed_in_server();
    let made = |args: &[&str]| -> String {
        json_out(&server.samu(args, None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    made(&["scope", "add", "Exit", "--except", "--format", "json"]);
    let steuer = made(&["project", "add", "Steuer", "--format", "json"]);
    made(&[
        "add",
        "Belege prüfen",
        "--project",
        &steuer,
        "--format",
        "json",
    ]);
    made(&["add", "Belege kaufen", "--format", "json"]);
    assert_eq!(
        code(&server.samu(&["set", &steuer, "own_scope", "Exit"], None)),
        0
    );

    let out = server.samu(
        &[
            "list",
            "--no-scope",
            "--search",
            "belege",
            "--format",
            "json",
        ],
        None,
    );
    let rows = json_out(&out);
    let titles: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Belege kaufen"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("1 more in scope Exit (--scope \"Exit\")"),
        "{stderr}"
    );
    // In that scope it is a row.
    let inside = json_out(&server.samu(
        &[
            "list", "--scope", "Exit", "--search", "belege", "--format", "json",
        ],
        None,
    ));
    assert!(
        inside
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["title"] == "Belege prüfen"),
        "{inside}"
    );
}

/// ADR 0128: `done` on a group with open children changes nothing and
/// exits 7, naming them; `--children lift` moves them out, `bulk done`
/// takes a group whose open children are picked too. Asked of the server.
#[test]
fn done_with_open_children_asks_for_children() {
    let server = signed_in_server();
    let add = |args: &[&str]| -> String {
        let mut all = vec!["add"];
        all.extend_from_slice(args);
        all.extend_from_slice(&["--format", "json"]);
        json_out(&server.samu(&all, None))[0]["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let group = add(&["Umzug"]);
    let child = add(&["Kartons", "--parent", &group]);
    let show = |id: &str| {
        json_out(&server.samu(&["show", id, "--format", "json"], None))[0]["object"].clone()
    };

    let asked = server.samu(&["done", &group], None);
    assert_eq!(code(&asked), 7);
    let stderr = String::from_utf8_lossy(&asked.stderr);
    assert!(stderr.contains("Kartons"), "{stderr}");
    assert!(
        show(&group).get("completed_at").is_none(),
        "nothing written"
    );

    let bulk = server.samu(&["bulk", "done", &group], None);
    assert_eq!(code(&bulk), 7);
    assert_eq!(
        code(&server.samu(&["bulk", "done", &group, &child], None)),
        0
    );
    assert!(show(&group)["completed_at"].is_string());
    assert!(show(&child)["completed_at"].is_string());

    let other = add(&["Bad"]);
    let rest = add(&["Fugen", "--parent", &other]);
    assert_eq!(
        code(&server.samu(&["drop", &other, "--children", "lift"], None)),
        0
    );
    assert!(show(&other)["dropped_at"].is_string());
    let rest = show(&rest);
    assert!(
        rest.get("parent").is_none_or(serde_json::Value::is_null),
        "{rest}"
    );
    assert!(rest.get("dropped_at").is_none(), "{rest}");
}

/// A transcript service for one test: answers every request with `text`
/// and counts them. It reads a request to the end of its body, as far as
/// `Content-Length` says.
fn transcript_service(
    text: &'static str,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::Read;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/v1/audio/transcriptions",
        listener.local_addr().unwrap()
    );
    let asked = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            while let Ok(n) = stream.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..n]);
                let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
                    continue;
                };
                let head = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
                let length: usize = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                if request.len() >= end + 4 + length {
                    break;
                }
            }
            counted.fetch_add(1, Ordering::SeqCst);
            let body = serde_json::json!({ "text": text }).to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, asked)
}

/// The attachments of a task once `done` holds for the first: the
/// transcript is made in the background.
fn attachments_when(
    server: &Server,
    task: &str,
    done: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    for _ in 0..200 {
        let all = json_out(&server.samu(&["attachments", task, "--format", "json"], None));
        if all.as_array().is_some_and(|a| a.first().is_some_and(&done)) {
            return all;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the attachment of {task} never got there");
}

/// ADR 0150 §6: `samu attach --replace` puts a new file under a drawing,
/// and under nothing else.
#[test]
fn attach_replace_gives_a_drawing_a_new_file() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Plan", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let first = server.dir.join("plan.excalidraw.svg");
    std::fs::write(&first, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    let attached = json_out(&server.samu(
        &["attach", &task, first.to_str().unwrap(), "--format", "json"],
        None,
    ));
    let id = attached[0]["id"].as_str().unwrap().to_string();
    assert_eq!(attached[0]["media_type"], "image/svg+xml");

    let next = server.dir.join("next.svg");
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\"><g/></svg>";
    std::fs::write(&next, text).unwrap();
    let replaced = server.samu(
        &[
            "attach",
            &id,
            next.to_str().unwrap(),
            "--replace",
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(
        code(&replaced),
        0,
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let replaced = json_out(&replaced);
    assert_eq!(replaced[0]["id"], id.as_str());
    assert_ne!(replaced[0]["blob"], attached[0]["blob"]);
    let all = json_out(&server.samu(&["attachments", &task, "--format", "json"], None));
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all[0]["name"], "plan.excalidraw.svg");
    assert_eq!(all[0]["blob"], replaced[0]["blob"]);
    assert_eq!(all[0]["size"], text.len());
    let hash = all[0]["blob"].as_str().unwrap();
    let back = server.samu(&["blob", "get", hash], None);
    assert_eq!(stdout(&back), text);

    // A file that is no SVG is not a drawing, and a picture keeps its file.
    let png = server.dir.join("x.png");
    std::fs::write(&png, b"not really a picture").unwrap();
    let wrong = server.samu(&["attach", &id, png.to_str().unwrap(), "--replace"], None);
    assert_ne!(code(&wrong), 0);
    let picture = json_out(&server.samu(
        &["attach", &task, png.to_str().unwrap(), "--format", "json"],
        None,
    ));
    let picture = picture[0]["id"].as_str().unwrap().to_string();
    let kept = server.samu(
        &["attach", &picture, next.to_str().unwrap(), "--replace"],
        None,
    );
    assert_ne!(code(&kept), 0);
    assert!(
        String::from_utf8_lossy(&kept.stderr).contains("not a drawing"),
        "{}",
        String::from_utf8_lossy(&kept.stderr)
    );
    let all = json_out(&server.samu(&["attachments", &task, "--format", "json"], None));
    assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
}

/// ADR 0150 §14: `samu session` names both editors of the server.
#[test]
fn session_names_the_editors_for_sketches_and_diagrams() {
    let server = Server::start_with_env(
        true,
        &[
            ("SAMU_DRAW_EDITOR", "https://draw.example/"),
            ("SAMU_DIAGRAM_EDITOR", "https://draw.example/drawio/"),
        ],
    );
    assert_eq!(
        code(&server.samu(&["login", "--password-stdin"], Some(PASSWORD))),
        0
    );
    let session = json_out(&server.samu(&["session", "--format", "json"], None));
    assert_eq!(session[0]["draw_editor"], "https://draw.example/");
    assert_eq!(session[0]["diagram_editor"], "https://draw.example/drawio/");
}

/// ADR 0150 §14: a diagram is replaced as a sketch is.
#[test]
fn attach_replace_gives_a_diagram_a_new_file() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Plan", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let first = server.dir.join("plan.drawio.svg");
    std::fs::write(&first, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    let attached = json_out(&server.samu(
        &["attach", &task, first.to_str().unwrap(), "--format", "json"],
        None,
    ));
    let id = attached[0]["id"].as_str().unwrap().to_string();
    let next = server.dir.join("next.svg");
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\"><g/></svg>";
    std::fs::write(&next, text).unwrap();
    let replaced = server.samu(&["attach", &id, next.to_str().unwrap(), "--replace"], None);
    assert_eq!(
        code(&replaced),
        0,
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let all = json_out(&server.samu(&["attachments", &task, "--format", "json"], None));
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all[0]["name"], "plan.drawio.svg");
    assert_ne!(all[0]["blob"], attached[0]["blob"]);
    assert_eq!(all[0]["size"], text.len());
}

/// ADR 0140 §3: `samu attach --transcribe` asks with the attachment,
/// `samu transcribe` for one that is there; the text shows in
/// `samu attachments`.
#[test]
fn transcribe_asks_and_attachments_show_the_text() {
    let (url, asked) = transcript_service("Buy oat milk.");
    let server = Server::start_with_env(true, &[("SAMU_TRANSCRIBE_URL", &url)]);
    assert_eq!(
        code(&server.samu(&["login", "--password-stdin"], Some(PASSWORD))),
        0
    );
    let task = json_out(&server.samu(&["add", "Offer", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let file = server.dir.join("memo.m4a");
    std::fs::write(&file, b"not really sound").unwrap();
    let attached = json_out(&server.samu(
        &[
            "attach",
            &task,
            file.to_str().unwrap(),
            "--transcribe",
            "--format",
            "json",
        ],
        None,
    ));
    let id = attached[0]["id"].as_str().unwrap().to_string();
    let all = attachments_when(&server, &task, |a| a["transcript"].is_string());
    assert_eq!(all[0]["transcript"], "Buy oat milk.");
    assert!(all[0]["transcript_state"].is_null(), "{all}");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);

    // Asked again by the end of its id: it waits, then the text is there.
    let again = server.samu(
        &["transcribe", &id[id.len() - 8..], "--format", "json"],
        None,
    );
    assert_eq!(
        code(&again),
        0,
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let again = json_out(&again);
    assert_eq!(again[0]["id"], id.as_str());
    assert_eq!(again[0]["transcript_state"], "pending");
    attachments_when(&server, &task, |a| a["transcript_state"].is_null());
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2);

    // The task is no attachment; an id that names nothing is not found.
    assert_eq!(code(&server.samu(&["transcribe", &task], None)), 3);
    assert_eq!(
        code(&server.samu(
            &["transcribe", "01936f5e-8a00-7c3e-9b1a-3f2d4c5b6f99"],
            None
        )),
        3
    );
    // A picture has no transcript.
    let picture = server.dir.join("board.png");
    std::fs::write(&picture, b"not really a picture").unwrap();
    let refused = server.samu(
        &["attach", &task, picture.to_str().unwrap(), "--transcribe"],
        None,
    );
    assert_eq!(code(&refused), 1);
}

/// ADR 0140 §1: a server without a transcript service drops what an
/// attachment asked for, and `samu transcribe` says what is missing.
#[test]
fn transcribe_without_a_service_says_so() {
    let server = Server::start(true);
    assert_eq!(
        code(&server.samu(&["login", "--password-stdin"], Some(PASSWORD))),
        0
    );
    let task = json_out(&server.samu(&["add", "Offer", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let file = server.dir.join("memo.m4a");
    std::fs::write(&file, b"not really sound").unwrap();
    let attached = json_out(&server.samu(
        &[
            "attach",
            &task,
            file.to_str().unwrap(),
            "--transcribe",
            "--format",
            "json",
        ],
        None,
    ));
    let id = attached[0]["id"].as_str().unwrap().to_string();
    let all = attachments_when(&server, &task, |a| a["transcript_state"].is_null());
    assert!(all[0]["transcript"].is_null(), "{all}");
    let refused = server.samu(&["transcribe", &id], None);
    assert_eq!(code(&refused), 1);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("SAMU_TRANSCRIBE_URL"), "{said}");
}

/// ADR 0141: a pasted list becomes items, which tick, move and turn into
/// subtasks and back; the server holds what the answers claim.
#[test]
fn a_checklist_is_typed_ticked_moved_and_converted() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Einkauf", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_owned();
    let list = |server: &Server| {
        json_out(&server.samu(&["checklist", "list", &task, "--format", "json"], None))
    };

    let made = json_out(&server.samu(
        &["checklist", "add", &task, "-", "--format", "json"],
        Some("- [ ] Milch\n* Brot\n1. Eier\n[x] Salz\n\n"),
    ));
    assert_eq!(made.as_array().unwrap().len(), 4, "{made}");
    let items = list(&server);
    let texts: Vec<&str> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Milch", "Brot", "Eier", "Salz"]);
    assert_eq!(items[3]["checked"], true, "a ticked box ticks the item");
    assert_eq!(items[0]["checked"], false);
    let milch = items[0]["id"].as_str().unwrap().to_owned();
    let eier = items[2]["id"].as_str().unwrap().to_owned();

    assert_eq!(code(&server.samu(&["checklist", "check", &milch], None)), 0);
    assert_eq!(
        code(&server.samu(&["checklist", "edit", &eier, "Zehn Eier"], None)),
        0
    );
    // Only an item is ticked, renamed or removed: a task is refused, by
    // its full id (one request for the object) and by a short one.
    for reference in [task.as_str(), &task[task.len() - 8..]] {
        for command in [
            vec!["checklist", "check", reference],
            vec!["checklist", "uncheck", reference],
            vec!["checklist", "edit", reference, "x"],
            vec!["checklist", "rm", reference],
        ] {
            let out = server.samu(&command, None);
            assert_eq!(code(&out), 1, "{command:?}");
            assert!(
                String::from_utf8_lossy(&out.stderr).contains("is not a checklist item"),
                "{command:?}: {out:?}"
            );
        }
    }
    // An item is one line with something on it, here and on the server.
    for bad in ["", "  ", "Zehn\nEier"] {
        let out = server.samu(&["checklist", "edit", &eier, bad], None);
        assert_eq!(code(&out), 1, "{bad:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("one line of text"),
            "{bad:?}"
        );
    }
    assert_eq!(
        code(&server.samu(&["checklist", "move", &eier, "1"], None)),
        0
    );
    let items = list(&server);
    let texts: Vec<&str> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Zehn Eier", "Milch", "Brot", "Salz"]);
    assert_eq!(items[1]["checked"], true);
    // A place outside the list is refused, and nothing moves.
    assert_ne!(
        code(&server.samu(&["checklist", "move", &eier, "9"], None)),
        0
    );

    // `show --full` carries the list.
    let full = json_out(&server.samu(&["show", &task, "--full", "--format", "json"], None));
    assert_eq!(full[0]["checklist"].as_array().unwrap().len(), 4, "{full}");

    // An item becomes a subtask, completed because it was ticked.
    let sub = json_out(&server.samu(
        &["checklist", "to-subtask", &milch, "--format", "json"],
        None,
    ));
    let sub = sub[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(list(&server).as_array().unwrap().len(), 3);
    let shown = json_out(&server.samu(&["show", &sub, "--format", "json"], None));
    assert_eq!(shown[0]["title"], "Milch");
    assert_eq!(shown[0]["object"]["parent"], task);
    assert!(shown[0]["object"]["completed_at"].is_string(), "{shown}");
    // ... and back.
    assert_eq!(
        code(&server.samu(&["checklist", "from-subtask", &sub], None)),
        0
    );
    let items = list(&server);
    assert_eq!(items.as_array().unwrap().len(), 4);
    assert_eq!(items[3]["text"], "Milch");
    assert_eq!(items[3]["checked"], true);
    // A subtask with a flag is refused and stays.
    let flagged = json_out(&server.samu(
        &[
            "add", "Wichtig", "--parent", &task, "--flag", "--format", "json",
        ],
        None,
    ));
    let flagged = flagged[0]["id"].as_str().unwrap().to_owned();
    assert_ne!(
        code(&server.samu(&["checklist", "from-subtask", &flagged], None)),
        0
    );
    assert_eq!(list(&server).as_array().unwrap().len(), 4);

    // The whole list in both directions: the flagged subtask stays.
    let out = server.samu(&["checklist", "to-subtasks", &task], None);
    assert_eq!(code(&out), 0);
    assert_eq!(list(&server).as_array().unwrap().len(), 0);
    let out = server.samu(&["checklist", "from-subtasks", &task], None);
    assert_eq!(code(&out), 0);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("stays a subtask"),
        "{out:?}"
    );
    let items = list(&server);
    assert_eq!(items.as_array().unwrap().len(), 4);
    let texts: Vec<&str> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["text"].as_str().unwrap())
        .collect();
    assert!(!texts.contains(&"Wichtig"), "{texts:?}");

    let eier = items[1]["short"].as_str().unwrap().to_owned();
    assert_eq!(code(&server.samu(&["checklist", "rm", &eier], None)), 0);
    assert_eq!(list(&server).as_array().unwrap().len(), 3);

    // A subtask with a comment on it is refused, named, and stays with its
    // comment: deleting the task would take the comment along.
    let talked = json_out(&server.samu(
        &["add", "Besprochen", "--parent", &task, "--format", "json"],
        None,
    ));
    let talked = talked[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(code(&server.samu(&["comment", &talked, "Stand"], None)), 0);
    let out = server.samu(&["checklist", "from-subtask", &talked], None);
    assert_ne!(code(&out), 0);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("comments"),
        "{out:?}"
    );
    // Neither it nor the flagged one converts, so the whole list is refused.
    assert_ne!(
        code(&server.samu(&["checklist", "from-subtasks", &task], None)),
        0
    );
    let comments = json_out(&server.samu(&["comments", &talked, "--format", "json"], None));
    assert_eq!(comments.as_array().unwrap().len(), 1, "{comments}");
    assert_eq!(list(&server).as_array().unwrap().len(), 3);
}

/// Stands before a server and counts the requests for the whole account
/// that pass. Every request of `samu` is a connection of its own.
struct Counting {
    url: String,
    whole: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl Counting {
    fn before(server: &Server) -> Self {
        use std::io::Read;
        use std::net::{Shutdown, TcpListener, TcpStream};
        use std::sync::atomic::Ordering;

        let upstream = server.url.trim_start_matches("http://").to_string();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let whole = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = whole.clone();
        // Ends with the test process; nothing waits for it.
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let Ok(mut client) = client else { continue };
                let Ok(mut server) = TcpStream::connect(&upstream) else {
                    continue;
                };
                // The request line arrives with the first bytes.
                let mut first = [0_u8; 512];
                let Ok(read) = client.read(&mut first) else {
                    continue;
                };
                if first[..read].starts_with(b"GET /changes?after=0 ") {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                if server.write_all(&first[..read]).is_err() {
                    continue;
                }
                let (Ok(mut from_client), Ok(mut to_server)) =
                    (client.try_clone(), server.try_clone())
                else {
                    continue;
                };
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut from_client, &mut to_server);
                    let _ = to_server.shutdown(Shutdown::Write);
                });
                let _ = std::io::copy(&mut server, &mut client);
                let _ = client.shutdown(Shutdown::Both);
            }
        });
        Self { url, whole }
    }

    /// Runs `samu` through here and says how often it fetched the account.
    fn fetches(&self, server: &Server, args: &[&str]) -> (Output, usize) {
        use std::sync::atomic::Ordering;
        let before = self.whole.load(Ordering::SeqCst);
        let output = run_samu(&self.url, &server.dir, args, None);
        (output, self.whole.load(Ordering::SeqCst) - before)
    }
}

/// A short id is resolved from the whole account, and most commands read
/// it again: one run fetches it once, and again only after it wrote.
#[test]
fn a_command_fetches_the_account_once() {
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Hobeln", "--format", "json"], None))[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let short = &task[task.len() - 8..];
    assert_eq!(
        code(&server.samu(&["comment", &task, "Erster Span"], None)),
        0
    );
    let counting = Counting::before(&server);

    // The probe that must find something: by its full id, `show` needs
    // one object and no account; by a short one it needs the account.
    let (shown, fetched) = counting.fetches(&server, &["show", &task, "--format", "json"]);
    assert_eq!(code(&shown), 0);
    assert_eq!(fetched, 0);
    let (shown, fetched) = counting.fetches(&server, &["show", short, "--format", "json"]);
    assert_eq!(json_out(&shown)[0]["id"], task.as_str());
    assert_eq!(fetched, 1);

    for command in ["comments", "reminders", "attachments"] {
        let (output, fetched) = counting.fetches(&server, &[command, short, "--format", "json"]);
        assert_eq!(code(&output), 0, "{command}");
        assert_eq!(fetched, 1, "{command}");
    }
    let (comments, _) = counting.fetches(&server, &["comments", short, "--format", "json"]);
    assert_eq!(json_out(&comments)[0]["body"], "Erster Span");

    // What a run wrote, the next one sees: nothing is kept between runs.
    assert_eq!(
        code(&server.samu(&["comment", short, "Zweiter Span"], None)),
        0
    );
    let (comments, fetched) = counting.fetches(&server, &["comments", short, "--format", "json"]);
    assert_eq!(json_out(&comments).as_array().unwrap().len(), 2);
    assert_eq!(fetched, 1);
}

/// ADR 0153 §7, §8: `samu handover service` sets, shows and forgets the
/// note service without ever showing its token, and `samu handover`
/// sends a task there with its file.
#[test]
fn handover_sends_a_task_to_the_note_service() {
    use std::sync::atomic::Ordering;
    // Any service that takes a POST will do: this one counts them.
    let (url, asked) = transcript_service("taken");
    let server = signed_in_server();
    let task = json_out(&server.samu(&["add", "Offer // two firms", "--format", "json"], None));
    let task = task[0]["id"].as_str().unwrap().to_string();
    let file = server.dir.join("offer.txt");
    std::fs::write(&file, b"42").unwrap();
    json_out(&server.samu(
        &["attach", &task, file.to_str().unwrap(), "--format", "json"],
        None,
    ));

    // No service yet: nothing to show, nothing to hand over to.
    assert_eq!(
        code(&server.samu(&["handover", "service", "show"], None)),
        3
    );
    let early = server.samu(&["handover", &task], None);
    assert_eq!(code(&early), 1);
    assert!(
        String::from_utf8_lossy(&early.stderr).contains("no note service"),
        "{}",
        String::from_utf8_lossy(&early.stderr)
    );
    assert_eq!(code(&server.samu(&["handover"], None)), 2, "needs an id");

    let set = json_out(&server.samu(
        &[
            "handover",
            "service",
            "set",
            &url,
            "--note-format",
            "markdown",
            "--token-stdin",
            "--format",
            "json",
        ],
        Some("s3cret\n"),
    ));
    assert_eq!(set[0]["url"], url.as_str(), "{set}");
    assert_eq!(set[0]["format"], "markdown");
    assert_eq!(set[0]["token"], true);
    assert!(!set.to_string().contains("s3cret"), "{set}");
    // Only the address again: format and token stay.
    let kept = json_out(&server.samu(
        &["handover", "service", "set", &url, "--format", "json"],
        None,
    ));
    assert_eq!(kept[0]["format"], "markdown", "{kept}");
    assert_eq!(kept[0]["token"], true, "{kept}");
    let session = json_out(&server.samu(&["session", "--format", "json"], None));
    assert_eq!(session[0]["handover"], true, "{session}");

    let sent = json_out(&server.samu(
        &["handover", &task[task.len() - 8..], "--format", "json"],
        None,
    ));
    assert_eq!(sent[0]["id"], task.as_str(), "{sent}");
    assert_eq!(sent[0]["tasks"], 1);
    assert_eq!(sent[0]["files"], 1);
    assert_eq!(sent[0]["bytes"], 2);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "one request reached it");

    // An address a server does not send to.
    let refused = server.samu(
        &["handover", "service", "set", "http://notes.example/in"],
        None,
    );
    assert_eq!(code(&refused), 1);

    assert_eq!(
        code(&server.samu(&["handover", "service", "remove"], None)),
        0
    );
    assert_eq!(
        code(&server.samu(&["handover", "service", "show"], None)),
        3
    );
    let session = json_out(&server.samu(&["session", "--format", "json"], None));
    assert!(session[0]["handover"].is_null(), "{session}");
}

/// Noon of tomorrow, as `samu alarms --to` reads it.
fn tomorrow_noon() -> String {
    let tomorrow = jiff::Zoned::now().date().tomorrow().unwrap();
    format!("{tomorrow}T12:00:00Z")
}

/// ADR 0157 §9: a block on one day, and a template's occurrence moved and
/// skipped for one day; deleting the stand-in draws the occurrence again.
#[test]
fn timebox_blocks_are_placed_moved_and_skipped() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let occurrences = |from: &str, to: &str| -> Vec<(String, String)> {
        let found = json_out(&server.samu(
            &[
                "timebox",
                "occurrences",
                "--from",
                from,
                "--to",
                to,
                "--format",
                "json",
            ],
            None,
        ));
        found
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                (
                    o["title"].as_str().unwrap().to_string(),
                    o["start"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    // Whole days, so the answers do not hang on the account's zone.
    ok(server.samu(
        &["timebox", "add", "Abends", "--window", "mo-di 00:00-00:00"],
        None,
    ));
    ok(server.samu(
        &["timebox", "add", "Brief", "--at", "2026-12-09 08:00-09:30"],
        None,
    ));
    ok(server.samu(
        &["timebox", "add", "Brief", "--at", "2026-12-10 08:00-09:00"],
        None,
    ));
    let list = json_out(&server.samu(&["timebox", "list", "--format", "json"], None));
    assert_eq!(
        list.as_array().map(Vec::len),
        Some(1),
        "templates only: {list}"
    );
    let list = json_out(&server.samu(&["timebox", "list", "--blocks", "--format", "json"], None));
    assert_eq!(list.as_array().map(Vec::len), Some(3), "{list}");
    assert_eq!(occurrences("2026-12-09", "2026-12-09").len(), 1);
    assert_ne!(
        code(&server.samu(&["timebox", "add", "x", "--at", "morgen 8-9"], None)),
        0
    );

    // Monday moved into Wednesday's evening, Tuesday skipped.
    ok(server.samu(
        &[
            "timebox",
            "move",
            "Abends",
            "2026-12-07",
            "--at",
            "2026-12-09 18:00-20:00",
        ],
        None,
    ));
    ok(server.samu(&["timebox", "skip", "abends", "2026-12-08"], None));
    let week = occurrences("2026-12-07", "2026-12-09");
    let titles: Vec<&str> = week.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(titles, vec!["Brief", "Abends"], "{week:?}");
    assert_ne!(
        code(&server.samu(&["timebox", "skip", "Abends", "2026-12-08"], None)),
        0,
        "skipped already"
    );
    // The skip deleted: Tuesday is back.
    let list = json_out(&server.samu(&["timebox", "list", "--blocks", "--format", "json"], None));
    let skip = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            r["windows"]
                .as_str()
                .unwrap_or_default()
                .starts_with("skips")
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    ok(server.samu(&["timebox", "delete", &skip], None));
    assert_eq!(occurrences("2026-12-08", "2026-12-08").len(), 1);
}

/// ADR 0157 §7: `samu timebox` makes, lists, changes and deletes a
/// timebox; a window or a search that does not hold is refused.
#[test]
fn timeboxes_are_made_listed_changed_and_deleted() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    ok(server.samu(&["tag", "add", "vibecoding"], None));
    ok(server.samu(
        &[
            "timebox",
            "add",
            "Abends",
            "--window",
            "mo-fr 17:00-19:00",
            "--color",
            "teal",
            "@vibecoding",
            "prototyp",
        ],
        None,
    ));
    let list = json_out(&server.samu(&["timebox", "list", "--format", "json"], None));
    assert_eq!(list.as_array().map(Vec::len), Some(1), "{list}");
    assert_eq!(list[0]["title"], "Abends");
    assert_eq!(list[0]["windows"], "mo,di,mi,do,fr 17:00-19:00");
    assert_eq!(list[0]["search"], "@vibecoding prototyp");
    assert_eq!(list[0]["color"], "teal");
    assert_eq!(list[0]["hide"], "");

    ok(server.samu(
        &[
            "timebox",
            "set",
            "abends",
            "--hide",
            "on",
            "--window",
            "sa 22:00-02:00",
            "--window",
            "so 10:00-12:00",
            "--search",
            "",
            "--no-color",
        ],
        None,
    ));
    let list = json_out(&server.samu(&["timebox", "list", "--format", "json"], None));
    assert_eq!(list[0]["windows"], "sa 22:00-02:00; so 10:00-12:00");
    assert_eq!(list[0]["search"], "");
    assert_eq!(list[0]["hide"], "hide");
    assert!(list[0]["color"].is_null(), "{list}");

    assert_ne!(
        code(&server.samu(
            &["timebox", "set", "Abends", "--window", "xx 08:00-09:00"],
            None
        )),
        0
    );
    assert_eq!(
        code(&server.samu(&["timebox", "add", "x", "@Nirgends"], None)),
        3,
        "a tag that is not there"
    );
    assert_eq!(
        code(&server.samu(&["timebox", "set", "Keine", "--hide", "on"], None)),
        3
    );
    assert_ne!(
        code(&server.samu(&["timebox", "add", "ABENDS"], None)),
        0,
        "a name taken"
    );

    // ADR 0157 §2: Saturday 2026-12-12 22:00 to Sunday 02:00, and Sunday
    // morning.
    let found = json_out(&server.samu(
        &[
            "timebox",
            "occurrences",
            "--from",
            "2026-12-12",
            "--to",
            "2026-12-13",
            "--format",
            "json",
        ],
        None,
    ));
    assert_eq!(found.as_array().map(Vec::len), Some(2), "{found}");
    assert_eq!(found[0]["title"], "Abends");
    assert_ne!(
        code(&server.samu(&["timebox", "occurrences", "--from", "gestern"], None)),
        0
    );

    // ADR 0157 §4: a box without windows is never open; with --hide its
    // tasks leave the list, but its own list and a search find them.
    let made = json_out(&server.samu(&["add", "Prototyp @vibecoding", "--format", "json"], None));
    let prototyp = made[0]["id"].as_str().unwrap().to_string();
    ok(server.samu(&["add", "Steuer"], None));
    ok(server.samu(&["timebox", "add", "Nie", "--hide", "@vibecoding"], None));
    let titles = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["list", "--format", "json"];
        all.extend_from_slice(args);
        let listed = json_out(&server.samu(&all, None));
        let mut titles: Vec<String> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["title"].as_str().unwrap_or_default().to_string())
            .collect();
        titles.sort();
        titles
    };
    assert_eq!(titles(&[]), vec!["Steuer"]);
    assert_eq!(titles(&["--timebox", "nie"]), vec!["Prototyp"]);
    assert_eq!(titles(&["--search", "Prototyp"]), vec!["Prototyp"]);
    assert_eq!(code(&server.samu(&["list", "--timebox", "Keine"], None)), 3);
    ok(server.samu(&["timebox", "set", "Nie", "--hide", "off"], None));
    assert_eq!(titles(&[]), vec!["Prototyp", "Steuer"]);
    ok(server.samu(&["timebox", "delete", "Nie"], None));

    // ADR 0157 §5: open only in the first minute of every day. Clocking
    // into its task says when it opens; while the clock runs its end is
    // an alarm.
    ok(server.samu(
        &[
            "timebox",
            "add",
            "Kurz",
            "--window",
            "mo-so 00:00-00:01",
            "@vibecoding",
        ],
        None,
    ));
    let clocked = ok(server.samu(&["clock", "in", &prototyp], None));
    let said = String::from_utf8_lossy(&clocked.stderr).to_string();
    let minute = jiff::Zoned::now().strftime("%H:%M").to_string();
    if minute != "00:00" {
        assert!(said.contains("Kurz is from"), "{said}");
    }
    let alarms = json_out(&server.samu(
        &["alarms", "--to", &tomorrow_noon(), "--format", "json"],
        None,
    ));
    assert!(
        alarms
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "timebox"
                && a["title"] == "Kurz"
                && a["id"] == prototyp.as_str()),
        "{alarms}"
    );
    let none = json_out(&server.samu(
        &[
            "alarms",
            "--to",
            &tomorrow_noon(),
            "--no-timeboxes",
            "--format",
            "json",
        ],
        None,
    ));
    assert!(
        !none
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "timebox"),
        "{none}"
    );
    ok(server.samu(&["clock", "out"], None));
    ok(server.samu(&["timebox", "delete", "Kurz"], None));

    // ADR 0157 §5: a day's report, planned against clocked. The box is
    // all of Monday 2026-12-07, so the answer does not hang on the
    // account's zone: the clock's share in the day lies inside it.
    ok(server.samu(
        &[
            "timebox",
            "add",
            "Tag",
            "--window",
            "mo 00:00-00:00",
            "@vibecoding",
        ],
        None,
    ));
    ok(server.samu(
        &[
            "clock",
            "add",
            &prototyp,
            "--start",
            "2026-12-06T23:00:00Z",
            "--end",
            "2026-12-07T12:00:00Z",
        ],
        None,
    ));
    let report = json_out(&server.samu(
        &[
            "report",
            "--from",
            "2026-12-07",
            "--to",
            "2026-12-07",
            "--part",
            "timeboxes",
            "--format",
            "json",
        ],
        None,
    ));
    let row = report
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["what"] == "Tag")
        .cloned()
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(row["part"], "timeboxes");
    assert_eq!(row["planned"].as_i64(), Some(24 * 3600), "{row}");
    assert!(row["clocked"].as_i64().unwrap() > 0, "{row}");
    assert_eq!(row["outside"], 0, "{row}");
    ok(server.samu(&["timebox", "delete", "Tag"], None));

    ok(server.samu(&["timebox", "delete", "Abends"], None));
    assert!(
        stdout(&ok(server.samu(&["timebox", "list"], None)))
            .trim()
            .is_empty()
    );
}

/// ADR 0158 §4: `samu settings set location` takes both degrees at once,
/// `samu sun` then gives a line per day; without a location nothing, with
/// a hint on stderr.
#[test]
fn the_sun_follows_the_location() {
    let server = signed_in_server();
    let ok = |out: Output| {
        assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let none = ok(server.samu(&["sun", "--from", "2026-12-21", "--format", "json"], None));
    assert_eq!(json_out(&none), serde_json::json!([]));
    assert!(String::from_utf8_lossy(&none.stderr).contains("no location"));

    for bad in ["52.52", "95,13", "nord,ost"] {
        assert_eq!(
            code(&server.samu(&["settings", "set", "location", bad], None)),
            1,
            "{bad}"
        );
    }
    ok(server.samu(&["settings", "set", "location", "52.5167,13.405"], None));
    let shown = json_out(&server.samu(&["settings", "--format", "json"], None));
    assert!(
        shown
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == "location" && r["value"] == "52.52,13.41"),
        "{shown}"
    );

    let week = json_out(&ok(server.samu(
        &[
            "sun",
            "--from",
            "2026-12-21",
            "--to",
            "2026-12-27",
            "--format",
            "json",
        ],
        None,
    )));
    let week = week.as_array().unwrap();
    assert_eq!(week.len(), 7);
    assert_eq!(week[0]["date"], "2026-12-21");
    for day in week {
        for key in ["dawn", "sunrise", "sunset", "dusk"] {
            assert!(day[key].is_string(), "{key} in {day}");
        }
        assert!(day["polar"].is_null(), "{day}");
        assert!(day["dawn"].as_str() < day["sunrise"].as_str());
        assert!(day["sunset"].as_str() < day["dusk"].as_str());
    }

    // Far north in December: no sunrise, twilight around noon.
    ok(server.samu(&["settings", "set", "location", "69.65,18.96"], None));
    let north = json_out(&ok(
        server.samu(&["sun", "--from", "2026-12-21", "--format", "json"], None)
    ));
    assert_eq!(north[0]["polar"], "night", "{north}");
    assert!(north[0]["sunrise"].is_null() && north[0]["dawn"].is_string());

    ok(server.samu(&["settings", "set", "location", "none"], None));
    let none = ok(server.samu(&["sun", "--format", "json"], None));
    assert_eq!(json_out(&none), serde_json::json!([]));
    assert_ne!(code(&server.samu(&["sun", "--from", "gestern"], None)), 0);
}
