---
number: 0154
title: Watches – the Android app answers a small contract of lists and actions to other apps on the phone; each kind of watch is an adapter app of its own
status: accepted
date: 2026-12-03
adds_to: ["0004", "0028", "0046", "0091", "0092", "0141"]
---

# 0154 – Watches

## Context

A watch is where a task is ticked, a clock started and a habit entered
without taking the phone out. None of today's clients runs on one.

What a watch needs is already in the Android app: `samu-mobile` holds
the mirror and the outbox (0004), lists Today, the inbox, a perspective
and the habits, completes, captures, clocks in and out and enters a
habit. The two widgets read the same functions (0028 §9, 0092 §4).

Watches differ in everything else:

- A Wear OS watch talks to its phone through the Wearable Data Layer,
  which is part of Google Play services.
- A Garmin watch talks to its phone through the Connect IQ companion
  SDK for Android. Its licence forbids redistributing and sublicensing
  the SDK.
- A Pebble talks through its own companion app.
- Some have a crown and a microphone, some five buttons and neither;
  the memory of an app ranges from about a hundred kilobytes to
  several hundred.

Both vendor libraries are not free software. An app that contains
either cannot be built by a catalogue that takes free software only,
and samudo's licence does not sit well with a library that may not be
passed on.

Considered and not taken:

- *An adapter per watch inside the app.* Less code, but every watch
  brings its vendor's library into the app, and somebody who wants
  another watch has to change the app.
- *The watch speaks to the server*, through the phone's connection. The
  app needs nothing for it. But the watch then holds a token, shows
  nothing where the server cannot be reached, and uses neither the
  mirror nor the outbox the phone already keeps.
- *The watch as a device of the account*, with a mirror and an outbox
  of its own. It would repeat `samu-replica` in every vendor's
  language, inside a hundred kilobytes.

## Decision

1. **A watch computes nothing and never speaks to the server.** It
   shows lists the phone has prepared and sends actions. The phone
   applies an action as if it had been tapped in the app: through
   `samu-mobile`, into the outbox, stamped with the phone's clock and
   device. A watch is not a device of the account.
2. **The app answers one contract to other apps on the phone**, version
   1, written down in `docs/watch.md`. A watch is served by an
   **adapter**: an app of its own that speaks this contract on one
   side and the vendor's channel on the other. samudo contains no
   vendor library and knows no watch by name.
3. **The contract's types live in `samu-api`**, module `watch`, with a
   fixture each. `samu-api` may be used under MIT, so an adapter can be
   licensed as its vendor's library demands.
4. **Two reads.**

   `index` answers what the watch can show:

   ```json
   {
     "version": 1,
     "versions": [1],
     "views": [
       {"id": "today", "kind": "today", "title": "Today", "count": 5},
       {"id": "inbox", "kind": "inbox", "title": "Inbox", "count": 3},
       {"id": "habits", "kind": "habits", "title": "Habits", "count": 4},
       {"id": "0192…", "kind": "perspective", "title": "Waiting", "count": 2}
     ],
     "clock": {"task": "0192…", "title": "Scan the receipt", "started": "2026-12-03T08:59:00Z"},
     "templates": [{"id": "0192…", "title": "Call: …"}]
   }
   ```

   `view` with `{"id", "limit", "after"}` answers the rows of one view:

   ```json
   {
     "version": 1,
     "id": "today",
     "rows": [
       {"id": "0192…", "title": "Scan the receipt", "line": "due 14:00", "mark": "soon"},
       {"id": "0192…", "title": "Water", "line": "5/8 glasses · streak 12",
        "habit": {"button": "amount", "met": false, "amount": 5, "target": 8,
                  "unit": "glass", "presets": [1, 2, 3, 5, 10], "streak": 12}}
     ],
     "next": "0192…"
   }
   ```

   - `title` and `line` are text ready to draw, in the app's language.
     The watch neither formats a date nor decides what is available.
   - `mark` is `none`, `soon`, `overdue` or `flagged`; a watch that
     does not know a value draws `none` (0015).
   - `habit.button` is `done`, `count`, `amount` or `relapse`, as the
     app's rows have it (0092 §2).
   - `limit` is the watch's to choose, at most 50. `next` is absent on
     the last page; `after` takes the `next` of the page before. When
     the row it names has left the view, the answer is the error
     `unknown_after`, and the watch loads the view from its start.
   - `versions` lists the versions the app answers (§11).
   - A read that cannot be answered gets
     `{"version": 1, "error": {"code": "unknown_view", "reason": "…"}}`
     instead. The codes are `unknown_view`, `unknown_after`,
     `unsupported_version`, `bad_request`, `not_allowed` (§10) and
     `failed`; `reason` is English text for a log, not for the watch's
     face. `apply` answers the same when the whole call cannot be
     read.
   - `clock` is absent when no clock runs. The watch counts the seconds
     from `started` itself.
5. **One write.** `apply` takes actions and answers one outcome each:

   ```json
   {"version": 1, "actions": [
     {"id": "a1", "at": "2026-12-03T09:41:07Z", "kind": "complete", "task": "0192…"},
     {"id": "a2", "at": "2026-12-03T09:41:30Z", "kind": "clock_in", "task": "0192…"},
     {"id": "a3", "at": "2026-12-03T10:23:45Z", "kind": "clock_out"},
     {"id": "a4", "at": "2026-12-03T10:24:00Z", "kind": "habit", "task": "0192…",
      "entry": "done", "amount": 30, "day": "2026-12-03"},
     {"id": "a5", "at": "2026-12-03T10:30:00Z", "kind": "capture", "text": "Buy milk tomorrow"},
     {"id": "a6", "at": "2026-12-03T10:31:00Z", "kind": "capture", "template": "0192…"}
   ]}
   ```

   ```json
   {"version": 1, "outcomes": [
     {"id": "a1", "status": "applied"},
     {"id": "a2", "status": "duplicate"},
     {"id": "a3", "status": "refused", "reason": "no clock is running"}
   ]}
   ```

   - `id` is any text the watch makes up, unique per adapter. The app
     remembers the ids it has applied for seven days, per adapter, so
     an action delivered twice is applied once.
   - `at` is the watch's time. It is content where time is content:
     the start and the end of a clock, the completion of a task, with
     the end of a clock that stops with it, and the creation of a
     captured task. It is never a stamp of the sync. An `at` up to two
     minutes after the phone's time counts as the phone's time, since
     two clocks never agree to the second; one later than that, or
     older than seven days, is refused.
   - `capture` with `text` goes through quick capture as typed text
     does. With `template` and no text it files the template's line
     with the time in it, to be completed on the phone: the way to
     capture on a watch without a microphone.
   - Actions are applied in the order given. One refused does not stop
     the rest.
6. **There is no action to undo.** A watch that offers "undo" holds the
   action back for a few seconds before it sends it.
7. **Speech is text by the time it arrives.** A watch with a microphone
   turns speech into text by its own means and sends a `capture`. A
   recording that travels to the transcript service (0140) is not part
   of version 1.
8. **Which views**, and in which order, is chosen in the app's
   settings, once for all watches: Today, the inbox, the habits and any
   plain perspective. A block perspective is not offered. The views
   follow the scope chosen on the phone, as the app's lists do; the
   habits ignore it, as their widget does (0092 §4).
9. **The channel is a content provider** the app exports. `index`,
   `view` and `apply` are its `call` methods, each taking and
   answering one JSON text. Its address is `content://` followed by
   the app's id and `.watch`. The request is the call's `arg`, absent
   for `index`; the answer is the text under `json` in the bundle
   that comes back. After a sync or a change that alters what `index`
   would answer, the app notifies the provider's address, so an
   adapter can observe it and decide for itself when to wake the
   watch.
10. **The user allows each adapter.** A call from an app that is not
    allowed is refused with the error `not_allowed`, and the app lists
    the caller in its settings with its name and the fingerprint of
    its signature, to allow or dismiss. A dismissed caller stays
    listed, so that one that keeps calling does not ask again. An
    allowed adapter reads what §8 shows and writes what §5 lists,
    nothing else; notes and comments it reads only when that is
    turned on for it as well (§14). Allowing is kept per phone and
    ends when the adapter's signature changes.
11. **A change that an adapter of version 1 could misread is a new
    version.** An adapter ignores fields it does not know. The app
    answers every version it still supports and says in `index` which
    those are.
12. **The contract is built once, in `samu-mobile`**, over the
    functions the app's lists and widgets already use, and tested
    there without a watch: the fixtures, each action, the remembered
    ids. It is a contract of the app, not a route of the server, so
    the server, the replica on a computer and the CLI do not speak it.
13. **A third read, `task`, answers the steps of one task**: the items
    of its checklist (0141) in their order, then the subtasks right
    below it in theirs.

    ```json
    {"version": 1, "id": "0192…", "title": "Shop for the weekend",
     "line": "due 14:00", "mark": "soon",
     "steps": [
       {"id": "0192…", "kind": "item", "title": "Milk", "done": true},
       {"id": "0192…", "kind": "item", "title": "Bread"},
       {"id": "0192…", "kind": "task", "title": "Fetch the drinks",
        "steps": {"done": 1, "total": 3}}
     ]}
    ```

    - A row of `view` carries `steps`, `{"done", "total"}`, when its
      task has any: items and subtasks counted together. A watch shows
      one level at a time; a step that is a task is asked for with
      `task` in turn.
    - An item is ticked and unticked with a new action of `apply`,
      `check` with `item` and `checked`. A subtask is completed with
      `complete`. The `at` of a `check` is no content: an item has no
      time of its ticking.
    - `task` answers a task of a chosen view and any task below one,
      nothing else (§10); another one is the error `unknown_task`. A
      dropped subtask is no step, a completed one is a step that is
      done.
    - This adds to version 1 (§11): an adapter that does not know
      `steps` ignores it, and an app from before answers no `steps`,
      `null` to the method `task`, and refuses a `check` as an action
      it does not know.
14. **`task` answers the note and the comments of a task, to an
    adapter that may read them.**

    ```json
    {"version": 1, "id": "0192…", "title": "Shop for the weekend",
     "note": {"text": "The market closes at **14:00**. …", "more": true},
     "comments": [
       {"id": "0192…", "line": "phone · 3 Dec 09:41",
        "text": "They were out of oat milk, try the other shop."}
     ]}
    ```

    - Reading notes is a permission of its own, per adapter, and off
      until the user turns it on (§10). A list of titles on the wrist
      is one thing; a note can hold what its title only hints at, and
      it leaves the phone for a device with a weaker lock.
    - `note.text` is the note as it was written, its markup and all, at
      most 2000 characters; `more` says that it was cut. A watch draws
      it as plain text.
    - `comments` are the newest ten, the newest first, each cut at 500
      characters. `line` says who wrote it and when, ready to draw
      (§4).
    - A row of `view` carries `notes`, `{"note", "comments"}`, when its
      task has a note or comments: whether, and how many of all.
    - To an adapter without the permission, `note`, `comments` and
      `notes` are absent, as for a task that has none and as from an
      app from before. There is no error for it: an adapter cannot
      tell which of the three it is, and need not.
    - Read only. Files on a task and a comment written on the watch
      are not part of it.

## Consequences

- The first adapter is for Garmin's Connect IQ and lives outside this
  repository, with its watch app. It cannot be in a catalogue of free
  software; samudo itself stays there.
- Somebody who wants another watch writes an adapter and a watch app
  and changes nothing in samudo. A Wear OS adapter is the same shape,
  with the Data Layer on its other side.
- A watch out of reach of its phone shows what it last received, and
  what is entered on it waits on the watch. How much it keeps is the
  watch app's business; the contract pages so that a watch with little
  memory can hold one view at a time.
- The text of a row is in the language of the phone's app, not of the
  watch.
- A second exported entry to the app exists, and it can complete and
  capture. That is why §10 asks, where the ring's and the scope's
  receivers (0032, 0043 §8) are open.
- Order of building: the types and fixtures in `samu-api`; `index`,
  `view` and `apply` in `samu-mobile`; the provider and the settings
  in the app; `docs/watch.md`; then the adapter and the watch app.
- The contract cannot be tried on a computer. An adapter is developed
  against the app on a phone or an emulator.

## Open

- Whether Garmin's licence lets an adapter that contains the companion
  SDK be published as source with a built package beside it, and under
  which licence. The agreement was read, not judged by a lawyer.
- The size of one message a Connect IQ app can take is bounded by the
  memory left to it, with no documented figure. `limit` has to be
  found on the device.
- Whether the selection of §8 should be per adapter after all, once a
  second watch exists.

## Changes

- 2026-12-05: §14 added, and §10 names its permission. Next to a
  checklist, the note is what one looks up on the wrist: the door
  code, the name to ask for. It is a permission of its own because an
  adapter that was allowed before did not ask for it.

- 2026-12-05: §13 added. A watch showed a task with a checklist as one
  line to tick; the checklist is what one wants on the wrist while
  shopping. The task's note, comments and attachments are not part of
  it yet.

- 2026-12-03: §4 showed no `versions` in `index`, though §11 asks for
  it, and said neither what a read answers that cannot be answered nor
  what an `after` does whose row is gone.
- 2026-12-03: §5 refused every `at` later than the phone's time, so a
  watch running two seconds fast had each action refused; and it did
  not count the completion of a task as time that is content, so a
  task completed out of reach of the phone was completed when the
  action arrived.
- 2026-12-03: §10 said a call that is not allowed is refused, but not
  how. It is the error `not_allowed`, the sixth code of §4, so that an
  adapter has one way of failing and can tell its user where to allow
  it. §9 named neither the provider's address nor where the request
  and the answer travel.
