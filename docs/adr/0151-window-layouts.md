---
number: 0151
title: Window layouts – the inspector folds away, one button sets sidebar and inspector, kept per kind of view
status: accepted
date: 2026-12-01
adds_to: ["0055"]
---

# 0151 – Window layouts

## Context

The web UI has three columns: the sidebar, the middle and the inspector.
The sidebar has three steps, full, narrow and hidden (0055). The
inspector is always there, 360 px wide, also when no task is selected
and also beside views that need every pixel: a week in the calendar, a
board, the matrix. The only way to get its room is the full view of a
task, which takes the middle instead.

A view that puts more beside the calendar, a strip of tasks to drag
into the day, has no room at all while the inspector stays.

## Decision

1. **The inspector is open or closed.** Closed, its column is gone and
   the middle takes the width. This holds above 800 px; below, the
   layout stays what it is, the list or the task (0055 §5).
2. **Closed means a click only selects.** A click on a row in a list, a
   board or the matrix marks the task and opens nothing. What opens a
   task on purpose brings the inspector to its place for as long as it
   is wanted: Enter, "Open" in the menu, a click on a block or an
   appointment in the calendar, a link to a task. Escape or another view
   takes it away again; while it is there, a click on another row shows
   that task in it. A double click and `]` stay the full view (0055 §6).
3. **One button in the header** opens a menu of four layouts, each with
   a small picture, the current one marked: *Everything*, *No
   inspector*, *No sidebar*, *Middle only*. The menu only says whether
   the sidebar is there: a narrow sidebar stays narrow in the two
   layouts that show it.
4. **Keys:** `i` opens and closes the inspector, `w` opens the menu, `[`
   keeps cycling the sidebar. All three can be remapped like every key.
5. **Kept per kind of view,** in the browser, so that the calendar can
   stand without the inspector and the list with it. There are five
   kinds, not one per view, because nobody wants to hide the sidebar
   twelve times: *list* (everything drawn as a list or a table), *board*,
   *matrix*, *calendar* and *report*. Every change, by `[`, `i` or the
   menu, belongs to the kind on screen. A kind without a choice takes
   the sidebar's step from before this record and an open inspector, so
   nothing looks different after the update.
6. **Nothing on the server.** The choice lies in `localStorage` under
   `samu.windows`; `samu-api` does not change.

## Consequences

- Web: a module `web/lib/windows.js` with the layouts as plain
  functions and their tests; the sidebar's step moves there.
- 0055 §1 kept the sidebar's step per browser; it is now per browser
  and kind of view. The old key is read as the fallback and no longer
  written.
- Layouts of one's own, saved under a name, are left out until the four
  prove too few.
- The app is not touched: it has no columns.

## Changes

- 2026-12-01: accepted as drafted, after trying it.
