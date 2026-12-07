---
number: 0157
title: Timeboxes – fixed rooms in the day for what a search names; a band in the calendar, a switch that hides their tasks outside, and a clock that says when the room is over
status: accepted
date: 2026-12-07
adds_to: ["0035", "0043", "0046", "0047", "0080", "0101", "0143", "0152"]
---

# 0157 – Timeboxes

## Context

Some kinds of work take the whole day if they are let: tinkering with a
side project, mail, reading. The wish is a fixed room for them, say
"Vibecoding, weekdays 17:00–19:00", so that they happen there and not
everywhere else.

Others have built this as follows:

- Time-block planning (Newport) draws the day as blocks on paper before
  it starts.
- Morgen's "frames" and Akiflow's "time slots" are bands in the calendar
  that tasks of one kind are dropped into.
- Reclaim's and Motion's "time policies" keep hours free for a category
  and plan into them.
- Sunsama gives each channel a budget per week and shows planned time
  against it.
- org-mode has the time grid in the agenda, `Effort` and clocking, but
  no room.

samudo has parts of this already:

- **Scopes with a schedule** (0043 §7). A scope has windows of weekdays
  and a time from–to, and a device can follow them. But a scope is a
  lens over the whole account, chosen per device. It narrows everything
  to "Vibecoding" while its window is open, and outside it hides
  nothing. Turning that around would need every other scope to leave
  vibecoding out.
- **Clocking** (0046) and the **report** (0080) measure time spent.
- **The calendar's strip** (0152) puts tasks into time blocks by
  dragging.
- **The search language** (0042, 0143) names a set of tasks in one
  line: `#vibecoding`, `@reading ~<30m`.

What is missing is an object that ties a set of tasks to times of the
day, the same on every device. It should do three things: show the room
(a band in the calendar), keep its tasks out of the rest of the day when
asked to (visibility), and say when the room is used up (the clock).

## Decision

1. **The object `timebox`**, a new kind beside `scope` and
   `perspective`, with:
   - `title` and `color` (as a scope's, 0060);
   - `windows`: a list of the windows of 0043 §7, the type `ScopeWindow`
     (weekdays, a time from–to in the account's zone, across midnight
     ending the next day). It is one way to write times of the day, not a
     second one; an RRULE would add "every other week" and nothing that
     is asked for now.
   - `query`: what belongs in the box, as a search in the language of
     0042, held as a perspective holds it (`text`, `chips`, 0090 §1;
     ids on the wire, 0043 §2);
   - `hide_outside`: a boolean, default `false` (§4);
   - `position`.

   Every field changes as a whole (LWW), over `/changes` like every
   object, so the app has boxes in its mirror. Boxes belong to the
   account, not to a device: a room in the day is the same on the phone
   and on the computer. That is the difference from a scope, whose
   choice is per device (0035 §4).
2. **In the box** is an open task that the box's query matches,
   evaluated in `samu-core` by the same function as a perspective's
   search (0090, 0143 §2). A task can be in several boxes. A box is
   **open** while one of its windows holds now; the occurrences of a box
   in a period, each with its start and end as instants, are computed in
   `samu-core` from the windows and the account's zone, also across a
   change of daylight saving time. Server and app ask the same function.
3. **The room: a band in the calendar.** The day and week views of the
   web calendar draw each occurrence as a tinted band in the box's color
   behind the appointments and tasks, with the title at its top. It
   takes no column and moves nothing. A click on the band chooses the
   box as the source of the strip (0152 §2): the dropdown lists the boxes
   after the perspectives, and the strip shows the box's tasks without a
   `planned` at an instant. Dropping a task into the band writes
   `planned` as any drop into the grid does (0152 §3). It does not put
   the task into the box; what belongs there is the query's choice. The
   month view shows no bands.
4. **Visibility: "Hide outside its times"** (`hide_outside`), a switch
   per box, off for a new box. When it is on, the box's tasks are left
   out of the lists while the box is closed. A task is left out when at
   least one box that hides matches it and none of the boxes that match
   it is open. Computed in `samu-core` in the place where a scope
   narrows (0035 §2), so every view that a scope narrows follows, with
   these exceptions:
   - The **calendar** and the **forecast's days after today** still show
     the tasks; they show times, not now.
   - **Due and overdue** tasks left out are counted in the header's hint
     like those outside the scope (0035 §6): "2 due outside".
   - The **strip** with a box as source and the **search** for the box's
     tasks show them, so that a room can be planned before it opens.

   Hiding is a view, not availability. It does not change what
   `samu-core` computes as available (0006), and a reminder or a due date
   still fires.
5. **The clock.**
   - **The room is over:** when a clock runs on a task of a box that is
     open, the box's end is an alarm "Vibecoding is over", computed in
     `samu_core::reminders` beside tasks and appointments (0030 §4,
     0101 §4). `GET /alarms` gets `timeboxes=true|false`. Starting or
     stopping a clock changes the alarm, as a changed due date does. The
     web shows it as a browser notification and in the status line
     (0101 §8); the app uses its alarm clock (0101 §7). Each device
     switches it on or off (default on), as for appointments (0101 §6).
     Nothing stops the clock; the alarm only says the time is up.
   - **Outside the room:** clocking into a task of a closed box gives a
     note in the status line, "Vibecoding is from 17:00". It does not
     block.
   - **Budget against actual:** the report (0080) gets a part
     "Timeboxes". For each box in the period it shows the length of its
     occurrences, the time clocked on its tasks, and how much of that was
     outside its occurrences. That last number shows how far a kind of
     work takes the day. Which tasks count is decided by the query at
     the time of the report, not at the time of the clock. That is
     knowingly imprecise, like the field stamps of 0080 §1.
6. **Settings.** Boxes are kept in the settings menu (0035 §8) under
   "Timeboxes": create, title, color, windows (the editor of a scope's
   schedule), the search field with chips and completion for the query,
   a preview of how many tasks it matches now, the switch of §4, order,
   delete.
7. **Interface.**
   - `samu-api`, in a new version with fixtures: the object `Timebox`;
     `GET /timeboxes/occurrences?from&to` with `TimeboxOccurrence {
     timebox, start, end }`, for clients without `samu-core`; `GET
     /alarms` with `timeboxes=`; on `TaskStatus` the field `hidden_by`
     (box ids, absent when empty) for the hint of §4; in `/report` the
     part `timeboxes` (`ReportTimebox { timebox, planned, clocked,
     outside }`, seconds). An older reader skips all of this and shows
     every task: visibly more, never invisibly less.
   - `samu-store`: one numbered migration with the table `timebox`.
   - CLI: `samu timebox list|add|set|delete` over `/changes`, and `samu
     timebox occurrences [--from --to]`. `samu alarms` takes
     `--timeboxes`, `samu report` shows the part. The windows are written
     as for `samu scope schedule`: `mo-fr 17:00-19:00`.
8. **Not in this round:**
   - A box without fixed times, only a budget per week (Sunsama's way).
   - Planning tasks into the box automatically (Reclaim, Motion).
   - The band and the strip in the app, and boxes in samu.el: each is a
     task of its own. Until then the app follows §4 and §5 through
     `samu-core`.

9. **Blocks: rooms placed by hand.** A week is planned, and each
   morning's review lays out the day: tasks and blocks of time, placed
   freely, some with a rule of what goes in. So a box need not repeat:
   - A box with `start` and `end` (instants) instead of windows is a
     **block**: one room on one day. Its search is optional and is its
     **rule**. It is made, moved, stretched and deleted in the calendar.
   - A box with windows is a **template**. Its occurrences are drawn
     into every week as before. Moving or stretching one occurrence
     makes a block with `template` (the box) and `replaces` (the start
     of the occurrence it stands in for), which takes the box's title,
     color, search and switch as they are then; the occurrence itself
     is no longer drawn. Skipping one is such a block without `start`
     and `end`. The template's later changes do not reach a block
     already made.
   - **A task is in a block** when the block's rule matches it (§2) or
     when its `planned` time falls into the block: dropping a task into
     the band puts it in, without a new link (this replaces the
     sentence of §3 that a drop does not). The same holds for a
     template's occurrences. The alarm (§5) and the report count both
     ways; the report lists the templates (their blocks counted with
     them) and each block made without a template. Hiding (§4) stays
     with the search: a planned task without a match is not hidden.
   - **The rule only filters:** with a block as the strip's source,
     the strip shows what its rule matches (all tasks without a rule);
     any task can be dropped in, the band says when one does not match.
   - Blocks are not listed in the settings (§6); those list templates.

## Consequences

- Work lands on a feature branch (ADR 0138): a migration and a new
  version of `samu-api`.
- `samu-core` gets a module `timebox` with the occurrences, "open now",
  the membership and the hiding, with tests across midnight, daylight
  saving time and overlapping boxes. The hiding joins the scope's rule
  without changing it.
- A box that hides is an easy trap, like a narrow scope (0043,
  Consequences). The hint in the header and the preview in the settings
  are what keep it visible.
- catastr needs no change.
- User documentation: a page on timeboxes, the calendar and the report
  sections.

## Changes

- 2026-12-07: accepted as drafted.
- 2026-12-07: settled in the build, §1: the search is held in the fields
  `text` and `chips` of the timebox itself, as a perspective holds them,
  not in a field `query`; a name is unique without regard to case, as a
  perspective's.
- 2026-12-07: settled in the build, §2–§4: a box without a search holds
  no task, so it cannot hide everything. `/available` keeps a hidden task
  and marks it with `hidden_by`; the lists, blocks and habits leave it
  out, a search and `/available?timebox=` (the box's own list) show it.
  Of the forecast, today and the flagged leave it out; the overdue and
  the days after keep it. `samu list` leaves it out unless `--search`,
  `--query` or `--timebox` is given. In the app the lists, today and the
  widget leave it out; its forecast and calendar keep it on every day,
  today too, for now.
- 2026-12-07: settled in the build, §5: the alarm is the end of the
  first occurrence of the box that ends after the clock started, so a
  clock started before the box opened is told when the box closes too.
  `GET /alarms` reads `timeboxes` as true when it is missing, as it reads
  `tasks` and `appointments`; an alert of a box carries `timebox`, the
  box's title, the clocked task as `owner`, and the occurrence as `start`
  and `end`. On the phone the notice is the box's, without "Done". The
  note on clocking in outside the box is printed by `samu clock in`.
- 2026-12-07: settled in the build, §5: the report's part `timeboxes`
  is asked for with `parts=timeboxes`; without `parts` it comes when the
  account has a box. A box's time counts the clocks on the tasks its
  search matches now, completed ones too, as far as the scope and the
  report's filter keep them.
- 2026-12-07: settled in the build, §3, §4, §6 in the web: only the
  band's title takes a click (it makes the box the strip's source); the
  rest of the band lets clicks and drops through to the grid, so an
  appointment is still made and a task still dropped inside a box's
  times. Which tasks a box holds for the strip and the settings' preview
  is judged in the browser by the same matcher as a perspective's
  search; what is hidden is still the server's `hidden_by`. The month
  and list views and the calendar's blocks show hidden tasks. The
  browser's switch for the end of a box is on by default, and like the
  other two only acts once the browser allows notifications.
- 2026-12-07: §9 added, blocks placed by hand with an optional rule,
  and a template's occurrence moved or skipped in one week; §8 no
  longer excludes moving or skipping an occurrence. The fields come in
  a migration of their own, since the first was already on a server.
- 2026-12-07: settled in the build, §3 and §8 in the app: the day and
  week views draw each occurrence and block as a band behind the blocks.
  The app has no strip, so a tap on a band's title opens a sheet with the
  tasks the box holds (by its search or by a planned time in it, hidden
  ones too); a tap opens a task. Making, moving and skipping stay in the
  web. The switch of §5 is under Settings › Reminders.
