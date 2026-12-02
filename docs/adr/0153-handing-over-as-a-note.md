---
number: 0153
title: Handing over as a note – a task or project goes, with note, comments and attachments, in one request to a note service the account names; the contract is samudo's own, so any service can take it
status: accepted
date: 2026-12-02
adds_to: ["0039", "0074", "0145"]
---

# 0153 – Handing over as a note

## Context

A task sometimes outgrows the task list: its note, its comments and its
attachments have become material to keep, and the place for that is a
note in a knowledge base, not a completed task.

What leaves samudo today:

- `samu show <id> --format org|md` writes one task or project in full,
  with note, comments and the tasks below it (0145, change of
  2026-11-25). Attachments are named, not linked: there is no folder
  beside the output.
- `samu export` writes the whole account with the attachments' files
  under `files/<sha256>` (0074). It is a backup, not a way to move one
  object, and a file named by its hash without an extension is no good
  beside a note.
- catastr reads tagged tasks through its connector and mirrors them.
  A mirror follows the task: it cannot be edited there, and it goes
  when the task goes.

None of them works from the web UI or the app, and none carries the
files of one object.

Considered and not taken:

- *Speaking one receiver's API.* catastr makes a note in one call and
  takes each file in another. Building that into the server would tie
  samudo to one product and one version of its routes, and nobody else
  could receive a note.
- *A folder written by the CLI only* (`--files <dir>`). It needs no
  receiver at all, but it works on a computer only.
- *A setting of the server*, like the transcription service. Notes are
  personal: on a server with several accounts each has its own place
  for them.

## Decision

1. **Handing over** sends one task with the tasks below it, or one
   project with its tasks, to the account's note service. It is a copy:
   the object stays as it is, and nothing is completed, dropped or
   deleted. What the receiver does with it is the receiver's business.
2. **The contract is samudo's own**, version 1, written down in
   `docs/handover.md` with a small receiver as an example. The server
   sends one request:

   `POST <url>` with `Authorization: Bearer <token>` and a body of
   `multipart/form-data`, its parts in this order:

   | Part | Type | Carries |
   |---|---|---|
   | `meta` | `application/json` | see §3 |
   | `note` | `text/org` or `text/markdown`, UTF-8 | the text of §4 |
   | `file`, one per attachment | the attachment's media type | its bytes, `filename` as the text links it |

   A receiver ignores fields of `meta` it does not know. A change that
   a receiver of version 1 could misread is a new version.
3. **`meta`** is one object:
   - `version`: `1`.
   - `id`, `kind` (`task` or `project`) and `title` of the object.
   - `source`: `samu:<id>`, and `url`: its address in the web UI.
   - `format`: `org` or `markdown`, as the `note` part is written.
   - `tags`: the names of its tags; `created` and `modified`.
   - `files`: one entry per `file` part, `{name, media_type, sha256,
     size}`, in the order of the parts.

   `id` is what lets a receiver recognise an object it was handed
   before and replace its note instead of making a second one.
4. **The text** is the full form the CLI writes (0145 §8): the note,
   the comments in their order with author and time, the tasks below
   with theirs. Each attachment is a relative link to its file,
   `[[file:<name>][<name>]]` in Org and `[<name>](<name>)` in Markdown
   (a picture as `![](<name>)`), where the full form names it today. A
   picture the note or a comment already shows (0150 §9) keeps its
   place and gets the same relative link.
5. **File names.** `name` is the attachment's file name with path
   separators, control characters and the brackets `[ ] < >` replaced
   by `_`, so it can neither leave a folder nor break a link. Two
   attachments of the same name (compared without regard to case) get `-2`, `-3` before the extension, so every name in a
   request is unique and the links cannot be mistaken. The same bytes
   under two names are sent twice; a receiver may fold them by
   `sha256`. Where the files end up, and under which names, is for the
   receiver to decide; one that renames them rewrites the links.
6. **The answer.** Any `2xx` means taken. Its body may be JSON with
   `ref` (a reference samudo can open, 0075, such as `catastr:<id>`)
   and `url`; the server then hangs the first one given on the object
   as a link, unless the object has that link already. Anything else
   is a failure: the route answers with an error that names the
   service's status, and nothing is written. The server does not
   repeat a failed request by itself.
7. **The note service is a setting of the account**: an address, a
   token and the format (`org` unless set). The token is sealed with
   the server's secret key, as a calendar's password is (0047), and
   never read back. A `PUT` without a token keeps the stored one while
   the address stays the same and drops it with a new address, so a
   token never goes where it was not given for; an empty token means
   none. The service is the whole account's: a restricted session
   (0095) neither reads nor sets it. `GET /handover` answers the address and the format,
   `PUT /handover` sets and `DELETE /handover` removes the service;
   the CLI has `samu handover service [show|set|remove]`. Without a
   secret key the server refuses to keep a service.
8. **The route**: `POST /objects/{id}/handover` hands one object over
   and answers what §6 took from the service; the CLI has
   `samu handover <id>`. `--all` (`all: true`) takes the completed and
   dropped tasks below along, as `samu show --all` does. A session
   needs write access and sees the object (0095); a read-only session
   is refused. `GET /session` says whether the account has a service,
   and the web UI and the app show "Hand over as a note" in the
   context menu of a task and of a project only then.
9. **Guards**, as for calendars (0097 §3):
   - `https` only, except to a loopback address.
   - With `SAMU_HANDOVER_HOSTS` set, only those hosts are sent to, and
     those over plain `http` too: the operator vouches for a service in
     the same private network. A redirect is not followed.
   - A demo account cannot set a service.
   - One request carries at most `SAMU_HANDOVER_MAX_BYTES` of files
     (unset: no limit beyond the account's quota). Beyond it the route
     refuses and sends nothing: a note with some of its files missing
     would look complete.
   - The request may take two minutes.
10. **Offline.** The replica on a computer passes the route on to the
    server and refuses while it cannot reach it. Nothing is queued: a
    hand-over is an act the user watches, not a field change.
11. **The writers move.** The full Org and Markdown forms are written
    in the CLI today; they move to `samu-core`, which has no I/O, so
    the server and the CLI write the same text. The cases in
    `testdata/export/` hold both.
12. A new version of `samu-api` carries the service, the request and
    the answer of §8 and the field in the session, each with a fixture.
    No migration for the objects. The service is a table of its own in
    the account's file (migration 0032), outside the settings: those
    are an object and travel to every client, and the token must not.
    It is in no change and no export.
13. **Not decided here:** handing over many objects at once (the picks
    of 0052), taking a note back in, telling the receiver that the
    object was deleted, and a second service per account.

## Consequences

- samudo knows no receiver by name. catastr takes notes through a
  receiver of this contract on its own side; so can a script that
  writes the parts into a folder of Markdown files.
- The files of a note travel through the server's memory or a
  temporary file once per hand-over; a task with an hour of audio is a
  large request, which §9 lets an operator bound.
- A hand-over is not undone from samudo. Handing the same object over
  again sends it again, and whether that replaces or doubles the note
  depends on the receiver reading `id`.
- Order of building: the writers in `samu-core`, then service, route
  and CLI, then the web UI, then the app.

## Changes

- 2026-12-02, while building: §5 also replaces the brackets of a link
  in a file name and compares names without regard to case; §7 says
  what a `PUT` without a token does and who may manage the service; §9
  lets a host the operator names be reached over `http`; §12 has a
  migration after all, because the settings are an object that travels
  to every client. Before, §12 said the service was a row in the
  settings and §9 allowed `http` to a loopback address only.
