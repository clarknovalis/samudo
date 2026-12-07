# HTTP API

Every client of samudo, the web UI included, uses this API and nothing
else. The [command line](cli.md) covers all of it, so `samu <command>
--format json` is the quickest way to see a response. The wire types are
the Rust crate `samu-api` (serde only, versioned on its own, named
`samudo-api` for crates.io); JSON
examples of every type are in
[`crates/samu-api/tests/fixtures/`](../crates/samu-api/tests/fixtures/).

## Conventions

- Ids are UUIDv7, timestamps ISO 8601 in UTC with `Z`, lengths of time
  ISO 8601 durations (`PT15M`, `P2D`).
- A date is `{"date": "2026-11-20"}` (a whole day, no zone) or
  `{"at": "2026-11-20T09:00:00+01:00[Europe/Berlin]"}` (an instant with
  its zone).
- Fields a reader does not know are kept; enum values from a newer version
  read as `unknown` and are never written back.
- Errors are a status code with
  `{"error": "not_found", "message": "…"}`; kinds include `unauthorized`,
  `not_found`, `offline` (a replica without its server).

## Signing in

```http
POST /login
{"account": "private", "password": "…", "device": "laptop"}
```

answers with a session `token` and its expiry, and sets a cookie for
browsers. Send the token as `Authorization: Bearer <token>`. With
`"kind": "agent"` the session is an agent's: what it writes is marked as
such. `GET /session` shows the session and the account's zone and
settings; `POST /logout` ends it.

Pairing: `POST /pair/code` (with the password again) makes a one-time code
for ten minutes; `POST /pair` trades it for a session on the new device.

## Reading

Every route below that takes `scope=<id>` also takes `focus=<id>`, a
folder, project or tag that narrows inside the scope (ADR 0155);
`/appointments` does not. A focus that is no folder, project or tag of
the account is 404.

| Route | |
|---|---|
| `GET /available` | open tasks with availability, every reason, state and next state; filters: available only, today, project, all, scope, perspective, `timebox=<id>` (its tasks, also those it hides); a task a closed timebox hides is still answered, with the boxes in `hidden_by`; `elsewhere=true` adds what another own scope alone shows, marked `elsewhere` with that scope, for a hint only |
| `GET /blocks?perspective=<id>` | what a perspective shows, block by block: `[{title, icon, block, missing, note, tasks}]`, `tasks` as in `/available`, `note` the text of a note block (ADR 0146); a plain perspective is one block, and `/available` answers a block perspective with every block's tasks once; with `scope`, and `filter=available|remaining|all` for every block in place of its own (ADR 0116 §9) |
| `GET /available/projects`, `/available/folders` | projects (stuck, review due) and folders; projects take `elsewhere=true` as well |
| `GET /reviews` | the folders, tags and projects due for review, by date, as `{kind, id, review}`; takes `scope` and `focus` |
| `GET /forecast` | the forecast sections, each row with why it is there and, in a day, `at`: the time that places it among the appointments |
| `GET /objects/{id}` | one object of any kind |
| `GET /objects/{id}/logbook` | its history |
| `GET /logbook?since=&until=&kind=&device=&limit=` | the account's logbook, newest first, each entry with `object_kind` and `title`; the last 7 days and 200 entries by default |
| `GET /changes?after=<seq>` | every object changed after a change number, for a client's cache |
| `GET /habits`, `/habits/{id}` | habit status, streaks, entries |
| `GET /appointments` | appointments of some days, repetitions unfolded |
| `GET /alarms` | the reminders of tasks and appointments that go off in a window of at most seven days, by time; `tasks`, `appointments` and `timeboxes` (each `true` when missing) say which; the end of a timebox while a clock runs on one of its tasks carries `timebox` |
| `GET /clocks/report`, `GET /report` | time and the report; `/report` takes `parts=done,worked,time,timeboxes`, and without `parts` has `timeboxes` (`[{timebox, planned, clocked, outside}]`, seconds) when the account has a box |
| `GET /timeboxes/occurrences?from=&to=` | when the timeboxes are open on those days of the account's zone (at most a year): `[{timebox, start, end}]`, by start; a block (a timebox with `start` and `end`) is one occurrence, and a template's occurrence that a block with `template` and `replaces` moves or skips is the block's |
| `GET /sun?from=&to=` | the sun at the account's `location` on those days of its zone (at most a year): `[{date, dawn, sunrise, sunset, dusk, polar}]`, one per day; civil twilight, an instant the day lacks is absent and `polar` (`night`, `midnight_sun`, `white_night`) says why; `[]` without a location |
| `GET /scopes/scheduled` | which scope the schedules choose now, and until when |
| `GET /blobs/{sha256}` | the file behind an attachment |
| `GET /export` | the whole account (see [Self-hosting](self-hosting.md#export-and-restore)) |
| `GET /health` | `{"status": "ok", "version": …, "api": …}`, without a session |

## Writing

Nearly every write is a list of **changes** to `POST /changes`. One change
is one of:

```json
{"op": "create", "object": "<id>", "kind": "task", "value": {…whole object…}, "hlc": …}
{"op": "set",    "object": "<id>", "field": "due", "value": {"date": "2026-11-20"}, "hlc": …}
{"op": "add",    "object": "<id>", "field": "tags", "element": "<tag id>", "position": 0, "hlc": …}
{"op": "remove", "object": "<id>", "field": "tags", "element": "<tag id>", "hlc": …}
{"op": "delete", "object": "<id>", "hlc": …}
```

`set` with `null` clears a field; a property is the field
`properties.<key>`. `create` is idempotent by id, so a client makes the id
itself and may send the same change twice. Changes to states and
completion may carry a `note` for the logbook.

The items of a task's checklist are objects of the kind `checklist_item`
(`owner`, `text`, `checked`, `position`), written with the same changes;
deleting a task deletes its items in the same change (ADR 0141).

`hlc` is a hybrid logical clock stamp, `{"wall": <ms>, "counter": n,
"device": "laptop"}`. The server decides **per field**: the later stamp
wins. A stamp more than an hour ahead of the server's clock is taken as an
hour ahead, so a device with a wrong clock cannot hold a field against
later changes. The `device` of a stamp is always the session's: whatever a
client writes there is replaced, and no session can be named `server`,
the device of the server's own stamps. Each change gets an outcome:

```json
{"outcome": "applied", "seq": 185}
{"outcome": "superseded", "by": {"wall": …, "counter": 0, "device": "phone"}}
{"outcome": "rejected", "reason": "field \"due\" expects {\"date\"} or {\"at\"}"}
```

Writes with logic of their own have their own routes:

| Route | |
|---|---|
| `POST /capture` | a line of [quick capture](quick-capture.md): preview, create, or apply to a task |
| `POST /capture/lines` | [several lines](quick-capture.md#several-lines), a task each, all or none; with preview |
| `POST /objects/{id}/delete` | delete with what hangs on it |
| `POST /objects/{id}/close` | complete or drop; with open tasks below `children` says `ask` (write nothing, answer how many are open), `close` or `lift`; `preview` never writes |
| `POST /objects/{id}/handover` | send the task or project as a note, with comments and the attachments' files, to the account's [note service](handover.md); `all` takes completed and dropped tasks along. Answers what was sent and what the service named; 502 with the service's status when it refuses |
| `GET /handover`, `PUT /handover`, `DELETE /handover` | the account's note service: address, format (`org`, `markdown`) and, only in `PUT`, its token; `GET` answers `null` when there is none |
| `PUT /blobs/{sha256}` | upload a file; then create an attachment that names it |
| `POST /attachments/{id}/transcribe` | ask for the transcript of an audio attachment; answers at once with the attachment, `transcript_state` `pending`. The text arrives with the changes, in `transcript`; a failure leaves `failed` and `transcript_error`. 503 on a server without a [transcript service](self-hosting.md#transcripts). An attachment created with `transcript_state: "pending"` asks the same |
| `POST /render` | a note or comment as a document tree |
| `PUT /calendars/{id}/source`, `POST /calendars/{id}/refresh`, `POST /calendars/discover` | calendar sources; a source may take user and password from another calendar on the same host (`credentials_from`) |
| `POST /calendars/{id}/discover` | the other calendars on the server of a CalDAV calendar, with its stored user and password |
| `POST /calendars/{id}/import` | an iCalendar file (`text/calendar`) into a writable CalDAV calendar |
| `POST /appointments/{id}/edit` | change an appointment or occurrences of one |
| `GET`, `POST /hooks` | webhooks of the account |
| `POST /hooks/{name}` | a signed delivery from outside, no session |

## Live

`GET /events` is a stream of server-sent events. A `changed` event carries
ids only, never content:

```json
{"seq": 184, "gone": ["…"], "added": ["…"], "changed": ["…"], "config": false}
```

A client loads what it shows again; `config: true` means the account's
settings changed. A `reset` event (`{"seq": 190}`) means: load everything
you show from scratch.

## Web UI routes

`/` and `/lib/…` serve the web UI from the binary; `/o/{id}` opens an
object in it, `/v/{view}` a view (see [Web UI](web.md#addresses)).
