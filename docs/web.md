# Web UI

The server serves the web UI at `/`. It needs nothing else: no build step,
nothing loaded from other sites. Sign in with account and password; the
session is a cookie. The interface speaks German or English, chosen per
browser (see [Language](#language)); this page uses the English labels.

When the server takes [registrations](self-hosting.md#registration), the
sign-in page also has "Create account": a name, a password and the language
of the demo content ("none", where the server allows it). On a
demo server "Try it" makes a demo account without asking anything
and shows its name and password once; a banner then says on which day the
account is deleted unless it is used before.

## Layout

On the left the sidebar: a bar of views and, beside it, the pane of the
open view; in the middle the list; on the right the inspector of the
selected task. Below 800 px width the bar lies at the bottom, the rest
stacks, and the task replaces the list ("‹ List" goes back).

### Top bar

- **Search** (`/`): free text and chips, see [Search language](search.md).
- **Voice note** ("● Voice note", `r`): records audio; pressing again
  files an inbox task "Voice note *date time*" with the recording
  attached; Escape discards. On a server with a
  [transcript service](self-hosting.md#transcripts) what you said then
  becomes the title (its first line) and the note, unless you have
  changed them in the meantime.
- **Capture** ("+ Capture", `n`): the [quick capture](quick-capture.md)
  window. While you type, the server's preview shows as chips and warnings;
  inside `#…` and `@…` it suggests known projects and tags (↑ ↓, Tab or
  Enter takes one). Enter creates the task; Tab creates it and opens it in
  the inspector. `C` and a key captures with a template. Pasting
  [several lines](quick-capture.md#several-lines), Shift+Enter or the switch
  "Several lines" turns the window into a field of several lines with a
  preview of each task; Enter creates them all, Shift+Enter starts a new
  line. "capture several lines" can get a key of its own.
- **Scope** picker: the [scope](concepts.md#scopes) of this browser. A
  scope with a colour tints the line between sidebar and list while it is
  chosen. Beside it a hint counts the due tasks that are not shown: those
  outside the scope and those a closed [timebox](concepts.md#timeboxes)
  hides; its tooltip says which.
- **Focus**: while a [focus](concepts.md#focus) is set, a blue section
  "Focus: …" stands under the logo; its name opens the folder, project or
  tag, ✕ widens. A bar without titles shows only 🎯, which widens. `F`
  chooses a focus among all folders, projects and tags, "Focus" in the
  menu of a folder or project in the sidebar sets it there, `W` widens.
  The folders above the focus stay in the sidebar, greyed, as its path.

### Sidebar

The sidebar has two columns ([ADR 0159](adr/0159-a-bar-and-a-pane-per-view.md)).
The **bar** holds the views (Inbox, Projects, Tags, Today, Forecast, Calendar,
Flagged, Stuck, Review, Report, Perspectives) and the perspectives you
moved there, each with its count, and the account menu at its foot. The
**pane** beside it shows what fits the open view:

| Pane | Shows | For |
|---|---|---|
| projects | folders and projects, with a status filter (remaining, active, on hold, completed, dropped, all) | Projects, Stuck, perspectives grouped by project or folder |
| tags | the tag tree, only tags with tasks the list shows; beside Tags every tag | Tags, Today, Flagged, other perspectives, block perspectives |
| days | overdue, today, the next days, later | Forecast |
| calendar | a small month to jump to a day, and the calendars with a switch each | Calendar |
| review | what is due for review, by kind | Review |
| perspectives | every perspective, with its menu and "+" | Perspectives |

**Tags** (`g a`) lists the open tasks that have a tag, grouped by tag;
its pane is the whole tag tree, where tags are made ("+"), renamed,
dragged under another tag and folded. Inbox and Report have no pane. In the projects pane of Projects a click
opens the project; in every other pane a click **narrows the list** to
what it picks (a project or folder, a tag and those below it, a day, an
object to review), Ctrl-click (Cmd on a Mac) picks several, and a click
on the picked one or Escape clears it. Another view starts without a
pick.

Tasks dragged from the list onto a project move there, onto a tag get
it, onto a day are planned for it. In the bar, Inbox takes them out of
their project, Flagged flags them and Today plans them for today.

A second click on the open view folds its pane away, a third brings it
back; this is kept per view in the browser. Below 800 px a tap on the
open view opens its pane as a page over the list, and a pick closes it
again.

The **account menu** names who is signed in; a
[restricted session](cli.md#agents) also shows its grant ("Grant: tec/ai
· read and write"). It has "Account" (its settings), the theme (System,
Light, Dark), the [language](#language) (System, Deutsch, English), "Pair
a phone" and "Sign out". A person's session of the whole account also has
"Sessions": every session of the account with device, kind, grant, and
the days it began and runs out; "End" ends one. The current one ends with
"Sign out".

`[` cycles the sidebar through bar and pane, the bar alone (icons only)
and hidden. Settings → Sidebar has "Show titles in the bar"; without
them the bar is icons beside the pane. Folders and projects are created,
renamed, moved and folded in the projects pane.

The inspector can be closed, which gives its column to the middle: `i`
closes and opens it. While it is closed, a click on a row only selects
the task; Enter, "Open" in the menu or a click on a block in the calendar
brings the inspector for that task, and Escape takes it away again. A
double click and `]` open the task across the full width as before. The
button with the three columns in the header (`w`) sets both sides at
once: *Everything*, *No inspector*, *No sidebar*, *Middle only*; a bar
alone stays alone. The choice is kept in the browser for each kind of
view, so the calendar can stand without the inspector and the lists with
it: lists and tables, the board, the matrix, the calendar and the report
each have their own
([ADR 0151](adr/0151-window-layouts.md)). Below 800 px the inspector
cannot be closed.

The views and perspectives at the top can be **arranged**
([ADR 0142](adr/0142-arranging-the-sidebar.md)). A perspective's menu
has "Move to the views", which puts it among the views, and "Back to
the perspectives"; entries there can be dragged into any order. Every
entry but Inbox has "Hide in the sidebar". Settings → Sidebar lists them
all with a handle and a switch, and "Show all again". A hidden view
still opens by its key and from the palette, and a hidden perspective
still works as a block of a block perspective. So a customised Today is
a block perspective moved to the place of Today, with Today hidden. The
arrangement is kept in this browser only.

"+" in the pane Perspectives makes a perspective or a
[block perspective](concepts.md#perspectives); "Blocks …" in a block
perspective's menu lists its blocks: add perspectives, the views Inbox,
Today and Flagged, a search of its own, or a project's note; give one a heading of its
own, order them by dragging or ↑ ↓, remove them, and switch "Duplicates
once". A search of its own is edited in its row: the search, the filter,
grouping, sorting, and list or table. "Detach" turns a block that points
at a perspective into a copy of its search; "Save as perspective …"
turns a search into a perspective the block then points at. "As text"
shows the blocks as lines, one per block, as described under
[perspectives](concepts.md#perspectives), with a preview of what each
line becomes and how many tasks it shows; a line that is no block is
marked, and the dialog saves only once it is fixed.

Above a block perspective the filter reads "Per block": each block shows
what its own filter lets through. "Available", "Remaining" or "All"
there hold for every block at once, the views Inbox, Today and Flagged
included, until you leave the perspective; nothing is saved.

In the list each block is a section that folds; an empty one is dimmed
and folded each time the perspective is opened. Its heading opens the
block's perspective or view, and its rows are arranged as that
perspective arranges them, as a list or a table (a board or a matrix
shows as a list). A block's own search is arranged as it says, and "⋯" in its
heading saves it as a perspective. The search field there searches
everything. A search in the search bar can go straight into a block
perspective with "As a block in …", or into a new one. A note block
shows the note rendered; its heading opens the project or task, a
checkbox is ticked right there, and the pencil or a double click edits
the note in place.

### List

- A switch for **Available / Remaining / All**.
- **Arrange**: group by project, folder, tag, state,
  priority, date, [quadrant](concepts.md#eisenhower-matrix) or nothing; sort by own order, due, planned, defer,
  title, created, modified, estimate or priority, with a second key; kept
  per view in this browser.
- Each row shows the priority as a bar, a yellow slip before the title
  when the task has a note, the title, a flag
  and 🚧 for a blocker. **Row …** decides the rest, in this browser for
  every list. It shows line 1 with the title, line 2 and "Off" as rows
  of fields (due, state, tags, place, reason, defer, planned, estimate,
  repeat, the note's first line, created, modified): drag a field to
  its place, or move it with ← → within its row and ↑ ↓ to the row
  above or below. A field before the title stands in front of it, one
  after it beside it, one in line 2 below it. By default the state
  stands before the title, the due date after it, and tags, place and
  reason below. Both lines stay one line; what stands last is cut
  first, fields before the title never. "Short form with symbols"
  writes `▶ Mon 10 Nov` for defer, `◷` for planned, `~1h30` for the
  estimate, `↻2w` for a repetition and tags as chips.
- **Board** ("List | Board"): the same tasks as cards in columns. The
  columns are the states of a workflow or an ordered list of tags, plus
  "None" and "Completed" (the last 7 days), each with an optional
  work-in-progress limit. Dragging a card sets the state, swaps the tag,
  completes or reopens. `z` shows the board full screen.
- **Table** ("List | Board | Table"): the same rows as the list, one
  column per field. "Columns" chooses them: state, priority, project,
  tags, defer, due, planned, created, modified, completed, estimate,
  worked, remaining (estimate − worked), blockers, and any property; drag
  a head to move its column. An action group shows estimate, worked and
  remaining of its whole subtree, a group's head the sums of its rows,
  the last row the sum of all; worked counts every clock, a running one
  up to now, the same number as the report. A click on a head sorts by
  it, a second click reverses (properties, worked and tags do not sort
  yet). A perspective keeps its columns on the server; elsewhere they are
  kept in this browser.
- **Editing in the table:** a click on a cell edits it there: state and
  priority as buttons (their keys pick at once), dates, the estimate and a
  property as a field (Enter or leaving it writes, empty takes the value
  away), tags as chips with ✕ and a field that adds one by name (⌫ in the
  empty field takes the last off). Worked, created, modified, project,
  completed and blockers are only shown. With the keyboard ← → choose a
  cell of the selected row, Enter opens it, Escape closes it without
  writing.
- **Matrix** ("List | Board | Table | Matrix"; a menu on a narrow
  screen): the [Eisenhower matrix](concepts.md#eisenhower-matrix), two by
  two, important above and urgent on the left: "Important and urgent"
  (do), "Important, not urgent" (schedule), "Urgent, not important"
  (delegate) and "Neither important nor urgent" (drop). Each quadrant is
  a small table with the task, its state as a chip, priority, due date,
  flag and the urgent tag. A click on a head sorts that quadrant, a
  second reverses, a third turns it off; without a sorting, tasks that
  have left the first state of their workflow stand first. Subtasks
  stand flat, each in its own quadrant, and "Arrange" is hidden: the
  matrix groups and sorts by itself. A perspective keeps on the server
  that it is a matrix; elsewhere the choice, the sorting of each quadrant
  and the strip's width are kept in this browser.
- **"Not sorted"** is a strip left of the matrix with the tasks that have
  no priority: urgent ones first, then the newest, more as you scroll.
  Its search field takes the [search language](search.md) and narrows
  only the strip. It folds to a narrow bar with a count; drag its edge
  for the width (a double click resets it). On a narrow screen it lies
  folded above the matrix.
- **Sorting into the matrix:** drag a row, or several selected ones, onto
  a quadrant or the strip, or press `1` to `4` for a quadrant and `0` for
  the strip. Only fields the task already has are written. The upper row
  sets priority A unless the task is important already, the lower row C,
  the strip takes the priority away. On the urgent side a task that is
  not urgent yet gets the urgent tag; without one the flag, if it counts;
  without either a small bar asks for a due date ("today", "tomorrow",
  "this week" or a date). Leaving the urgent side takes the urgent tag
  off, with every tag below it, and the flag if it counts; a task that
  is urgent by its due date asks for a new one ("next week", "in a
  month", a date or "no date"). Escape or "Cancel" there writes nothing.
  While you drag, the head of each quadrant shows zones that say it more
  exactly: `A | B` above and `C` below (`A` and `B | C` when only A is
  important), "due …" or the tag on the urgent side, "change date …" or
  "remove tag" on the other. A date makes a task urgent only within its
  warning period, so a chosen date can leave it in another quadrant; the
  status line then says how many did not land where you dropped them.
  Dragging needs a mouse.
- **"Rule"** above the matrix says what counts as important and urgent.
  In a perspective it is a menu with the perspective's own three
  settings, each also "as in the account"; elsewhere it opens Settings ›
  "Matrix".

### Inspector

For the selected task: place, title, id (with a copy button), priority,
availability with every reason, state, complete / drop / reopen, flag,
project, dates, repetition, reminders, tags, note (rendered as Org or
Markdown; a pencil or double click edits it, checkboxes are clickable,
`samu:` links open the task), properties, links, blockers, attachments,
comments, time, habit streak, logbook. A scope's layout can fold parts of
it away.

Start, due and planned each have a day and, beside it, a time of day.
An empty time is a whole day. Changing the day keeps the time, changing
the time keeps the day, and the time is read in the account's zone.

`]` (or ⤢, or a double click on its row) shows the task across the middle
and right columns, the text in readable width.

**Checklist:** below the note, titled "Checklist" with `done/all`
once there are items. Each item is a line with a check box and a field;
Enter in a field makes the next item below it, Backspace in an empty one
deletes it and goes back, Alt+↑ / Alt+↓ or dragging the grip moves it,
and pasting several lines splits them into items (see
[Concepts](concepts.md#checklists)). "↳" turns an item into a subtask, ✕
deletes it. The field "Add item …" at the end keeps the cursor for the
next one. "↳ All into subtasks" turns the whole list into subtasks, and
"↴ All subtasks into items" does the reverse for the plain subtasks; a
subtask that cannot become an item stays and is named. On a subtask's own inspector, "Turn into a checklist item" does it for
that one. A row in
the list shows `☑ 2/5`. A scope's layout can fold the checklist away.

Comments are rendered like the note and show their author, marked "Agent"
when an agent wrote them. You can edit and delete what a session of your
kind wrote. Below them a field takes text and files: paste, drop, choose,
or record audio with "● Record".

Under the player of a recording stands its transcript, once there is one.
Where the server has a transcript service, "Transcribe" asks for it and
"Transcribe again" for a new one; while the server is at it the line says
so, and a failure shows its reason with "Try again".

![A voice note in the inbox; the inspector shows the player, the transcript under it and "Transcribe again"](img/web-voice-note.png)

Where the server names an [editor for drawings](self-hosting.md#drawings),
"Drawing …" beside "● Record" opens it over the page. Nothing is made
until you save; the first save hangs the drawing on the task or project,
named after it, and every later save replaces its file. "Edit drawing" at
a drawing opens it again. If someone saved the same drawing elsewhere in
between, you are asked before anything is written: keep yours as a second
drawing, overwrite, or do not save. Without an editor a drawing is a
picture among the attachments.

A drawing can stand in a text. "Drawing …" under a note being edited,
in the field of a new comment and beside a comment being edited, or
Alt+Z in any of these fields, opens the editor; the first save hangs the
drawing on the task or project and puts its link on a line of its own
where the cursor was: `![](samu:<id>)` in Markdown, `[[samu:<id>]]` in
Org. A note or comment shows such a link to a picture among the
attachments as the picture, with "Edit drawing" under a drawing, and
shows the new file as soon as it is saved. The same link written by hand
works for any attached picture; a link to another attached file opens
that file. Deleting the link leaves the drawing among the attachments.

### Selecting many

Ctrl- or ⌘-click adds a row, Shift-click a range, Space the current row,
Ctrl+A every row shown (again: none). A
bar then offers complete, reopen, drop, flag, move, tag on/off, state, date
(due/planned/defer: today, tomorrow, a day, clear), "Edit …" and delete.
The selection can be dragged onto a project or the inbox in the sidebar.

Completing or dropping a task with open tasks below asks first, whichever
way it goes (the circle, the inspector, the menu, `x`, the board column
"Completed", the bar): "Complete them too" (Enter), "Lift out" or
"Cancel", see [Concepts](concepts.md#completing-a-task-with-open-tasks-below).
A selection gets one question for all ("2 of the 5 tasks have open
subtasks"); open tasks that are selected themselves do not count.

"Edit …" (or `e`) opens one dialog for all selected tasks: no title, the
chips they all share (✕ or Backspace takes one off each; a project
means a move to the inbox) and a line in
[quick capture](quick-capture.md) syntax that adds to each, such as
`@errand d:fri`.

### Copying and exporting

"Copy" in the context menu of a task, or of the selection, puts the
tasks on the clipboard; "Export" saves them as a file named after the
view and the day. The bar above a selection offers both under
"Copy …". Five forms:

- **IDs**: the full IDs separated by spaces, to follow `samu bulk …`.
- **Text (Markdown)**: `- [ ] Title`, `- [x]` when closed; a subtask
  selected with its parent is indented below it.
- **Org**: a heading per task as [`samu export-org`](cli.md) writes it,
  with keyword, priority, tags, `DEADLINE`/`SCHEDULED` and a drawer with
  the ID.
- **TSV**: a header row, then id, title and the table's columns; pastes
  into a spreadsheet as columns.
- **JSON**: the tasks as `samu show --format json` prints them.

The order is the order shown. "Copy link" sits in "Copy" as well.

With a [note service](handover.md) set, the context menu of a task and
the menu of a project in the sidebar have "Hand over as a note": the
task with the open tasks below it, or the project with its open tasks,
goes there as one note with its comments and the attachments' files.
The task stays; a reference the service answers is hung on it as a
link.

### Status line

Account and device, the running clock with its task and time (click stops
it), and whether live updates (`/events`) are connected. Starting a clock
on a task whose [timebox](concepts.md#timeboxes) is closed says here when
the box opens.

## Views

| View | |
|---|---|
| Forecast | overdue, today, flagged, the next days and later, with appointments, a task with a time standing among them; settings decide how many days and what shows |
| Calendar | see [below](#calendar) |
| Stuck | active projects without an available task |
| Review | folders, tags and projects due for review; `R` marks the group of the selected row reviewed |
| Report | three tabs, "Completed", "Worked on" and "Time", over a span (today, yesterday, this or last week, this month, 30 days, free), grouped by task, project, folder, tag or day, with a filter in the search language |

### Calendar

Day, Week, Month or List, switched in the head and kept in the browser;
‹ Today › pages.

- **Day** and **Week**: a grid from 7 o'clock with a line for now and a
  band for all-day items. Appointments in their calendar's colour
  (tentative ones hatched); tasks with a planned time dashed, as long as
  their planned duration, else their estimate, else 30 minutes. A block
  too narrow for its time and its title shows the title only; the time
  stands at the grid and in the tooltip.
- **Month**: six weeks, Monday to Sunday. Each day lists its appointments
  (all-day ones first) and below them the tasks planned for it; what does
  not fit shows as "+N". A click on the date opens the day, on an item
  opens it, on a free spot makes an all-day appointment. An appointment
  over several days stands on each of them. A task's line can be dragged
  to another day: it keeps its time of day, or stays planned for the
  whole day if it has none. A line that only marks a due date cannot be
  dragged. In a narrow month a line shows the title without the time.
- **Due**, the switch next to the views, adds the open tasks by their due
  date, in the colour of "due soon" or red once overdue: at a time as a
  short block in Day and Week, on a whole day as a line in Month and
  List. With it on, the band of Day and Week also shows the tasks planned
  or due on a whole day. A task planned and due at the same place is one
  item, marked "due". Kept in the browser.
- **Tasks**, the switch beside it, shows a strip of tasks left of the
  calendar, the same strip as in the matrix: a search of its own, more
  rows as it scrolls, folded with ▾, its width dragged at its edge, on a
  narrow screen folded above the calendar. The dropdown above the search
  says where its tasks come from: Today, the inbox, a perspective (not
  one made of blocks) or a timebox. It lists what is open and available there and has
  no time yet; a task planned for a whole day stays in it, with its day.
  Without the inspector there is more room for the week: `i` closes it.
  - **Drag a row into the hours** of Day or Week and the task is planned
    then, on the quarter of an hour under the pointer; a block shows the
    place and the time before you let go. **Into the band** above, or
    onto a day of the month, plans it for that whole day. Several
    selected rows go together, in the hours one after the other in the
    order of the strip, each starting on a quarter of an hour.
  - **A task's block** can be dragged to another time or day, into the
    band, or back onto the strip, which takes the planned date away.
    Dragging its lower edge sets how long it is: that changes the planned
    duration if the task has one, otherwise the estimate. A block that
    only marks a due time cannot be dragged.
  - Dragging changes "Planned" and the length only, never "Due" or
    "Defer".
  - `p` asks for the planned day of the selected rows, with the day shown
    filled in: Enter takes it.
- **Moving appointments**: in a writable calendar an appointment's
  block can be dragged to another time or day, and its lower edge sets
  when it ends, both on the quarter of an hour. Dragged into the band it
  becomes an all-day appointment, an all-day bar dragged into the hours
  one of an hour; a bar keeps its number of days. In the month a line
  goes to another day and keeps its time. For an appointment of a series
  a small menu asks "Only this one", "This and following" or "All" once
  you let go, with "Only this one" chosen; Esc takes the move back. "All"
  moves the whole series by as much as the occurrence moved, from its
  own first date. Appointments of read-only calendars (ICS
  subscriptions) and invitations cannot be dragged, as they cannot be
  edited in the sheet.
- **Timeboxes** ([concepts](concepts.md#timeboxes)) stand in Day and
  Week as tinted bands behind everything, in the box's colour, with its
  title and times at the top. A click on the title opens a menu: "As
  the strip's source", and for a template's occurrence "Skip this
  time", for a block "Edit …" and "Delete block" (or "Back to the
  template" for a moved occurrence). Dragging the title moves the
  occurrence, its lower edge stretches it; a template's occurrence moved
  or stretched becomes a block for that day. "+ Block" in the toolbar,
  then a click into the day, makes a block of an hour and opens it:
  name, colour, times and a rule (a search; empty takes every task). The
  rest of the band takes clicks and drops like the grid. The strip of a
  box lists its tasks, also those the box hides while it is closed, so
  its time can be planned before it begins; the strip offers the
  templates and then the blocks still to come. Dropping a task into a
  band plans it there, which puts it into that block; when it misses
  the block's rule, the message line says so and the drop stands. The
  month and the list show no bands, and the calendar shows hidden tasks
  as well.
- **Daylight**: with a location in the calendar settings, the hour scale
  of Day and Week is shaded in three tones, night, civil twilight and
  day, after the first day shown, and each day's column has a fine line
  at sunrise and at sunset, behind everything. Far north the shading
  follows the polar night (twilight around noon at most), the midnight
  sun (day all through) and the white night (twilight instead of
  night). Without a location nothing is shaded; the month and the list
  show nothing of it.
- **List**: from today, only the days with something on them, the same
  items as in the month; 30 days first, "More" adds the next 30. For
  reading and jumping; editing goes through the sheet.

An appointment's sheet names its reminders ("10 min before", "the day
before at 09:00" for an all-day one). The form of a new or changed
appointment has the same repetition editor as tasks (daily, weekly on
weekdays, monthly on a day or the n-th weekday, yearly, an interval, and
an end: never, on a date or after N times). A rule the editor cannot show
stays as text and unchanged until you replace it.

## Settings

"Settings" (`g s`) has these sections:

- **Scopes**; **Timeboxes** (the templates; blocks are kept in the
  calendar): name, colour, windows (as a scope's
  schedule), the search as chips and free text, how many open tasks it
  holds now, the first of them by title, and how many it hides, "Hide outside its times",
  order (↑ ↓) and delete; **"Projects and folders"** (icons, "Only in scope");
  **Tags** (status; workflow and default workflow; a state's key and
  note, see [workflows](concepts.md#workflows-and-states)); **Forecast** (with the hour at
  which reminders on dates without a time go off).
- **"Calendar"**: sources, colours, the default calendar for new
  appointments, and the **location for daylight** as "latitude,
  longitude" in degrees (like `52.52, 13.40`; empty for none). It is
  kept to two decimals, about a kilometre, and stored in the account, so
  it holds on every device. The editor of a CalDAV calendar offers "More calendars
  from *host*": the other calendars on that server, found and added with
  the user and password this one already has (they never leave the
  server), each with a colour; those already there are greyed out. A
  writable CalDAV calendar has "Import ICS file …": each event of the
  file goes to the calendar's server as it is (reminders and attendees
  included), one with the same UID replaces the one there, and the result
  says how many were created, replaced, skipped and failed. Fetching
  calendars needs a [secret key](self-hosting.md#the-secret-key) on the
  server.
- **"Reminders"**: "Reminders of appointments" and "Reminders of tasks",
  both off at first, and "End of a timebox", on at first, all kept in this
  browser only. The last goes off when a clock runs on a task of a
  [timebox](concepts.md#timeboxes) and the box's time is up; it also
  stands in the status line. Switched on, the page
  asks once for permission to notify and shows a browser notification
  when a reminder goes off; a click opens the task or the appointment.
  What went off up to ten minutes before the page was opened comes once
  more, and a second tab does not repeat it. Nothing comes while no tab
  of the web UI is open.
- **"Matrix"**: what the [Eisenhower matrix](concepts.md#eisenhower-matrix)
  takes as important (priority "A or B" or "A only") and as urgent
  besides a near due date: the urgent tag, and whether flagged tasks
  count. Stored in the account, so it holds on every device.
- **Properties** (link templates per key); **"Templates"** (templates
  and their keys); **"Keyboard"** (key bindings).
- **"Export"**: a list as a file without selecting rows first: the
  inbox, a project or a perspective (within the chosen scope, with or
  without completed and dropped tasks) in one of the forms of
  [Copying and exporting](#copying-and-exporting), or "Everything": the
  whole account as JSON, without the files of attachments
  (`samu export` makes the full backup).
  Below it, the **note service**: the address notes are
  [handed over](handover.md) to, Org or Markdown, and its token, which
  is never shown again.
- **"Account"**: "Get demo data" fetches the demo content into the
  account (all of it into an empty one, else under a folder and a tag
  "Demo"), and a registered account deletes itself there with its
  password ("Delete account").

## Language

The page is English until you choose. The account menu, and the sign-in
page below its forms, choose the language of this browser: "System"
(German if the browser prefers German, else English), "Deutsch" or
"English". The choice is not synced; the page reloads in it, and dates
follow it. The [search language](search.md) understands both languages
whatever is chosen. Keys stay the same in both. Names you give (projects,
tags, workflow states) are not translated, and error messages from the
server stay English.

## Keys

`?` shows the bindings. The defaults:

| Key | |
|---|---|
| `j` `k`, ↓ ↑ | next / previous task |
| Enter | open |
| Space | select the task |
| Ctrl+A | select every task shown, again none |
| `x` | complete / reopen |
| `s` | next state (round) |
| `t` + key | pick a state by its key |
| `f` | flag |
| `c` | start / stop the clock on the task |
| `e` | edit with marks (`@tag #project !A d:fri …`) |
| `m` | move (refile): fuzzy search over inbox, projects and action groups; Enter moves, Tab makes it a child |
| `>` `<` | indent / outdent |
| Shift+↑ Shift+↓ | move one place up / down |
| `N` | new child task |
| `n` | capture |
| `C` + key | capture with a template |
| `r` | voice note |
| `/` | search |
| `R` | mark the project reviewed; in Review, the folder, tag or project of the selected row |
| Delete | delete … |
| Shift+F10, right click | the task's menu |
| Alt+← Alt+→ | on the board: move the card a column |
| `z` | board full screen |
| ← → Enter | in the table: choose a cell, edit it (Escape cancels) |
| `1` `2` `3` `4`, `0` | in the matrix: sort the task into a quadrant (do, schedule, delegate, drop), or back to "Not sorted" |
| `p` | in the calendar with the strip of tasks: plan the selected tasks for the day shown, or another |
| `[` | sidebar: bar and pane, bar alone, hidden |
| `]` | task across the full width |
| `i` | inspector: open, closed |
| `w` | window: choose which of sidebar and inspector show |
| `F`, `W` | focus on a folder, project or tag; widen again |
| `o` | jump: fuzzy search over the views, perspectives, projects, folders and tags the scope shows (projects and folders with their path); Enter opens |
| `g i`, `g f`, `g m`, `g p`, `g a`, `g r`, `g z`, `g k`, `g s` | go to inbox, forecast, flagged, projects, tags, review, report, calendar, settings |
| Escape | back |

With a selection, `x`, `f`, `m`, `s`, `t`, `e`, Delete and the keys of
the matrix act on all selected tasks. Every binding can be changed under "Keyboard" (stored in the
account, so every browser gets it; `samu settings set keys` on the command
line).

## Addresses

The address bar always shows what the page shows, so every state can be
bookmarked or sent as a link:

- the view is the path: `/` (inbox), `/v/projects`, `/v/today`,
  `/v/forecast`, `/v/calendar`, `/v/flagged`, `/v/stuck`, `/v/review`,
  `/v/report`; a project or a perspective is `/o/<id>`;
- the query adds `q=` (the search, as you would type it), `scope=<id>`
  (or `scope=none`), `show=remaining` or `show=all`, in the calendar
  `mode=day|week|month|list` and `day=2026-12-01`, and `open=<id>` for the
  open task, with `full=1` when it fills the window.

`/?q=@home&show=all` lists every task tagged `home`, done ones included. A project, tag or folder named in `q` is looked up by name when
the page opens. Changing the view is a step in the browser's history,
so Back returns to the previous one.

## Links from outside

`/o/<id>` opens an object. On a computer with the command line installed,
`samu:` links in other programs open here too (see [CLI](cli.md#opening-links)).

## Live

The page follows `/events` while the tab is visible: what changes on
another device appears without reloading.
