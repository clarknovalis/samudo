# Watches

samudo runs on no watch, and it contains no vendor's library. Instead the
Android app answers a small contract to other apps on the same phone: three
reads and one write, each one JSON text in and one out. A watch is served
by an **adapter**: an app of its own that speaks this contract on one side
and its vendor's channel (Connect IQ, the Wear OS Data Layer, Pebble's
companion) on the other. Whoever wants another watch writes an adapter and
a watch app and changes nothing in samudo. This page is the whole contract,
version 1 ([ADR 0154](adr/0154-watches.md)).

The watch computes nothing and never speaks to the server. It shows lists
the phone has prepared and sends actions; the phone applies an action as
if it had been tapped in the app, and syncs it as its own. A watch is not
a device of the account and holds no token.

## In the app

*Settings → Watches* has two parts.

- **Views on the watch:** which of Today, the inbox, the habits and the
  plain perspectives a watch shows, and in which order. The choice is one
  for all watches of the phone. The views follow the scope chosen on the
  phone, as the app's lists do; the habits ignore it.
- **Adapters:** an adapter appears here as soon as it calls the app, with
  its name, its package and the SHA-256 of its signature. Until you
  **allow** it, it reads and writes nothing. A **dismissed** adapter
  stays listed, so that it does not ask again; **forget** removes it.
  Allowing is kept on the phone and ends when the adapter is signed with
  another key.
- **Show notes**, on an allowed adapter: lets it read the note and the
  comments of a task as well. It is off until you turn it on, and off
  again after the adapter was revoked. A note can hold what its title
  only hints at, and with this it leaves the phone for the watch.

An allowed adapter reads the chosen views and writes the actions listed
below, nothing else; notes and comments only with *Show notes*.

## The channel

The app exports a content provider at `content://<app id>.watch`, so
`content://de.samudo.app.watch` for the released app. `index`, `view`,
`task` and `apply` are its `call` methods:

- the request is the call's `arg`, a JSON text; `index` takes none;
- the answer is the text under the key `json` of the bundle that comes
  back;
- any other method answers `null`. So does `task` in an app from before
  it existed; such an app sends no `steps` either (see below).

```kotlin
val samudo = Uri.parse("content://de.samudo.app.watch")

fun ask(method: String, request: JSONObject? = null): JSONObject? =
    contentResolver.call(samudo, method, request?.toString(), null)
        ?.getString("json")
        ?.let(::JSONObject)

val index = ask("index")
val today = ask("view", JSONObject().put("version", 1).put("id", "today").put("limit", 8))
```

The provider asks for no permission. From Android 11 on an adapter has to
see the app to reach it, so its manifest names the provider:

```xml
<queries>
    <provider android:authorities="de.samudo.app.watch" />
</queries>
```

After a sync or a change that alters what `index` would answer, the app
notifies the provider's address. An adapter can register a
`ContentObserver` there and decide for itself when to wake the watch. The
notice says nothing but that something changed.

## `index`: what the watch can show

```json
{
  "version": 1,
  "versions": [1],
  "views": [
    {"id": "today", "kind": "today", "title": "Today", "count": 5},
    {"id": "inbox", "kind": "inbox", "title": "Inbox", "count": 3},
    {"id": "habits", "kind": "habits", "title": "Habits", "count": 4},
    {"id": "01920000-0000-7000-8000-000000000001", "kind": "perspective",
     "title": "Waiting", "count": 2}
  ],
  "clock": {"task": "01920000-0000-7000-8000-000000000002",
            "title": "Scan the receipt", "started": "2026-12-03T08:59:00Z"},
  "templates": [{"id": "01920000-0000-7000-8000-000000000003", "title": "Call"}]
}
```

- `views` are the views chosen in the settings, in their order. `id` is
  what `view` is asked for; `kind` (`today`, `inbox`, `habits`,
  `perspective`) is for the icon; `count` is the number of rows now.
- `clock` is the running clock and absent when none runs. The watch counts
  the seconds from `started` itself.
- `templates` are the capture templates, to file with one press; absent
  when there are none.
- `versions` lists every version of the contract the app answers.

## `view`: the rows of one view

The request:

```json
{"version": 1, "id": "today", "limit": 8, "after": "01920000-0000-7000-8000-000000000005"}
```

- `limit` is the watch's to choose: 20 when absent, at most 50, at least 1.
- `after` is the `next` of the page before, absent for the first page.

The answer:

```json
{
  "version": 1,
  "id": "today",
  "rows": [
    {"id": "01920000-0000-7000-8000-000000000002", "title": "Scan the receipt",
     "line": "due 14:00", "mark": "soon"},
    {"id": "01920000-0000-7000-8000-000000000004", "title": "Water",
     "line": "5/8 glasses · streak 12",
     "habit": {"button": "amount", "met": false, "amount": 5, "target": 8,
               "unit": "glass", "presets": [1, 2, 3, 5, 10], "streak": 12}}
  ],
  "next": "01920000-0000-7000-8000-000000000004"
}
```

- `title` and `line` are text ready to draw, in the language of the app
  on the phone. The watch neither formats a date nor decides what is
  available. `line` may be absent.
- `mark` is `soon`, `overdue` or `flagged`, and absent for a row with
  nothing to say.
- `habit` is there for a habit. `button` says what a press does: `done`
  (once in its period, a tick), `count` (one more), `amount` (an amount
  from `presets`, in `unit`) or `relapse` (a habit to avoid). `met` says
  whether the period's goal is reached, `amount` and `target` how far it
  is.
- `steps` is there for a task with a checklist or with subtasks:
  `{"done": 2, "total": 4}` counts the items of its checklist and the
  subtasks right below it together. `task` answers them.
- `next` is absent on the last page. When the row an `after` names has
  left the view in the meantime, the answer is the error `unknown_after`,
  and the watch loads the view from its start.

## `task`: the steps of one task

The request names a row of a view, or a step that is a subtask:

```json
{"version": 1, "id": "01920000-0000-7000-8000-000000000002"}
```

The answer:

```json
{
  "version": 1,
  "id": "01920000-0000-7000-8000-000000000002",
  "title": "Shop for the weekend",
  "line": "due 14:00",
  "mark": "soon",
  "steps": [
    {"id": "01920000-0000-7000-8000-000000000021", "kind": "item", "title": "Milk", "done": true},
    {"id": "01920000-0000-7000-8000-000000000022", "kind": "item", "title": "Bread"},
    {"id": "01920000-0000-7000-8000-000000000023", "kind": "task", "title": "Fetch the drinks",
     "steps": {"done": 1, "total": 3}},
    {"id": "01920000-0000-7000-8000-000000000024", "kind": "task", "title": "Return the bottles",
     "done": true}
  ]
}
```

- `steps` are the items of the task's checklist in their order, then the
  subtasks right below it in theirs; absent when it has neither. `done`
  is absent for a step that is open.
- A step of the `kind` `item` is ticked and unticked with the action
  `check`. One of the `kind` `task` is completed with `complete`, and it
  is a task to ask `task` for: its own `steps` say how far it is.
- `title`, `line` and `mark` are those of its row. A subtask no view
  shows on its own has no `line` and no `mark`.
- A task that is in no chosen view and below none of their tasks is
  answered with the error `unknown_task`.

To an adapter with *Show notes* turned on, the answer also has the
task's note and its comments:

```json
{
  "version": 1,
  "id": "01920000-0000-7000-8000-000000000002",
  "title": "Shop for the weekend",
  "note": {"text": "The market closes at **14:00**. …", "more": true},
  "comments": [
    {"id": "01920000-0000-7000-8000-000000000032", "line": "phone · 3 Dec 09:41",
     "text": "They were out of oat milk, try the other shop."},
    {"id": "01920000-0000-7000-8000-000000000031", "line": "laptop · 2 Dec 18:05",
     "text": "A long comment that was cut where", "more": true}
  ]
}
```

- `note.text` is the note as it was written, its markup and all, at most
  2000 characters. `more` is there when it was cut; the rest is read on
  the phone. `note` is absent when the task has none.
- `comments` are the newest ten, the newest first, each cut at 500
  characters, with `more` likewise. `line` says who wrote it and when,
  ready to draw: the device's name, the day unless it is today, the time
  in the account's zone. A comment still waiting on the phone names no
  device.
- A row of `view` carries `notes` when its task has a note or comments:
  `{"note": true, "comments": 3}`, with `note` absent when there is none
  and `comments` absent at zero. It counts all comments, not only the
  ten that `task` answers.
- Without *Show notes*, `note`, `comments` and `notes` are absent, as
  for a task that has none. There is no error for it.
- Reading only: no action writes a note or a comment.

## `apply`: actions

The request carries any number of actions:

```json
{"version": 1, "actions": [
  {"id": "a1", "at": "2026-12-03T09:41:07Z", "kind": "complete",
   "task": "01920000-0000-7000-8000-000000000002"},
  {"id": "a2", "at": "2026-12-03T09:41:30Z", "kind": "clock_in",
   "task": "01920000-0000-7000-8000-000000000006"},
  {"id": "a3", "at": "2026-12-03T10:23:45Z", "kind": "clock_out"},
  {"id": "a4", "at": "2026-12-03T10:24:00Z", "kind": "habit",
   "task": "01920000-0000-7000-8000-000000000004",
   "entry": "done", "amount": 2, "day": "2026-12-03"},
  {"id": "a5", "at": "2026-12-03T10:30:00Z", "kind": "capture", "text": "Buy milk tomorrow"},
  {"id": "a6", "at": "2026-12-03T10:31:00Z", "kind": "capture",
   "template": "01920000-0000-7000-8000-000000000003"}
]}
```

| `kind` | Fields | Does |
|---|---|---|
| `complete` | `task` | completes an open task; a clock running on it stops |
| `clock_in` | `task` | starts a clock on a task or project; one running elsewhere ends |
| `clock_out` | | stops the running clock |
| `habit` | `task`, `entry`, optional `amount` and `day` | an entry of a habit: `entry` is `done`, `fail` (for a habit to avoid, a relapse) or `pause`; `amount` only with `done`, 1 when absent; `day` is the day it counts for, the day of `at` when absent |
| `check` | `item`, `checked` | ticks an item of a checklist, or unticks it |
| `capture` | `text` or `template`, or both | a new task: `text` goes through [quick capture](quick-capture.md) as typed text does; a `template` without text files the template's line with the time of `at` in it, to be completed on the phone |

- `id` is any text the watch makes up, unique per adapter. The app
  remembers the ids it has applied for seven days, per adapter, so an
  action delivered twice is applied once.
- `at` is the watch's time when the action was entered, and it is
  content: the start and the end of a clock, the completion of a task,
  the creation of a captured one. An `at` up to two minutes ahead of the
  phone's time counts as the phone's time, since two clocks never agree
  to the second. One further ahead, or older than seven days, is refused.
- Actions are applied in the order given. One that is refused does not
  stop the rest.

The answer has one outcome per action, in their order:

```json
{"version": 1, "outcomes": [
  {"id": "a1", "status": "applied"},
  {"id": "a2", "status": "duplicate"},
  {"id": "a3", "status": "refused", "reason": "no clock is running"}
]}
```

`applied`, `duplicate` (applied before, under the same id) and `refused`
are all final: the watch drops the action after each of them, none asks
for another try. `reason` is English text for a log.

There is no action to undo. A watch that offers "undo" holds the action
back for a few seconds before it sends it. Speech is text by the time it
arrives: a watch with a microphone turns it into text by its own means and
sends a `capture`.

## Errors

A call that cannot be answered as asked gets this instead:

```json
{"version": 1, "error": {"code": "unknown_view",
                         "reason": "no view 01920000-0000-7000-8000-000000000001"}}
```

| `code` | Means |
|---|---|
| `not_allowed` | the adapter is not allowed in the app's settings; tell the user to allow it under *Settings → Watches* |
| `unknown_view` | no view of this `id` is chosen for the watch; read `index` again |
| `unknown_after` | the row `after` names has left the view; load the view from its start |
| `unknown_task` | no chosen view shows this task or one above it; load the view again |
| `unsupported_version` | the app does not answer this `version` |
| `bad_request` | the request is not JSON of the expected shape |
| `failed` | the app could not answer; try again later |

`reason` is English text for a log, not for the watch's face. An `apply`
gets an error only when the whole call cannot be read; an action that
cannot be applied is `refused` in its outcome.

## Versions and unknown values

- Ignore fields you do not know.
- Draw a value you do not know as the plainest one: an unknown `mark` as
  none, an unknown `kind` of view without an icon, an unknown `button`
  as no button, an unknown `kind` of step as a line that ticks nothing. An unknown `status` is final like the others.
- A change an adapter of version 1 could misread will come as version 2.
  The app keeps answering every version named in `versions`.

## Types

The Rust types of every text on this page are in the crate `samudo-api`,
module `watch`, which may be used under MIT or Apache-2.0; an adapter can
therefore carry the licence its vendor's library demands. One JSON
example per type is under
[`crates/samu-api/tests/fixtures/`](https://github.com/clarknovalis/samudo/tree/main/crates/samu-api/tests/fixtures)
(`watch_*`).

## Trying it without a watch

The contract cannot be tried on a computer; an adapter is developed
against the app on a phone or an emulator. The shell of adb is a caller
like any other, so it has to be allowed once: call `index`, then allow
"Shell" under *Settings → Watches*.

```sh
adb shell content call --uri content://de.samudo.app.watch --method index
adb shell content call --uri content://de.samudo.app.watch --method view \
    --arg "'{\"version\":1,\"id\":\"today\",\"limit\":3}'"
adb shell content call --uri content://de.samudo.app.watch --method apply \
    --arg "'{\"version\":1,\"actions\":[{\"id\":\"t1\",\"at\":\"2026-12-03T10:30:00Z\",\"kind\":\"capture\",\"text\":\"Buy milk\"}]}'"
```

Use the present time for `at`; revoke "Shell" again when you are done.

## What a watch does out of reach

A watch out of reach of its phone shows what it last received, and what
is entered on it waits on the watch until the adapter can deliver it. How
much it keeps is the watch app's business: the contract pages so that a
watch with little memory can hold one view at a time.
