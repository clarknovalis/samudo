---
number: 0159
title: A bar and a pane per view – the web sidebar becomes a bar of views and a second column whose content depends on the view
status: accepted
date: 2026-12-07
adds_to: ["0055", "0090", "0142", "0151", "0156"]
---

# 0159 – A bar and a pane per view

## Context

The web sidebar is one column with three lists under each other: the
arranged views and perspectives (0142), the section "Perspectives", and
the tree of folders and projects (`web/index.html`, `#views`,
`#perspectives`, `#tree`). All three are always there, whatever view is
open. With more perspectives and a deeper tree the column gets long and
hard to scan, and the tree stands beside views that have nothing to do
with projects, such as the calendar or the report. Tags have no place
in the sidebar at all; they are reached through the palette and the
search.

OmniFocus 4 solves this with two columns. The first, the perspectives
bar, is a narrow column of tabs, an icon with a title. The second, the
sidebar, shows what fits the chosen perspective, and there are only
four kinds of it: projects (folders and projects with a status filter),
tags (the tag tree), forecast (tiles of days) and review (a flat list of
projects). The inbox has none. A click in the second column narrows the
list, a modifier click picks several, and dropping a task on an entry
sets its project, tag or date. A second click on the active tab folds
the second column away.

The app has had a bar since 0102; this record gives the web the same
first column and adds the second.

## Decision

1. **Two columns instead of one.** The sidebar is a *bar* and a
   *pane*.
   - The bar holds the entries of the upper list of 0142, in its order,
     with its hidden entries left out: fixed views and perspectives,
     each an icon with its title and its count. The section
     "Perspectives" below the list (0142 §1) becomes a fixed entry
     "Perspectives" in the bar (§3).
   - The pane is the second column. What it shows depends on the open
     entry (§2). It has its own width, which can be dragged like the
     inspector's.
   - The brand, the focus line (0155) and the account stay at the top
     and the bottom of the bar.
2. **A pane has one of seven kinds:**

   | Kind | Shows | Entries |
   |---|---|---|
   | none | – | Inbox, Report |
   | projects | folders and projects as a tree; beside Projects every project, with a status filter (remaining by default, active, on hold, completed, dropped, all), elsewhere only the projects with matches in the open entry | Projects (today "All projects"), Stuck, perspectives grouped by project |
   | tags | the tag tree, only tags with matches in the open entry; beside Tags every tag | Tags, Today, Flagged, perspectives not grouped by project |
   | days | tiles of the days of Forecast: past, today and the next days, then later | Forecast |
   | calendar | a small month to jump to a day, and the calendars with a switch each (0100) | Calendar |
   | review | what is due for review (0156): projects, folders and tags, under headings by kind | Review |
   | perspectives | every perspective, plain and of blocks, in its own order (0090), with its row menu | Perspectives |

   Today, Flagged and Stuck keep what they show; the pane only narrows
   it. A block perspective (0116) gets the tags pane.

   **Tags** is a fixed view of its own, like Projects for projects: the
   open tasks that have a tag, grouped by tag, key `g a`. Its pane is
   the whole tag tree, where tags are made, renamed and moved, as
   projects and folders are in the projects pane.
3. **What a click in the pane does:**
   - In the projects pane of "Projects", a click opens the project or
     the folder as the tree does today. In every other pane it narrows
     the open view to what is picked: a tag, a project, a day.
   - Ctrl-click (Cmd on a Mac) picks several; the list then shows what
     matches any of them. Escape or a click on the picked entry again
     clears the pick.
   - The pick is not kept: another entry in the bar starts without one.
   - Making, renaming and moving folders, projects and tags (0041) happen
     in the projects and tags panes, by the row menu and by dragging, as
     in the tree today. The perspectives pane has the perspectives' row
     menu of 0142 §3.
4. **Dropping a task:**
   - On a project or a folder in the pane: moves it there, as on the
     tree today. On a tag: adds the tag. On a day: sets `planned` to
     that day, as the calendar's strip does (0152).
   - On an entry of the bar, where the entry stands for one field:
     Inbox takes the task out of its project, Flagged flags it, Today
     sets `planned` to today. Other entries take no drop.
5. **Folding.** A second click on the open entry folds the pane away
   and a third brings it back; the bar stays. Folded or not is kept per
   entry, so that the calendar can stand without a pane and Today with
   its tags. An entry of kind none has nothing to fold.
6. **The steps of 0055 become:** *bar and pane*, *bar only*, *hidden*.
   - `[` cycles them as before.
   - *Bar only* is the narrow step: icons without titles, about 56 px.
     The folder tiles and their flyout of 0055 §3 go; the tree is in
     the projects pane.
   - The window layouts of 0151 keep their meaning: a layout that shows
     the sidebar shows it in the step it has.
   - The titles of the bar can also be hidden while the pane is open.
7. **Narrow screens (≤ 800 px):** the bar lies at the bottom, like the
   app's (0102). A tap on the open entry opens its pane as a page of its
   own over the list; a pick in it closes the page again. A chip above
   the list names what is picked; a tap on it opens the pane, its ×
   clears the pick.
8. **Kept per browser,** in `localStorage` beside 0142's arrangement
   (`samu.sidebarEntries`) and 0151's layouts (`samu.windows`): the
   pane's width, folded per entry, the titles of the bar shown or not,
   and the status filter of the projects pane. No change to
   `samu-api`, no migration. What a pane lists, samu-core already
   computes: the tree, the counts, the tags with matches, the days of
   Forecast, what is due for review.
9. **The CLI and samu.el** have no sidebar and do not change. The app
   keeps its bar (0102); whether it gets panes is a decision of its own.

## Consequences

- The tree of folders and projects is no longer always visible. Whoever
  wants it opens "Projects"; dropping a task on a project from another
  view goes through the projects pane of that view where it has one, or
  through the palette.
- Tags get a place in the sidebar for the first time.
- 0142 holds for the bar: the order, hiding an entry and the settings
  page "Sidebar" stay, with "Perspectives" as one more fixed entry. The
  section "Perspectives" of 0142 §1 is gone; its perspectives stand in
  the perspectives pane.
- 0055 §3 (tiles and flyout) and 0055 §5 (the sidebar over the list on
  narrow screens) are replaced by §6 and §7 here.
- Web: the bar and the panes are new modules beside `sidebar.js`, which
  keeps the tree; the pane kinds and the pick are plain functions with
  their tests, as in `windows.js`.
- The work goes on a feature branch (0138), in steps: the bar with an
  empty pane, then the projects pane and the narrow step, then the tags
  pane, then days, calendar and review, then narrow screens.

## Changes

- 2026-12-07: drafted.
- 2026-12-07: accepted; the report has no pane, a drop on Today sets
  `planned` to today.
- 2026-12-08: the fixed view Tags added to §2; it was in the proposal
  and had been left out of the draft.
- 2026-12-08: the projects pane of Stuck and of a perspective shows only
  the projects with matches, as the tags pane shows only tags with
  matches; the status filter stays with Projects.
- 2026-12-08: §7 gets the chip of the pick on narrow screens.
