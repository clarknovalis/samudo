# Concepts

samudo borrows from several to-do worlds: projects, availability and
perspectives from OmniFocus, capture, refile and clocking from org-mode,
and workflow states from Jira. This page explains the pieces once; the
pages for each client only say where to find them. The reasons behind
the design are in [Architecture](architecture.md).

## One server, many clients

- **The server is the single writer.** Every task lives in one database on
  the server. The command line, the web UI, the Android app, Emacs and the
  desktop widget are clients of its HTTP API.
- **Offline is a queue, not a second truth.** The Android app and the
  optional local replica on a computer keep a copy and an *outbox* of
  changes. When they reach the server again, it decides per field: the
  later change wins (last writer wins, stamped with a hybrid logical clock).
- **One account, one database.** Private and work are two accounts with
  two separate SQLite files, not a field on each task. A computer can be
  signed in to several accounts at once through [profiles](profiles.md).
- **Availability is computed, never stored.** Whether a task can be done
  now is worked out on the server (and, with the same code, in the app
  while offline). No client decides it on its own.

## Places: inbox, folders, projects, action groups

| Thing | What it is |
|---|---|
| **Inbox** | Tasks without a project. Everything captured without `#project` lands here. |
| **Folder** | A tree of folders holds projects. A folder is active or dropped; dropping it hides everything below. |
| **Project** | A goal with tasks. Its *kind* is **parallel** (every open task is available), **sequential** (only the first open task is) or **single actions** (a list of loose tasks that is never "stuck"). Its *status* is active, on hold, completed or dropped. |
| **Action group** | A task with children. It is not itself available while it has open children; it can be sequential: the word on its row in the web UI switches it, as do its inspector, the task's menu in the app and `samu set <id> sequential true`. |

Folders, projects and tags may carry an emoji as icon. A folder, project
or tag can name its **own scope** ("Only in scope: Work"): it then appears
only in that [scope](#scopes), whether the scope shows *only* what it ticks
or *everything except* it, and nowhere else, not even without a scope.
That is useful for a work area you do not want to see at home, or for
habits. In its own scope it needs no tick; ticked in an "everything except"
scope it is left out like anything else. Inside a folder with an own
scope, the nearest folder with one decides.

So that nothing seems to vanish, samudo says where it went: a search names
how many hits another own scope alone shows, with a click there (`samu
list --search` says it on stderr); the project choice marks such projects
"only in scope Work"; and moving a task into one says so, with "Go there"
and "Undo".

## Tasks

A task has a title, a note (Org or Markdown), a place, and optionally:

- **Dates**, each either a whole day (a date without zone) or an instant
  (a time with the account's zone):
  - **defer**: not available before this date;
  - **due**: must be done by then; it is *due soon* a set time
    before (two days by default, per task adjustable) and *overdue* after;
  - **planned**: when you intend to do it. With a time and a
    length it is a block in the calendar view.
- **Flag**, **priority** A, B or C (none sorts after C), and an
  **estimate** (`~30m`).
- **Repetition**: an RRULE (RFC 5545) with one of three modes:
  - *fixed* (`every:`): the next dates follow the rule, however late you
    completed it; with catch-up (`every+:`) missed occurrences are skipped
    up to today;
  - *due after completion* (`every!:`): the next due date counts from the
    day you completed it;
  - *defer after completion*: the next defer date counts from completion.
  Completing a repeating task makes the next one as a new task.
- **Tags** in a tree, with an order on each task. A tag is active, on hold
  or dropped; a task with an inactive tag is not available.
- **Properties**: free keys and values, inherited from the action group and
  project. A property key can have a link template, so `jira=ABC-1` opens
  your tracker.
- **Links** to other objects: `samu:<id>`, `https:`, `mid:` (a mail),
  `catastr:` (the sister project) and others. A link may point to
  something that does not resolve.
- **Blockers**: "blocked by" another task. The task waits until that one
  is done; samudo refuses a task blocking itself or a circle.

### Availability and its reasons

Every view shows tasks with their availability and **every reason** that
applies, so you can see *why* something is not available: completed,
dropped, deferred until a date, project not active, folder dropped, tag not
active, waiting in a sequence, has open children, its action group is not
available, blocked by another task.

The views offer three filters: **available**, **remaining**
(everything open, also what waits) and **all** (also
completed and dropped).

### Completing a task with open tasks below

Under a completed or dropped task, an open task is no longer available
and is missing from every view but "all". So every interface asks before
it completes or drops a task with open tasks below:

- **Complete them too** (**Drop them too**): every open task below gets
  the same time as the task.
- **Lift out**: the open direct children, with what lies below them, move
  one level up, in their order, right after the task; then the task is
  completed or dropped. From the top of a project they go to the top of
  the project, from the inbox into the inbox. Completed and dropped
  children stay where they are; they belong to the task's history.
- **Cancel**: nothing changes.

Several tasks at once get one question for all of them. Reopening reopens
only the task itself. Widgets and notifications cannot ask, so they open
the task instead. What comes from outside (an import, a hook, an older
client) can still close a group on its own; `is:hidden` finds the open
tasks that lie hidden that way.

## Checklists

A shopping or packing list is a run of short lines to tick off, and twelve
groceries should not be twelve tasks. A task can therefore carry a
**checklist**: items with a text and a tick, in an order you set. An item
is not a task. It has no dates, no tags and no place of its own, it is
neither available nor unavailable, and it does not appear in lists or
perspectives; it lives inside its task and goes with it when the task is
deleted. Two devices ticking different items, or one ticking while the
other renames, both win. Checkboxes in a note stay what they were: text.

- **Typing is the point.** Enter makes the next item, Backspace on an
  empty one removes it, and a pasted list falls apart into items: what an
  Org, Markdown or note-app list puts in front of a line (`- `, `* `,
  `+ `, `1. `, `1) `, a checkbox) is dropped, `[x]` ticks the item, blank
  lines are skipped and indentation is ignored. There is one level.
- **A repeating task takes its list along.** The next task starts with
  the same items in the same order, none ticked; the completed one keeps
  its ticks.
- **Progress** is shown beside the task as `☑ 2/5`, counted from the
  items.
- **Turning items into subtasks and back.** An item can become a subtask
  (at the end of its siblings, completed if it was ticked) when it turns
  out to be a job of its own. A plain subtask can become an item. "Plain"
  means no children, no habit, no repetition, not dropped, and nothing an
  item cannot keep: note, dates, tags, estimate, flag, priority or
  properties, and nothing attached to it: comments, attachments, clocked
  time, reminders, links, a checklist of its own, or another task that
  waits for it. Anything else is refused with the reason, so nothing is
  lost silently. The same works for the whole list at once; subtasks that
  carry something an item cannot keep stay, and are named.

## Workflows and states

A tag can be *exclusive*: then it is a **workflow** and its children are
the **states**, for example `Status` with `Next`, `In progress`, `Waiting`,
`Done`. A task is in at most one state of a workflow. Each state can have a
key (for the `t` key in the web), can ask for a note when entered, and the
board view uses states as columns. A project names the workflow its tasks
use; otherwise the account's default applies.

All of this can be changed afterwards, in Settings › Tags in the web and
the app or with `samu tag set`. The tag's page says whether it is a
workflow, a state of one or a plain tag, and shows only what fits: a
workflow or a plain tag has "a workflow" and "default workflow", a state
its key and "ask for a note", every tag its status. Only one workflow is
the default; marking another moves it there. A workflow that a project
uses stays one until the project gets another. A key is one character,
unique among the states of its workflow.

## Views

| View | Shows |
|---|---|
| **Inbox** | tasks without a project |
| **All projects** | the folder and project tree with their tasks |
| **Today** | planned for today or earlier; in the web UI with today's appointments above |
| **Forecast** | overdue, today, flagged, the next days and later, each row with why it is there; a day runs in its order, a task with a time among the appointments of your calendars |
| **Calendar** | day, week, month or list with appointments and planned tasks |
| **Flagged** | flagged tasks |
| **Stuck** | active projects with no available task (single-action lists never count) |
| **Review** | folders, tags and projects whose review is due, oldest first |
| **Report** | what was done and worked on, and time clocked, over days |
| **Perspectives** | your saved searches, see below |

**Habits** are tasks with a goal that you enter day by day; they show in
the lists like other tasks, with a button instead of the circle. See
[Habits](habits.md).

### Eisenhower matrix

The matrix sorts tasks by importance and urgency into four quadrants:
do (important and urgent), schedule (important, not urgent), delegate
(urgent, not important) and drop (neither). The quadrant is computed,
never stored, so a task moves to the urgent side by itself as its due
date comes near.

- **Important** is a task with priority A or B; C is not important. A
  task without a priority is *not sorted* yet. A setting narrows
  "important" to A only.
- **Urgent** is a task that is overdue or due soon. If you name an
  **urgent tag** (say `today`), a task that carries it or a tag below it
  is urgent too; and flagged tasks are, if you switch that on.

Completed and dropped tasks are in no quadrant. The three settings
belong to the account; a perspective can have its own, and what it
leaves out is the account's. The [web UI](web.md#list) shows the matrix
as a display of its own and sorts tasks into it; every list can be
grouped by quadrant, in the web, the [app](android.md) and the
[command line](cli.md#scopes-perspectives-settings).

### Review

Each project can have a review interval, and so can a folder or a tag;
a new one has none. The review view lists what is due, oldest
first: a project with its open tasks, a folder with its
active and held projects and their next actions, a tag with its open
tasks. Marking one reviewed sets the next review from today. A dropped
folder or tag, like a completed or dropped project, is not reviewed.

### Perspectives

A perspective is a saved search: words and chips of the
[search language](search.md), a filter (available, remaining, all), a
grouping and sorting, and how it shows: list, board, table or
[matrix](#eisenhower-matrix). Perspectives appear in the
sidebar; the command line shows one with `samu list --perspective <name>`.

A **block perspective** shows several perspectives and the views Inbox,
Today and Flagged one below the other, like org-mode's block agenda: say
first today, then the short tasks at the office, then what waits for
others. Each block keeps its own search, filter and arrangement and may
have a heading of its own. A task that several blocks show stands only in
the first, unless "Duplicates once" is off.

A block need not point at a perspective: it can carry a **search of its
own**, with its own filter and arrangement, so a query that is only
wanted in a block agenda needs no perspective. Written as text, a block
agenda is one line per block, much like org-super-agenda:

```
:note #"Weekly review" | Checklist
:today | Today
Waiting
@Office ~<15m | Short at the office
#Garden is:waiting
```

`:today` is the view, `Waiting` the perspective of that name, any other
line a search; a heading follows ` | `. A block that points at a
perspective can be detached into a copy of its search, and a block's
search saved as a perspective of its own.

A block can also show the **note of a project or task** instead of
tasks: `:note #Project`, or `:note` with the end of a task's id. That is
the place for the text that belongs before the lists, like the focus of
the day or the checklist of a review. It shows in every scope, and its
note is edited right there.

## Scopes

A **scope** is a lens over every view: it names folders, projects and tags
(each with everything below it), and says whether the views show **only**
what those cover, or **everything except** it. On top it can have:

- a filter in the search language, which every task must also meet;
- whether the inbox belongs to it;
- what a task captured while the scope is chosen gets (a project, tags);
- a schedule (`mo-fr 08:00-17:00`), so devices set to "auto" switch scopes
  by themselves;
- which calendars it shows, a colour, and a layout of the task inspector.

The chosen scope belongs to the **device**, not the account: the laptop can
be in "Work" while the phone shows everything.

### Focus

A **focus** narrows every view to one folder, project or tag, inside the
chosen scope, until you widen again, like Focus in OmniFocus or narrowing
in Emacs. It has no name and no settings and is not stored on the server:
it belongs to the device, like the choice of scope. The inbox is outside
every focus. What is due outside the scope is still counted in the header;
what is due outside only the focus is not, since you chose it on purpose.

### Timeboxes

A **timebox** is a fixed room in the day for what a search names, say
"Vibecoding, weekdays 17:00–19:00" for `@vibecoding`. It has a title, a
colour, windows of weekdays and a time from–to in the account's zone
(written like a scope's schedule; one that ends before it starts ends
the next day), and a search in the [search language](search.md). Its
tasks are the open ones the search matches; a box without a search
holds nothing. Unlike a scope a box belongs to the account, so it is
the same on every device.

A box does three things:

- **The room.** The calendar's day and week views draw it as a tinted
  band behind the appointments and tasks.
- **Hiding**, if you switch on "Hide outside its times" (off for a new
  box). Then its tasks are left out of the lists while none of the boxes
  that hold them is open. The search, the calendar, the forecast's later
  days and the box's own strip in the calendar still show them, and due
  ones are counted in the header like those outside the scope. Hiding
  is a view: a hidden task is still available, and its reminders and
  due date still go off.
- **The clock.** While a clock runs on a task of a box, the end of the
  box is a reminder that the time is up; nothing stops the clock.
  Clocking in while the box is closed says when it opens next. The
  report's part "Timeboxes" sets each box's planned time against the
  time clocked on its tasks, and shows how much of that lay outside
  the box.

Not every room repeats. A week is planned and each day laid out in the
morning, so a box can also be a **block**: one room on one day, placed
freely in the calendar, with a search as an optional **rule** of what
goes in. A box with windows is then a **template**: its occurrences are
drawn into every week, and one of them can be moved or skipped for that
day alone, which makes a block standing in for it. A task is in a block
(or a template's occurrence) when the rule matches it or when its
planned time falls into it: dropping a task into the band puts it
there. The rule only filters what the strip offers; anything can be
dropped in. Hiding stays with the search.

## Capture

Most tasks are made with **quick capture**: one line with marks for
project, tags, dates and more, for example
`Call the tiler #Bathroom @phone d:fri ~15m`. See
[Quick capture](quick-capture.md). **Templates** store a line of marks
under a name (`/habit`) and optional reminders; a template can have a key
for fast capture.

Other ways in: share text from any Android app to samudo, a voice note in
the web UI, a webhook (for example [from a smart ring](ring.md)), and the
[Org import](cli.md#import-and-export).

## Time: clocks and the report

A **clock** records time spent on a task or project. At most one clock runs
per account; starting another stops the running one, completing a task
stops its clock. Time can be booked afterwards (`z:yesterday 2h` in quick
capture). The **report** shows, over a range of days, what was completed,
what was worked on and the time clocked, grouped by task, project, folder,
tag or day.

## Calendars and appointments

samudo reads calendars from elsewhere (an ICS subscription or CalDAV) and
shows their **appointments** in the forecast and calendar views. A CalDAV
calendar can be marked writable; then samudo can create, change and delete
appointments there too. The addresses and passwords of calendar sources are
stored encrypted on the server.

## Reminders

An open task or project with a due date reminds at that date by itself.
More reminders can be set: at an instant, or a length of time before its
due, planned or defer date. A date without a time reminds at the account's
reminder time (09:00 by default). A **daily** reminder goes off every day
at its time while the task is open; on a habit only on days that still
need something (see [Habits](habits.md)). The Android app shows reminders
as notifications.

## Comments, attachments and authors

Tasks and projects have **comments** (Org or Markdown, rendered) and
**attachments** (any file; photos and voice recordings straight from the
web UI or app). Every object records **who made it**: the device and
whether it was a person or an **agent**. Agents (such as an AI assistant
using the command line) sign in with a session of their own, so their
comments and changes are marked as such.

## History and deletion

Every object has a **logbook** of what happened to it: state changes,
completing, dropping, moving and deleting, each with the device and
whether a person or an agent did it. The account's whole logbook, newest
first, is under Settings → Logbook and `samu logbook`; a delete that takes
other things with it is one entry there, with how many. Deleting leaves
nothing dangling: a project's tasks go to the inbox (or are deleted with
it, if you say so), a folder's content moves up, a task takes its children
with it, and a tag comes off everything first. The deleted object stays as
a tombstone, so other devices learn about the deletion.

## Your data

Everything can be exported as a directory of plain JSON files (and an Org
outline) that you can read without samudo, and restored into an empty
account. See [Self-hosting](self-hosting.md#export-and-restore).
