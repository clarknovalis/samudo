---
number: 0149
title: Eisenhower matrix – a fourth display, computed from priority, due date and a chosen tag
status: accepted
date: 2026-11-30
adds_to: ["0037", "0056", "0061", "0064", "0090", "0115", "0143"]
---

# 0149 – Eisenhower matrix

## Context

Every web view shows its tasks as a list, a board (ADR 0061) or a table
(ADR 0115). The board answers "how far is it": its columns are the states
of a workflow or chosen tags. What it does not answer is "should this be
done at all, and when" – the question of the Eisenhower matrix, which
sorts tasks by importance and urgency into four quadrants (do, schedule,
delegate, drop).

The two do not compete as long as they write different fields. The board
writes the state; a matrix must not introduce a third place that says how
much a task matters. samu already has what the two axes need:

- **Importance:** the priority A, B, C (ADR 0056).
- **Urgency:** the due date with its warning period, which `samu-core`
  already turns into "due soon" and "overdue".

Other tools store the quadrant as a field or as four tags. Then a task
that was "important, not urgent" three weeks ago still sits there the day
before it is due. A computed quadrant moves by itself, which is the point
of the method.

Not everything urgent has a date, though, and the flag means different
things to different people. So urgency needs one more source that the
person chooses.

## Decision

1. **A fourth display.** *List | Board | Table | Matrix* in every web
   view: a project, a tag, a perspective. `PerspectiveView` has `matrix`;
   older clients read it as `list` (ADR 0015); a new version of `samu-api`
   with a fixture. On a narrow screen the switch becomes a menu.
2. **Important** is a task whose priority is at or above a threshold,
   `A` or `B`; default `B` (A and B are important). `C` is "not
   important". A task without a priority is not sorted yet (§5).
3. **Urgent** is a task that
   - is overdue or due soon, by the same rule as everywhere (the warning
     period of the task, else the setting `due_soon`), or
   - carries the **urgent tag**, one tag the person names (for example a
     tag `today`), or a tag below it, as with the tag of the forecast;
     none by default, or
   - is flagged, if the setting says the flag counts; off by default.
4. **The quadrant is computed, never stored**, in `samu-core`, from
   priority, due date, tags and flag. The web computes it in the browser
   from the same rule, with shared test cases under `testdata/`. Completed
   and dropped tasks are not in the matrix.
5. **The layout.** Two by two: important above, urgent on the left. Each
   quadrant is a small table of its tasks with the columns priority, due,
   flag and the urgent tag; a click on a column header sorts the quadrant.
   A row shows the state of the task as a chip, and without another
   sorting, tasks in a non-initial state come first: what is being worked
   on stands at the top.
6. **"Not sorted"** is a strip left of the matrix with the tasks of the
   view that have no priority. It is a list with a search field of its
   own, in the search syntax of ADR 0143, which narrows only the strip.
   Urgent tasks come first, then the newest; it loads more as it scrolls,
   because most tasks have no priority. It folds to a narrow bar with a
   count and its width can be dragged. On a narrow screen it lies folded
   above the matrix.
7. **Dropping on a quadrant** writes existing fields over `/changes`:
   - The row sets the priority, without a dialog: the upper row `A`,
     unless the task is already important; the lower row `C`.
   - Into an urgent quadrant, a task that is not urgent yet gets the
     urgent tag; without one, the flag if it counts; without either, a
     small choice *today | tomorrow | this week | date…* sets the due
     date.
   - Out of an urgent quadrant, the urgent tag goes, with every tag
     below it the task carries, and the flag if it counts. A drop sets
     the named tag itself, never one below it. A task that is urgent by its due date asks for a new date,
     because it would jump back otherwise; cancelling leaves it where it
     was.
   - On the strip, the priority goes.
   Several selected tasks move together. With the keyboard, `1` to `4`
   send the selection to a quadrant and `0` to the strip.
8. **Drop zones in the header** of a quadrant say more than the plain
   drop. They show while a task is dragged and offer only what makes
   sense there: `A | B` above and `C` below; `due… | tag` on the urgent
   side and `change date… | remove tag` on the other. Only the date zones
   open a dialog.
9. **The settings** are three: the threshold, the urgent tag, whether the
   flag counts. They live in the settings of the account (ADR 0037) and
   hold in every view. A perspective can carry its own
   (`matrix: { important, urgent_tag, flag }`, over `/changes`, on every
   device), as it carries `board` and `table`; what it leaves out is the
   account's. That a project shows as a
   matrix is remembered per browser, like the board choice (ADR 0061).
10. **With the board.** "Arrange" (ADR 0064) gets the grouping
    *quadrant*: four groups plus "not sorted", in the list and as rows of
    the board. A board grouped that way shows state against quadrant in
    one picture. Switching the display keeps search, scope and selection.
11. **CLI.** The view `matrix` and the grouping `quadrant` wherever the
    CLI names a view or a grouping; the three settings in the command for
    settings and in `samu perspective`. `--format json` of a list grouped
    by quadrant names the quadrant of each task.
12. **The app** shows a matrix perspective as a list grouped by quadrant,
    for now. A display of its own, where a task is sorted from its menu
    instead of by dragging, comes in a second round.

Not decided here, on purpose:

- **No fourth priority.** A to D as the four quadrants would store the
  quadrant in the priority. D as a finer step adds little: C already says
  "not important" and no priority says "not sorted".
- **No field "urgent".** A tag does it without a migration.
- **No free axes.** A matrix of any two tags or properties is a different
  feature; this one knows what importance and urgency are.

## Consequences

- `samu-api`: `PerspectiveView::Matrix`, `Perspective.matrix`, the
  grouping `quadrant`, the three settings; fixtures; a new version
  (0.1.69).
- A migration after all, though not for the tasks: three columns for the
  settings and one for a perspective's own.
- `samu-core`: the quadrant of a task, beside availability, with test
  cases under `testdata/` that the web shares.
- Web: a module `web/lib/matrix.js`, the strip, the drop zones, tests
  under `web/tests/`; the display switch as a menu when narrow.
- The urgent tag is stored, so a task tagged yesterday stays urgent until
  it is moved or done. That is what such a tag means outside the matrix
  too.
- A board whose columns are tags and a matrix whose urgent tag is one of
  them write the same tags. That is consistent, but a drop in one moves
  the card in the other.

## Changes

- 2026-11-30: accepted. A tag below the urgent tag counts as well (§3,
  §7); a perspective's own settings fall back to the account's one by
  one (§9); the settings need a migration (Consequences).
