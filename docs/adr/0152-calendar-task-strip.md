---
number: 0152
title: A strip of tasks beside the calendar – chosen from a perspective, dragged into time blocks
status: accepted
date: 2026-12-01
adds_to: ["0047", "0068", "0090", "0149"]
---

# 0152 – A strip of tasks beside the calendar

## Context

The calendar of the web UI draws appointments and the tasks that already
have a `planned` or, with the switch "Due", a `due` (0047 §11). Putting a
task into the day means finding it somewhere else, opening it and typing
a date and a time. 0047 §11 named dragging tasks into time blocks as a
later round.

What is there already:

- The strip of the matrix (0149 §6): a list with a search of its own in
  the syntax of 0143, more rows as it scrolls, folding to a narrow bar
  with a count, a width that can be dragged, and on a narrow screen
  folded above the view.
- The fields `planned` (a whole day or an instant), `estimate` and
  `planned_duration`. No migration and no new version of `samu-api` are
  needed; everything goes through `/changes`.
- Nothing is dragged in the calendar today, appointments neither.

The room: sidebar, strip, grid and inspector side by side leave the week
too little width. The inspector that folds away (0151) is therefore what
this builds on.

## Decision

1. **A switch, not a view of its own.** The calendar gets a switch
   "Tasks" beside "Due". It shows the strip left of the grid and is kept
   in the browser like the mode and "Due" (`samu.calendar`). No new entry
   in the sidebar and no new address: a second view would only double
   the calendar.
2. **The strip** is the same building block as in the matrix, with the
   same gestures: a search that narrows only the strip, more rows as it
   scrolls, folding to a bar with a count, dragging its width, folded
   above the calendar on a narrow screen. What both share moves out of
   the matrix into a module of its own; the matrix keeps its behaviour.

   Above the search a dropdown names the source: the plain perspectives
   (0090), and with them Inbox and Today. Block perspectives (0143) are
   not in it for now. The last choice stays in the browser; without one
   it is Today.

   The strip shows the open, available tasks of the source **without a
   `planned` at an instant**. What lies in the grid does not stand beside
   it a second time; a task planned only for a whole day stays in the
   strip, because it has no time yet. The order is the perspective's.
3. **Dropping.**
   - *In the hour grid* (day, week): `planned` becomes the instant,
     snapped to 15 minutes, in the account's zone. The length of the
     block comes, as before, from `planned_duration`, else `estimate`,
     else 30 minutes; dropping writes neither.
   - *In the band of whole days and in the month:* `planned` becomes the
     whole day. A task that has a time of day and is dropped on a day of
     the month keeps it, in its zone (§4).
   - *Back onto the strip:* `planned` is cleared.
   - Several picked tasks go together; in the grid one after the other
     in the order of the strip, each with its length and each starting
     on the next quarter of an hour.
   - Dragging never touches `due` or `defer`.

   While dragging, the grid shows the block at its place with the time.
4. **Moving blocks in the grid.** A task's block can be moved, which
   writes `planned`, and dragged at its lower edge, snapped to 15
   minutes. The edge writes the field the length comes from:
   `planned_duration` when the task has one, else `estimate`, so the
   block always follows the pointer. A block that stands there only by
   `due` cannot be dragged.

   An appointment in a writable calendar is moved the same way, on the
   same grid, and its lower edge writes its end (0068 §11). Into the band
   it becomes one of whole days, as many as it lay on; a bar of whole
   days dropped into the hours becomes one of an hour. In the month a
   line moves to another day with its time of day. One of a series asks
   after the drop which occurrences, "Only this" chosen, and Esc takes
   the move back. What the sheet cannot edit, an ICS subscription or an
   invitation (0068 §2), cannot be dragged.

   A task's line in the month can be moved to another day, or back onto
   the strip. On another day a time of day stays what it was, with the
   offset its zone has there; a task of a whole day stays one. Moving a
   line plans for another day, it does not say "no time any more": the
   band of the day and the week is the place for that.
5. **Keyboard.** In the strip, `p` opens the field "Planned" for the
   picked tasks with the day shown filled in. There is no dragging
   without a pointer; the field in the inspector stays the way.
6. **The app** does not get the strip; there is no room for it beside a
   calendar. What it needs instead, such as "Plan for…" in the context
   menu, is a wish of its own.

## Consequences

- Web: the strip as a module of its own, dropping in the calendar, tests
  for the snapping and for what a drop writes.
- 0047 §11 said that dragging is a later round; it now points here.
- User documentation: the section on the calendar.

## Changes

- 2026-12-01: accepted as drafted. The draft had the lower edge write
  `estimate` always; with a `planned_duration` on the task that would
  have changed nothing on screen.
- 2026-12-01: §3 put several tasks end to end; after a task of five
  minutes the next one stood at 13:05, off the grid.
- 2026-12-01: §4 named only blocks; the lines of the month are moved as
  well. §3 made every drop in the month a whole day, which would have
  taken the time from a task moved from one day to another.
- 2026-12-07: §4 left appointments to their sheet; they are moved and
  stretched in the grid, the band and the month as well.
